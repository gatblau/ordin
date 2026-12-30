//! Repositories in memory, one copy of them for each computer, with the failures a host and a network can
//! have on request. What it answers is what the real services answer (OrdinDesktop.md DSK-RG-15); the same
//! journey over real repositories is in `ordin-team-knowledge/tests/register_shared.rs`.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ordin_register::{
    FolderFile, FolderTip, FolderVersion, NewCommit, PushAsked, SharedFolderError, SharedFolders,
};
use ordin_types::domain::register::{FolderPlace, SharedAccess};
use ordin_types::time::Timestamp;
use ordin_types::ExternalActionKey;
use sha2::{Digest, Sha256};

pub const ADDRESS: &str = "https://github.com/acme/architecture";
pub const OTHER: &str = "https://github.com/acme/second";

pub type Files = BTreeMap<String, Vec<u8>>;

#[derive(Clone)]
pub struct Commit {
    pub parent: Option<String>,
    pub files: Files,
    /// The paths that are links.
    pub links: Vec<String>,
    pub author: String,
    pub message: String,
    pub at: Timestamp,
}

/// One repository on the host, with one branch. The files are those of the register's folder.
#[derive(Default)]
pub struct Repo {
    commits: Mutex<HashMap<String, Commit>>,
    blobs: Mutex<HashMap<String, Vec<u8>>>,
    tip: Mutex<Option<String>>,
}

fn id_of(parts: &[&[u8]]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part);
    }
    let hash = hash.finalize();
    hash.iter().take(20).map(|b| format!("{b:02x}")).collect()
}

fn tree_of(files: &Files) -> Option<String> {
    let parts: Vec<&[u8]> = files
        .iter()
        .flat_map(|(path, bytes)| [path.as_bytes(), bytes.as_slice()])
        .collect();
    (!files.is_empty()).then(|| id_of(&parts))
}

impl Repo {
    pub fn tip(&self) -> Option<String> {
        self.tip.lock().unwrap().clone()
    }

    pub fn commit(&self, id: &str) -> Commit {
        self.commits.lock().unwrap()[id].clone()
    }

    pub fn head(&self) -> Commit {
        self.commit(&self.tip().expect("a commit"))
    }

    pub fn files(&self) -> Files {
        self.tip()
            .map(|tip| self.commit(&tip).files)
            .unwrap_or_default()
    }

    /// Every commit of the branch, newest first.
    pub fn log(&self) -> Vec<String> {
        let mut found = Vec::new();
        let mut next = self.tip();
        while let Some(id) = next {
            next = self.commit(&id).parent;
            found.push(id);
        }
        found
    }

    fn keep(&self, commit: Commit) -> String {
        let before = commit.parent.as_ref().map(|id| self.commit(id).files);
        for (path, bytes) in &commit.files {
            if before.as_ref().and_then(|files| files.get(path)) != Some(bytes) {
                let mut blobs = self.blobs.lock().unwrap();
                blobs.insert(id_of(&[bytes]), bytes.clone());
            }
        }
        let mut commits = self.commits.lock().unwrap();
        let n = (commits.len() as u64).to_be_bytes();
        let id = id_of(&[&n, commit.message.as_bytes()]);
        commits.insert(id.clone(), commit);
        id
    }

    /// Someone changes files without this program; `None` deletes one.
    pub fn by_hand(&self, changes: &[(&str, Option<&[u8]>)]) -> String {
        let mut files = self.files();
        for (path, bytes) in changes {
            match bytes {
                Some(bytes) => files.insert((*path).to_owned(), bytes.to_vec()),
                None => files.remove(*path),
            };
        }
        self.replace(self.tip(), files)
    }

    /// The branch becomes one commit with these files on `parent`.
    pub fn replace(&self, parent: Option<String>, files: Files) -> String {
        let id = self.keep(Commit {
            parent,
            files,
            links: Vec::new(),
            author: "Colleague".into(),
            message: "By hand".into(),
            at: Timestamp::now(),
        });
        *self.tip.lock().unwrap() = Some(id.clone());
        id
    }

    /// The file becomes a link in a new commit.
    pub fn link(&self, path: &str) {
        let id = self.by_hand(&[(path, Some(b"elsewhere"))]);
        let mut commits = self.commits.lock().unwrap();
        commits
            .get_mut(&id)
            .expect("the commit")
            .links
            .push(path.to_owned());
    }
}

/// What becomes of a push.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Push {
    Refused,
    Forbidden,
    /// No answer, and it did not arrive.
    Lost,
    /// No answer, and it arrived.
    LostAfter,
    /// The call never ends, before or after the push arrived: the program is stopped in it.
    Hangs {
        arrived: bool,
    },
}

type Meanwhile = Box<dyn FnOnce() + Send>;

/// The copies on one computer.
pub struct Folders {
    pub author: String,
    repos: HashMap<String, Arc<Repo>>,
    fetched: Mutex<HashMap<String, Option<String>>>,
    pub offline: AtomicBool,
    pub read_only: AtomicBool,
    /// Offline from the next push on.
    pub offline_after_push: AtomicBool,
    pub pushes: Mutex<VecDeque<Push>>,
    /// What happens on the host before each push arrives.
    pub meanwhile: Mutex<VecDeque<Meanwhile>>,
    pub pushed: AtomicUsize,
    pub fetches: AtomicUsize,
    pub asked: Mutex<Vec<PushAsked>>,
    pub settled: Mutex<Vec<(ExternalActionKey, bool)>>,
    pub used: Mutex<Vec<FolderPlace>>,
}

/// The two repositories of a test.
pub struct Site {
    pub main: Arc<Repo>,
    pub other: Arc<Repo>,
}

impl Site {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Site {
        Site {
            main: Arc::default(),
            other: Arc::default(),
        }
    }

    pub fn computer(&self, author: &str) -> Arc<Folders> {
        let repos = [
            ("acme/architecture", &self.main),
            ("acme/second", &self.other),
        ];
        Arc::new(Folders {
            author: author.to_owned(),
            repos: repos
                .map(|(name, repo)| (name.to_owned(), repo.clone()))
                .into(),
            fetched: Mutex::default(),
            offline: AtomicBool::new(false),
            read_only: AtomicBool::new(false),
            offline_after_push: AtomicBool::new(false),
            pushes: Mutex::default(),
            meanwhile: Mutex::default(),
            pushed: AtomicUsize::new(0),
            fetches: AtomicUsize::new(0),
            asked: Mutex::default(),
            settled: Mutex::default(),
            used: Mutex::default(),
        })
    }
}

impl Folders {
    fn repo(&self, place: &FolderPlace) -> &Repo {
        &self.repos[&place.repository.to_lowercase()]
    }

    fn online(&self) -> Result<(), SharedFolderError> {
        if self.offline.load(Ordering::SeqCst) {
            Err(SharedFolderError::Unreachable)
        } else {
            Ok(())
        }
    }

    fn found(&self, place: &FolderPlace, commit: &str) -> Result<Commit, SharedFolderError> {
        let commits = self.repo(place).commits.lock().unwrap();
        commits.get(commit).cloned().ok_or(SharedFolderError::Local)
    }

    pub fn is_offline(&self, offline: bool) {
        self.offline.store(offline, Ordering::SeqCst);
    }

    pub fn next_push(&self, push: Push) {
        self.pushes.lock().unwrap().push_back(push);
    }

    pub fn before_push(&self, what: impl FnOnce() + Send + 'static) {
        self.meanwhile.lock().unwrap().push_back(Box::new(what));
    }
}

#[async_trait::async_trait]
impl SharedFolders for Folders {
    async fn place(&self, address: &str) -> Result<FolderPlace, SharedFolderError> {
        let name = address
            .strip_prefix("https://github.com/")
            .filter(|name| self.repos.contains_key(&name.to_lowercase()))
            .ok_or(SharedFolderError::Address)?;
        Ok(FolderPlace {
            host: "github.com".into(),
            repository: name.into(),
            branch: "main".into(),
            folder: "architecture-register".into(),
        })
    }

    async fn access(&self, _: &FolderPlace) -> Result<SharedAccess, SharedFolderError> {
        self.online()?;
        Ok(if self.read_only.load(Ordering::SeqCst) {
            SharedAccess::ReadOnly
        } else {
            SharedAccess::ReadWrite
        })
    }

    async fn fetch(&self, place: &FolderPlace) -> Result<FolderTip, SharedFolderError> {
        self.online()?;
        self.fetches.fetch_add(1, Ordering::SeqCst);
        let repo = self.repo(place);
        let commit = repo.tip();
        let mut fetched = self.fetched.lock().unwrap();
        fetched.insert(place.repository.to_lowercase(), commit.clone());
        Ok(FolderTip {
            tree: tree_of(&repo.files()),
            commit,
        })
    }

    async fn list(
        &self,
        place: &FolderPlace,
        commit: &str,
    ) -> Result<Vec<FolderFile>, SharedFolderError> {
        let commit = self.found(place, commit)?;
        let file = |(path, bytes): (&String, &Vec<u8>)| FolderFile {
            path: path.clone(),
            file_id: id_of(&[bytes]),
            size: bytes.len() as u64,
            regular: !commit.links.contains(path),
        };
        Ok(commit.files.iter().map(file).collect())
    }

    async fn read(
        &self,
        place: &FolderPlace,
        file_ids: &[String],
        max_bytes: u64,
    ) -> Result<Vec<Vec<u8>>, SharedFolderError> {
        let blobs = self.repo(place).blobs.lock().unwrap();
        let read = |id: &String| {
            let bytes = blobs.get(id).filter(|b| b.len() as u64 <= max_bytes);
            bytes.cloned().ok_or(SharedFolderError::Local)
        };
        file_ids.iter().map(read).collect()
    }

    async fn commit(
        &self,
        place: &FolderPlace,
        parent: Option<&str>,
        changes: Vec<(String, Option<Vec<u8>>)>,
        message: &str,
    ) -> Result<NewCommit, SharedFolderError> {
        let mut files = match parent {
            Some(parent) => self.found(place, parent)?.files,
            None => Files::new(),
        };
        let mut file_ids = Vec::new();
        for (path, bytes) in changes {
            match bytes {
                Some(bytes) => {
                    file_ids.push((path.clone(), id_of(&[&bytes])));
                    files.insert(path, bytes);
                }
                None => {
                    files.remove(&path);
                }
            }
        }
        let tree = tree_of(&files).unwrap_or_default();
        let commit = self.repo(place).keep(Commit {
            parent: parent.map(str::to_owned),
            files,
            links: Vec::new(),
            author: self.author.clone(),
            message: message.to_owned(),
            at: Timestamp::now(),
        });
        Ok(NewCommit {
            commit,
            tree,
            file_ids,
        })
    }

    async fn push(
        &self,
        place: &FolderPlace,
        commit: &str,
        _: ExternalActionKey,
        asked: PushAsked,
    ) -> Result<(), SharedFolderError> {
        self.online()?;
        self.asked.lock().unwrap().push(asked);
        let meanwhile = self.meanwhile.lock().unwrap().pop_front();
        if let Some(what) = meanwhile {
            what();
        }
        let what = self.pushes.lock().unwrap().pop_front();
        if self.offline_after_push.load(Ordering::SeqCst) {
            self.is_offline(true);
        }
        match what {
            Some(Push::Refused) => return Err(SharedFolderError::Refused),
            Some(Push::Forbidden) => return Err(SharedFolderError::ReadOnly),
            Some(Push::Lost) => return Err(SharedFolderError::Unknown),
            Some(Push::Hangs { arrived: false }) => std::future::pending().await,
            Some(Push::LostAfter | Push::Hangs { arrived: true }) | None => {}
        }
        // Never forced: the branch is only moved on from the commit this one is made on.
        let repo = self.repo(place);
        let parent = self.found(place, commit)?.parent;
        {
            let mut tip = repo.tip.lock().unwrap();
            if *tip != parent {
                return Err(SharedFolderError::Moved);
            }
            *tip = Some(commit.to_owned());
        }
        self.pushed.fetch_add(1, Ordering::SeqCst);
        match what {
            Some(Push::LostAfter) => Err(SharedFolderError::Unknown),
            Some(Push::Hangs { .. }) => std::future::pending().await,
            _ => Ok(()),
        }
    }

    async fn settle(&self, key: ExternalActionKey, arrived: bool) -> Result<(), SharedFolderError> {
        self.settled.lock().unwrap().push((key, arrived));
        Ok(())
    }

    async fn contains(&self, place: &FolderPlace, commit: &str) -> Result<bool, SharedFolderError> {
        let fetched = self.fetched.lock().unwrap();
        let mut next = fetched
            .get(&place.repository.to_lowercase())
            .cloned()
            .flatten();
        while let Some(id) = next {
            if id == commit {
                return Ok(true);
            }
            next = self.repo(place).commit(&id).parent;
        }
        Ok(false)
    }

    async fn history(
        &self,
        place: &FolderPlace,
        path: &str,
        limit: u32,
    ) -> Result<Vec<FolderVersion>, SharedFolderError> {
        let repo = self.repo(place);
        let mut found = Vec::new();
        for id in repo.log() {
            let commit = repo.commit(&id);
            let here = commit.files.get(path);
            let parent = commit.parent.as_ref().map(|id| repo.commit(id));
            let before = parent.as_ref().and_then(|p| p.files.get(path));
            if here != before {
                found.push(FolderVersion {
                    file_id: here.map(|bytes| id_of(&[bytes])),
                    author: commit.author.clone(),
                    at: commit.at,
                });
            }
        }
        found.truncate(limit as usize);
        Ok(found)
    }

    async fn in_use(&self, places: Vec<FolderPlace>) {
        *self.used.lock().unwrap() = places;
    }
}
