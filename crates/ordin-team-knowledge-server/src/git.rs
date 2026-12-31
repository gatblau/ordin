//! A Git source: a bare clone, fetch only (TKN-BD-2). Every function blocks; the caller runs it on a
//! blocking thread.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use git2::{
    AutotagOption, Direction, ErrorClass, ErrorCode, FetchOptions, ObjectType, ProxyOptions,
    RemoteCallbacks, RemoteRedirect, Repository,
};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

use crate::error::Failure;

/// The most one read of a repository may bring.
const FETCH_BYTES: usize = 1024 * 1024 * 1024;
/// The size from which a clone is made again before the next fetch.
const CLONE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const TREE_DEPTH: usize = 64;
const TREE_ENTRIES: usize = 200_000;
/// The most one folder's own list may take.
const TREE_BYTES: usize = 16 * 1024 * 1024;

pub(crate) struct Git {
    pub address: String,
    pub branch: String,
    pub token: Option<Zeroizing<String>>,
    pub stop: CancellationToken,
    pub until: Instant,
}

/// A file of the tree: its path, its object id and its size.
pub(crate) struct File {
    pub path: String,
    pub id: String,
    pub size: usize,
}

pub(crate) fn branch_is_valid(branch: &str) -> bool {
    branch.len() <= 255 && git2::Reference::is_valid_name(&format!("refs/heads/{branch}"))
}

fn failure(error: &git2::Error) -> Failure {
    let refused = matches!(error.code(), ErrorCode::Auth | ErrorCode::NotFound)
        || (error.class() == ErrorClass::Http
            && ["401", "403", "404"]
                .iter()
                .any(|status| error.message().ends_with(status)));
    if refused {
        Failure::Refused
    } else {
        Failure::Unreachable
    }
}

/// `user:token`, or a token alone, which the hosting services take with any user name.
fn user_and_secret(token: &str) -> (&str, &str) {
    token.split_once(':').unwrap_or(("x-access-token", token))
}

impl Git {
    fn callbacks(&self) -> RemoteCallbacks<'_> {
        let mut callbacks = RemoteCallbacks::new();
        let mut asked = false;
        let source = place_of(&self.address);
        callbacks.credentials(move |asking, _, allowed| {
            let refused = || git2::Error::new(ErrorCode::Auth, ErrorClass::Http, "refused");
            // Asked twice, the source did not take the token.
            if std::mem::replace(&mut asked, true)
                || !allowed.contains(git2::CredentialType::USER_PASS_PLAINTEXT)
                || source.is_none()
                || place_of(asking) != source
            {
                return Err(refused());
            }
            let token = self.token.as_ref().ok_or_else(refused)?;
            let (user, secret) = user_and_secret(token);
            git2::Cred::userpass_plaintext(user, secret)
        });
        callbacks.transfer_progress(|progress| {
            !self.is_over() && progress.received_bytes() <= FETCH_BYTES
        });
        callbacks
    }

    fn open(&self, folder: &Path) -> Result<Repository, git2::Error> {
        let repo = match Repository::open_bare(folder) {
            Ok(repo) => repo,
            Err(_) => {
                // Never a clone of this source yet, or one cut short.
                let _ = std::fs::remove_dir_all(folder);
                Repository::init_bare(folder)?
            }
        };
        // A redirect to another host is refused, also on the first request (TKN-BD-3).
        repo.config()?.set_bool("http.followRedirects", false)?;
        match repo.find_remote("origin") {
            Ok(_) => repo.remote_set_url("origin", &self.address)?,
            Err(_) => drop(repo.remote("origin", &self.address)?),
        }
        Ok(repo)
    }

    /// The branch's commit at the source.
    pub fn head(&self, folder: &Path) -> Result<String, Failure> {
        let look = || -> Result<Option<String>, git2::Error> {
            let repo = self.open(folder)?;
            let mut remote = repo.find_remote("origin")?;
            let mut proxy = ProxyOptions::new();
            proxy.auto();
            let connection =
                remote.connect_auth(Direction::Fetch, Some(self.callbacks()), Some(proxy))?;
            let wanted = format!("refs/heads/{}", self.branch);
            let found = connection
                .list()?
                .iter()
                .find(|head| head.name() == wanted)
                .map(|head| head.oid().to_string());
            Ok(found)
        };
        // A branch that is gone is a source that no longer exists.
        look().map_err(|e| failure(&e))?.ok_or(Failure::Refused)
    }

    fn is_over(&self) -> bool {
        self.stop.is_cancelled() || Instant::now() >= self.until
    }

    /// The first `most` files, by path, of a commit whose path `wanted` takes, and how many more there
    /// are. A tree may name one folder many times over, so that a few bytes list without end: the depth and
    /// the entries are bounded, and a repository beyond them is not read.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-20
    pub fn files(
        &self,
        folder: &Path,
        commit: &str,
        most: usize,
        wanted: impl Fn(&str) -> bool,
    ) -> Result<(Vec<File>, usize), Failure> {
        let too_much = || git2::Error::from_str("the repository is too large to list");
        let list = || -> Result<(Vec<File>, usize), git2::Error> {
            let repo = Repository::open_bare(folder)?;
            let odb = repo.odb()?;
            let root = repo.find_commit(git2::Oid::from_str(commit)?)?.tree_id();
            let mut waiting = vec![(String::new(), root, 0)];
            let mut found = BTreeMap::new();
            let (mut entries, mut beyond) = (0, 0);
            while let Some((parent, id, depth)) = waiting.pop() {
                if depth > TREE_DEPTH || odb.read_header(id)?.0 > TREE_BYTES {
                    return Err(too_much());
                }
                for entry in repo.find_tree(id)?.iter() {
                    entries += 1;
                    if entries > TREE_ENTRIES || self.is_over() {
                        return Err(too_much());
                    }
                    let Ok(name) = entry.name() else { continue };
                    let path = format!("{parent}{name}");
                    if path.chars().count() > 1_024 {
                        continue;
                    }
                    match entry.kind() {
                        Some(ObjectType::Tree) => {
                            waiting.push((format!("{path}/"), entry.id(), depth + 1));
                        }
                        // A symbolic link names another file; it is not a document.
                        Some(ObjectType::Blob)
                            if entry.filemode() != 0o120_000 && wanted(&path) =>
                        {
                            found.insert(path, entry.id());
                            if found.len() > most {
                                found.pop_last();
                                beyond += 1;
                            }
                        }
                        _ => {}
                    }
                }
            }
            let files = found
                .into_iter()
                .map(|(path, id)| File {
                    path,
                    id: id.to_string(),
                    size: odb.read_header(id).map_or(usize::MAX, |h| h.0),
                })
                .collect();
            Ok((files, beyond))
        };
        list().map_err(|_| Failure::Unreachable)
    }

    /// Brings the branch into the clone and answers its commit.
    pub fn fetch(&self, folder: &Path) -> Result<String, Failure> {
        // Every earlier state of a branch that was rewritten stays in the clone; it is made again then.
        if size_of(folder) > CLONE_BYTES {
            let _ = std::fs::remove_dir_all(folder);
        }
        let bring = || -> Result<String, git2::Error> {
            let repo = self.open(folder)?;
            let mut proxy = ProxyOptions::new();
            proxy.auto();
            let mut options = FetchOptions::new();
            options
                .remote_callbacks(self.callbacks())
                .proxy_options(proxy)
                .follow_redirects(RemoteRedirect::None)
                .download_tags(AutotagOption::None)
                .update_fetchhead(false);
            let name = format!("refs/heads/{}", self.branch);
            repo.find_remote("origin")?.fetch(
                &[format!("+{name}:{name}")],
                Some(&mut options),
                None,
            )?;
            Ok(repo.refname_to_id(&name)?.to_string())
        };
        bring().map_err(|e| failure(&e))
    }
}

/// The host and port an address leads to.
fn place_of(address: &str) -> Option<(String, Option<u16>)> {
    let url = url::Url::parse(address).ok()?;
    Some((url.host_str()?.to_owned(), url.port_or_known_default()))
}

/// The bytes the files below a folder take.
pub(crate) fn size_of(folder: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(held) if held.is_dir() => size_of(&entry.path()),
            Ok(held) => held.len(),
            Err(_) => 0,
        })
        .sum()
}

/// Bounds how long the Git library waits for a source, which it does not by itself: to connect, and for
/// each answer. In milliseconds.
///
/// # Safety
/// It writes the library's globals without a lock: call it before any other thread is started.
// spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-20
pub unsafe fn bound_git_waits(connect: i32, answer: i32) {
    // SAFETY: the caller's promise is the one both calls ask for. Neither can fail.
    unsafe {
        let _ = git2::opts::set_server_connect_timeout_in_milliseconds(connect);
        let _ = git2::opts::set_server_timeout_in_milliseconds(answer);
    }
}

pub(crate) fn content(folder: &Path, id: &str) -> Result<Vec<u8>, Failure> {
    let read = || -> Result<Vec<u8>, git2::Error> {
        let repo = Repository::open_bare(folder)?;
        let blob = repo.find_blob(git2::Oid::from_str(id)?)?;
        Ok(blob.content().to_vec())
    };
    read().map_err(|_| Failure::Unreachable)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(address: &str) -> Git {
        Git {
            address: address.into(),
            branch: "main".into(),
            token: Some(Zeroizing::new("t".into())),
            stop: CancellationToken::new(),
            until: Instant::now() + std::time::Duration::from_secs(60),
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("{name}-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Commits `levels` folders, each naming the one below it `wide` times, over one document.
    fn nested(folder: &Path, levels: usize, wide: usize) -> String {
        let repo = Repository::init_bare(folder).unwrap();
        let page = repo.blob(b"# Page").unwrap();
        let mut tree = repo.treebuilder(None).unwrap();
        tree.insert("page.md", page, 0o100_644).unwrap();
        let mut below = tree.write().unwrap();
        for _ in 0..levels {
            let mut tree = repo.treebuilder(None).unwrap();
            for n in 0..wide {
                tree.insert(format!("{n}"), below, 0o040_000).unwrap();
            }
            below = tree.write().unwrap();
        }
        let by = git2::Signature::now("fixture", "fixture@example.invalid").unwrap();
        let tree = repo.find_tree(below).unwrap();
        repo.commit(None, &by, &by, "docs", &tree, &[])
            .unwrap()
            .to_string()
    }

    // Scenario: Error path — a repository made to list without end.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-20
    #[test]
    fn a_tree_that_lists_without_end_is_not_read() {
        // Within the limits: every document, the first ones by path, and the count of the others.
        let folder = scratch("tree-fine");
        let commit = nested(&folder, 2, 3);
        let all = git("https://a.example/").files(&folder, &commit, 4, |_| true);
        let (files, beyond) = all.unwrap();
        let paths: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            ["0/0/page.md", "0/1/page.md", "0/2/page.md", "1/0/page.md"]
        );
        assert_eq!((files[0].size, beyond), (6, 5));
        let _ = std::fs::remove_dir_all(&folder);

        // Ten in ten, forty times over; and one folder in another, 5,000 deep.
        for (levels, wide) in [(40, 10), (5_000, 1)] {
            let folder = scratch("tree-bomb");
            let commit = nested(&folder, levels, wide);
            let refused = git("https://a.example/").files(&folder, &commit, 4, |_| true);
            assert_eq!(refused.map(|_| ()), Err(Failure::Unreachable), "{levels}");
            let _ = std::fs::remove_dir_all(&folder);
        }
    }

    // Scenario: Error path — a source that never answers.
    // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-20
    #[test]
    fn a_source_that_never_answers_is_given_up() {
        // SAFETY: no other test of this program uses the network, so nothing reads the globals.
        unsafe { bound_git_waits(500, 500) };
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/docs.git", silent.local_addr().unwrap());
        let folder = scratch("silent");
        let started = Instant::now();
        let refused = git(&address).head(&folder);
        assert_eq!(refused, Err(Failure::Unreachable));
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_place_is_a_host_and_its_port() {
        let at = |address: &str| place_of(address).unwrap();
        assert_eq!(at("https://a.example/x"), at("https://a.example:443/y"));
        assert_ne!(at("https://a.example/x"), at("https://b.example/x"));
        assert_ne!(at("https://a.example/x"), at("https://a.example:8443/x"));
    }
}
