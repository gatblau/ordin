//! The person moves a file or folder within the workspace (FileService.md, Amendment 2026-02-18,
//! FS-MV-1 to FS-MV-7). `move_file` (ADR-104) keeps its one caller and its rules; this is the
//! person's move, across folders and places.

use std::path::{Path, PathBuf};

use ordin_types::domain::places::PlaceKind;
use ordin_types::time::Timestamp;
use ordin_types::PlaceId;
use sqlx::Row;

use crate::attribution::Claim;
use crate::error::FileError;
use crate::log;
use crate::paths::{self, kind_of, name_of, normalise_file, normalise_relative, parent_of};
use crate::service::{FileService, PlaceRow};
use crate::types::{MoveEntry, Moved, OnClash, PlaceChange, PlaceChangeKind};
use crate::versions::{blocking, hash_of, is_unique_violation};
use crate::watch::folder_change;

/// The highest "(n)" tried for Keep both before the move is refused as a clash.
const KEEP_BOTH_TRIES: u32 = 1_000;

/// What sits under a moved entry, relative to it: files and folders ("" is the entry itself).
#[derive(Default, Clone)]
pub(crate) struct Contents {
    pub(crate) files: Vec<String>,
    pub(crate) folders: Vec<String>,
}

/// One path before and after the move.
struct Step {
    from: String,
    to: String,
}

/// Places a person may move files into or out of (FS-MV-1).
fn movable_kind(kind: PlaceKind) -> bool {
    matches!(kind, PlaceKind::PersonsFolder | PlaceKind::WorkspaceFolder)
}

/// `a/b` under `a`: the same path or a path beneath it.
fn at_or_under(path: &str, folder: &str) -> bool {
    folder.is_empty() || path == folder || path.starts_with(&format!("{folder}/"))
}

fn joined(folder: &str, rest: &str) -> String {
    match (folder.is_empty(), rest.is_empty()) {
        (true, _) => rest.to_owned(),
        (false, true) => folder.to_owned(),
        (false, false) => format!("{folder}/{rest}"),
    }
}

/// "<stem> (n)<.ext>" for a file, "<name> (n)" for a folder (FS-MV-4).
fn numbered(name: &str, n: u32, is_folder: bool) -> String {
    if !is_folder {
        if let Some(dot) = name.rfind('.').filter(|at| *at > 0) {
            return format!("{} ({n}){}", &name[..dot], &name[dot..]);
        }
    }
    format!("{name} ({n})")
}

/// Every file and folder under `root`, relative to it.
pub(crate) fn walk(root: &Path) -> Result<Contents, ()> {
    let mut out = Contents {
        files: Vec::new(),
        folders: vec![String::new()],
    };
    let mut pending = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel)) = pending.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|_| ())? {
            let entry = entry.map_err(|_| ())?;
            let name = entry.file_name().to_str().ok_or(())?.to_owned();
            let child = joined(&rel, &name);
            let kind = entry.file_type().map_err(|_| ())?;
            if kind.is_dir() {
                out.folders.push(child.clone());
                pending.push((entry.path(), child));
            } else {
                out.files.push(child);
            }
        }
    }
    Ok(out)
}

/// True when the operating system refused a rename because the two paths are on different disks.
fn crosses_disks(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::CrossesDevices
}

/// Copies one file and checks the copy by hash.
fn copy_checked(from: &Path, to: &Path) -> Result<(), ()> {
    let bytes = std::fs::read(from).map_err(|_| ())?;
    std::fs::write(to, &bytes).map_err(|_| ())?;
    let written = std::fs::read(to).map_err(|_| ())?;
    if hash_of(&written) != hash_of(&bytes) {
        return Err(());
    }
    Ok(())
}

/// FS-MV-5: rename, or across disks copy, check, then remove the original. A failed copy removes
/// what it wrote and leaves the original untouched.
fn move_on_disk(from: &Path, to: &Path, contents: &Contents) -> Result<(), ()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|_| ())?;
    }
    match std::fs::rename(from, to) {
        Ok(()) => return Ok(()),
        Err(e) if crosses_disks(&e) => {}
        Err(_) => return Err(()),
    }
    let copied = if from.is_dir() {
        let mut ok = true;
        for folder in &contents.folders {
            if std::fs::create_dir_all(to.join(folder)).is_err() {
                ok = false;
                break;
            }
        }
        ok && contents
            .files
            .iter()
            .all(|file| copy_checked(&from.join(file), &to.join(file)).is_ok())
    } else {
        copy_checked(from, to).is_ok()
    };
    if !copied {
        let _ = if to.is_dir() {
            std::fs::remove_dir_all(to)
        } else {
            std::fs::remove_file(to)
        };
        return Err(());
    }
    if from.is_dir() {
        std::fs::remove_dir_all(from).map_err(|_| ())
    } else {
        std::fs::remove_file(from).map_err(|_| ())
    }
}

impl FileService {
    /// Moves one file or one folder, with everything in it, to another folder of the same place or
    /// of another place (FS-MV-1 to FS-MV-7). Called by: Service API `files.move`.
    // spec: ordin-desktop/components/FileService#FS-MV-1
    pub async fn move_entry(&self, m: MoveEntry) -> Result<Moved, FileError> {
        let result = self.move_entry_inner(m, None).await;
        if let Err(e) = &result {
            log::file_move_refused(e.code());
        }
        result
    }

    /// The move of FS-MV-1 to FS-MV-7. With `rename`, the entry keeps its folder and takes that
    /// name instead (FS-FO-6); the journal entry and log line are then the rename's.
    pub(crate) async fn move_entry_inner(
        &self,
        m: MoveEntry,
        rename: Option<&str>,
    ) -> Result<Moved, FileError> {
        // FS-MV-1
        let from_place = self.place_row(m.from_place).await?;
        let to_place = self.place_row(m.to_place).await?;
        for place in [&from_place, &to_place] {
            if !movable_kind(place.kind) || is_repository(place).await? {
                return Err(FileError::MovePlaceRefused);
            }
        }
        // FS-MV-2: `from` may not be the place's root.
        let from = normalise_file(&m.from)?;
        let to_folder = normalise_relative(&m.to_folder)?;
        let abs_from = paths::confine(&from_place.root, &from)?;
        let abs_folder = paths::confine(&to_place.root, &to_folder)?;
        let source = abs_from.clone();
        let is_folder = match blocking(move || std::fs::symlink_metadata(&source)).await? {
            Ok(meta) => meta.is_dir(),
            Err(_) => return Err(FileError::NotFound),
        };
        let same_place = m.from_place == m.to_place;
        if is_folder && same_place && at_or_under(&to_folder, &from) {
            return Err(FileError::MoveIntoItself);
        }
        let shown = |path: &str| {
            if is_folder {
                format!("{path}/")
            } else {
                path.to_owned()
            }
        };
        if same_place && parent_of(&from) == to_folder && rename.is_none_or(|n| n == name_of(&from))
        {
            return Ok(Moved {
                place_id: m.from_place,
                path: shown(&from),
            });
        }
        // What moves.
        let contents = if is_folder {
            let root = abs_from.clone();
            blocking(move || walk(&root))
                .await?
                .map_err(|()| FileError::FolderUnreadable)?
        } else {
            Contents {
                files: vec![String::new()],
                folders: Vec::new(),
            }
        };
        // FS-MV-3
        // spec: ordin-desktop/components/FileService#FS-MV-3
        if let Some(claim) = self.claim_at_or_under(m.from_place, &from).await? {
            return Err(FileError::MoveInUse {
                by_run: claim.run_id,
            });
        }
        // FS-MV-4
        // spec: ordin-desktop/components/FileService#FS-MV-4
        let name = rename.unwrap_or(name_of(&from)).to_owned();
        let to = self
            .free_target(&m, &to_place, &to_folder, &abs_folder, &name, is_folder)
            .await?;
        if let Some(claim) = self.claim_at_or_under(m.to_place, &to).await? {
            return Err(FileError::MoveInUse {
                by_run: claim.run_id,
            });
        }
        let abs_to = abs_folder.join(name_of(&to));
        let files: Vec<Step> = contents
            .files
            .iter()
            .map(|rel| Step {
                from: joined(&from, rel),
                to: joined(&to, rel),
            })
            .collect();
        let folders: Vec<Step> = contents
            .folders
            .iter()
            .map(|rel| Step {
                from: joined(&from, rel),
                to: joined(&to, rel),
            })
            .collect();
        // FS-MV-6: a file's history starts before the move.
        for step in &files {
            if self.latest(m.from_place, &step.from).await?.is_none() {
                let abs = paths::confine(&from_place.root, &step.from)?;
                if let Some(bytes) = self.read_limited(&abs).await? {
                    self.baseline_pub(m.from_place, &step.from, bytes).await?;
                }
            }
        }
        // FS-MV-5
        // spec: ordin-desktop/components/FileService#FS-MV-5
        for step in files.iter().chain(folders.iter()) {
            self.mark_quiet(m.from_place, &step.from);
            self.mark_quiet(m.to_place, &step.to);
        }
        let (a, b, c) = (abs_from.clone(), abs_to.clone(), contents.clone());
        blocking(move || move_on_disk(&a, &b, &c))
            .await?
            .map_err(|()| FileError::WriteFailed)?;
        // FS-MV-6
        // spec: ordin-desktop/components/FileService#FS-MV-6
        let versions = match self
            .carry_across(m.from_place, m.to_place, &files, &folders)
            .await
        {
            Ok(Some(versions)) => versions,
            Ok(None) => {
                self.move_back(&abs_from, &abs_to, &contents).await;
                return Err(FileError::MoveNameTaken { name });
            }
            Err(e) => {
                self.move_back(&abs_from, &abs_to, &contents).await;
                return Err(e);
            }
        };
        self.announce(&m, &files).await?;
        if is_folder {
            // FS-FO-9: the folder itself, once.
            // spec: ordin-desktop/components/FileService#FS-FO-9
            if same_place {
                self.emit(folder_change(
                    m.to_place,
                    &to,
                    PlaceChangeKind::Renamed {
                        from: format!("{from}/"),
                    },
                    true,
                ));
            } else {
                self.emit(folder_change(
                    m.from_place,
                    &from,
                    PlaceChangeKind::Removed,
                    true,
                ));
                self.emit(folder_change(
                    m.to_place,
                    &to,
                    PlaceChangeKind::Created,
                    true,
                ));
            }
        }
        if rename.is_some() {
            // FS-FO-6: counts only.
            self.record(
                "file_renamed_by_person",
                None,
                None,
                "The person renamed a document or folder.",
                serde_json::json!({
                    "place_id": m.from_place.to_string(),
                    "files": files.len(),
                }),
            )
            .await;
            log::file_renamed(m.from_place, files.len());
            return Ok(Moved {
                place_id: m.to_place,
                path: shown(&to),
            });
        }
        // FS-MV-7
        // spec: ordin-desktop/components/FileService#FS-MV-7
        self.record(
            "file_moved_by_person",
            None,
            None,
            "The person moved a document or folder.",
            serde_json::json!({
                "from_place": m.from_place.to_string(),
                "to_place": m.to_place.to_string(),
                "files": files.len(),
                "versions": versions,
            }),
        )
        .await;
        log::file_moved_by_person(m.from_place, m.to_place, files.len());
        Ok(Moved {
            place_id: m.to_place,
            path: shown(&to),
        })
    }

    /// The target path: `to_folder` joined with the name, or under Keep both the first free
    /// "(n)" name. Something there is a file or folder on disk, or versions recorded at the path.
    async fn free_target(
        &self,
        m: &MoveEntry,
        to_place: &PlaceRow,
        to_folder: &str,
        abs_folder: &Path,
        name: &str,
        is_folder: bool,
    ) -> Result<String, FileError> {
        let mut candidate = name.to_owned();
        let mut n = 1;
        loop {
            let path = joined(to_folder, &candidate);
            let abs = abs_folder.join(&candidate);
            let on_disk = blocking(move || std::fs::symlink_metadata(&abs).is_ok()).await?;
            let taken = on_disk || self.history_at_or_under(to_place.id, &path).await?;
            if !taken {
                return Ok(path);
            }
            n += 1;
            if m.on_clash == OnClash::Ask || n > KEEP_BOTH_TRIES {
                return Err(FileError::MoveNameTaken {
                    name: name.to_owned(),
                });
            }
            candidate = numbered(name, n, is_folder);
        }
    }

    /// Whether versions or a held edit are recorded at a path or beneath it.
    pub(crate) async fn history_at_or_under(
        &self,
        place_id: PlaceId,
        path: &str,
    ) -> Result<bool, FileError> {
        let row = sqlx::query(
            "SELECT 1 FROM file_versions WHERE place_id = ?1 AND (path = ?2 OR substr(path, 1, ?3) = ?4) \
             UNION ALL SELECT 1 FROM held_edits WHERE place_id = ?1 AND (path = ?2 OR substr(path, 1, ?3) = ?4) \
             LIMIT 1",
        )
        .bind(place_id.to_string())
        .bind(path)
        .bind(path.len() as i64 + 1)
        .bind(format!("{path}/"))
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    /// An open claim of a live run over a path or anything beneath it, or one covering every path
    /// (FS-MV-3). A claim of a run not alive is looked past to the next, so a live run's claim
    /// further down is still found (FS-LIVE-1, FS-LIVE-2).
    // spec: ordin-desktop/components/FileService#FS-LIVE-1
    pub(crate) async fn claim_at_or_under(
        &self,
        place_id: PlaceId,
        path: &str,
    ) -> Result<Option<Claim>, FileError> {
        let mut claims = self.claims_covering(place_id, path).await?;
        let rows = sqlx::query(
            "SELECT run_id, tool, path FROM agent_write_claims WHERE place_id = ?1 AND path IS NOT NULL",
        )
        .bind(place_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        let folder = format!("{}/", path.to_lowercase());
        for row in &rows {
            let claimed: String = row.try_get("path")?;
            let under = if cfg!(any(target_os = "macos", target_os = "windows")) {
                claimed.to_lowercase().starts_with(&folder)
            } else {
                claimed.starts_with(&format!("{path}/"))
            };
            if under {
                let run_id: String = row.try_get("run_id")?;
                claims.push(Claim {
                    run_id: ordin_types::RunId::parse(&run_id)
                        .map_err(|_| FileError::DatastoreUnavailable)?,
                    tool: row.try_get("tool")?,
                    wide: false,
                });
            }
        }
        Ok(self.first_live(place_id, claims))
    }

    /// In one transaction, every moved file's versions, held edit, index rows and published copies'
    /// original key change place and path; folder index rows follow. `None` on a unique violation
    /// (versions already recorded at a target path): nothing is changed. `Some(versions carried)`.
    async fn carry_across(
        &self,
        from_place: PlaceId,
        to_place: PlaceId,
        files: &[Step],
        folders: &[Step],
    ) -> Result<Option<u64>, FileError> {
        let (fp, tp) = (from_place.to_string(), to_place.to_string());
        let mut tx = self.begin_write().await?;
        let step = async {
            let mut versions = 0;
            for s in files {
                versions += sqlx::query(
                    "UPDATE file_versions SET place_id = ?3, path = ?4 WHERE place_id = ?1 AND path = ?2",
                )
                .bind(&fp)
                .bind(&s.from)
                .bind(&tp)
                .bind(&s.to)
                .execute(&mut *tx)
                .await?
                .rows_affected();
                sqlx::query(
                    "UPDATE held_edits SET place_id = ?3, path = ?4 WHERE place_id = ?1 AND path = ?2",
                )
                .bind(&fp)
                .bind(&s.from)
                .bind(&tp)
                .bind(&s.to)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE published_copies SET original_key = ?2, \
                         original = json_set(original, '$.place_id', ?3, '$.path', ?4) \
                     WHERE original_key = ?1",
                )
                .bind(format!("place:{fp}:{}", s.from))
                .bind(format!("place:{tp}:{}", s.to))
                .bind(&tp)
                .bind(&s.to)
                .execute(&mut *tx)
                .await?;
                sqlx::query("UPDATE file_index_fts SET place_id = ?3, path = ?4 WHERE place_id = ?1 AND path = ?2")
                    .bind(&fp)
                    .bind(&s.from)
                    .bind(&tp)
                    .bind(&s.to)
                    .execute(&mut *tx)
                    .await?;
            }
            for s in files.iter().chain(folders.iter()) {
                // A stale row at the new path (indexed before its file went) makes way.
                sqlx::query("DELETE FROM file_index WHERE place_id = ?1 AND path = ?2")
                    .bind(&tp)
                    .bind(&s.to)
                    .execute(&mut *tx)
                    .await?;
                let name = name_of(&s.to).to_owned();
                sqlx::query(
                    "UPDATE file_index SET place_id = ?3, path = ?4, parent = ?5, name = ?6, \
                         kind = CASE is_folder WHEN 1 THEN kind ELSE ?7 END \
                     WHERE place_id = ?1 AND path = ?2",
                )
                .bind(&fp)
                .bind(&s.from)
                .bind(&tp)
                .bind(&s.to)
                .bind(parent_of(&s.to))
                .bind(&name)
                .bind(kind_of(&name))
                .execute(&mut *tx)
                .await?;
            }
            Ok::<u64, sqlx::Error>(versions)
        }
        .await;
        match step {
            Ok(versions) => {
                tx.commit().await?;
                Ok(Some(versions))
            }
            Err(e) if is_unique_violation(&e) => {
                drop(tx);
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Each moved file once, as Ordin's change: a rename within a place; across places, gone from
    /// one and new in the other.
    async fn announce(&self, m: &MoveEntry, files: &[Step]) -> Result<(), FileError> {
        let now = Timestamp::now();
        for s in files {
            let latest = self.latest(m.to_place, &s.to).await?;
            let (version, origin) = match latest {
                Some(v) => (Some(v.version), Some(v.origin)),
                None => (None, None),
            };
            if m.from_place == m.to_place {
                self.emit(PlaceChange {
                    place_id: m.to_place,
                    path: s.to.clone(),
                    change: PlaceChangeKind::Renamed {
                        from: s.from.clone(),
                    },
                    observed_at: now,
                    by_ordin: true,
                    version,
                    origin,
                });
            } else {
                self.emit(PlaceChange {
                    place_id: m.from_place,
                    path: s.from.clone(),
                    change: PlaceChangeKind::Removed,
                    observed_at: now,
                    by_ordin: true,
                    version: None,
                    origin: None,
                });
                self.emit(PlaceChange {
                    place_id: m.to_place,
                    path: s.to.clone(),
                    change: PlaceChangeKind::Created,
                    observed_at: now,
                    by_ordin: true,
                    version,
                    origin,
                });
            }
        }
        Ok(())
    }

    async fn move_back(&self, from: &Path, to: &Path, contents: &Contents) {
        let (a, b, c): (PathBuf, PathBuf, Contents) =
            (from.to_path_buf(), to.to_path_buf(), contents.clone());
        let _ = blocking(move || move_on_disk(&b, &a, &c)).await;
    }
}

/// A place whose root holds a `.git` entry is a linked code repository's folder (FS-MV-1).
async fn is_repository(place: &PlaceRow) -> Result<bool, FileError> {
    let git = place.root.join(".git");
    blocking(move || std::fs::symlink_metadata(&git).is_ok()).await
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn numbered_names() {
        for (name, folder, want) in [
            ("a.md", false, "a (2).md"),
            ("archive.tar.gz", false, "archive.tar (2).gz"),
            (".env", false, ".env (2)"),
            ("notes", false, "notes (2)"),
            ("v1.2", true, "v1.2 (2)"),
        ] {
            assert_eq!(numbered(name, 2, folder), want, "{name}");
        }
    }

    #[test]
    fn under_a_folder() {
        assert!(at_or_under("old", "old"));
        assert!(at_or_under("old/sub", "old"));
        assert!(!at_or_under("older", "old"));
        assert!(at_or_under("x", ""));
    }
}
