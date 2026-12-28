//! The person creates, renames and bins folders (FileService.md, Amendment 2026-02-28, FS-FO-1 to
//! FS-FO-8). Rename is the person's move (`moving_entry`) with a new name in the same folder, so
//! the in-use rule, the name clash and the history carry are the move's.

use ordin_types::domain::places::{FileVersionOrigin, PlaceKind};
use ordin_types::time::Timestamp;
use ordin_types::PlaceId;

use crate::error::FileError;
use crate::moving_entry::walk;
use crate::paths::{
    self, is_text_kind, kind_of, name_of, normalise_relative, parent_of, LISTING_FOLDER,
    TEMP_PREFIX,
};
use crate::service::{FileService, PlaceRow};
use crate::types::{BinTicket, FileEntry, FolderBinTicket, MoveEntry, Moved, OnClash};
use crate::types::{PlaceChange, PlaceChangeKind};
use crate::versions::{author_of, blocking, hash_of, WriteArgs};
use crate::watch::folder_change;
use crate::{FOLDER_BIN_MAX_FILES, MAX_FOLDER_DEPTH};

/// The folder the Knowledge Service keeps a workspace's pages in (FS-FO-4).
const KNOWLEDGE_FOLDER: &str = "knowledge";

/// The listing file under `LISTING_FOLDER` (FS-GR-3).
const LISTING_FILE: &str = "groups.md";

/// The largest listing `write_listing` takes, 1 MiB (FS-GR-3).
const LISTING_MAX_BYTES: usize = 1024 * 1024;

/// FS-FO-2: a name a folder or file may take on macOS and Windows alike. The rule itself is
/// `ordin_types::paths::is_portable_name`, which the Sandbox also applies to a `saveTo` path.
// spec: ordin-desktop/components/FileService#FS-FO-2
pub fn check_name(name: &str) -> Result<(), FileError> {
    if ordin_types::paths::is_portable_name(name) {
        Ok(())
    } else {
        Err(FileError::NameInvalid)
    }
}

/// `a` joined with `b` for normalised relative paths ("" is the root).
fn joined(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// FS-ND-2: whether a typed name has an ending: letters and digits after its last dot, with at least
/// one letter among them, so "Plan 1.2" has none.
fn has_ending(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, end)| {
        end.chars().all(|c| c.is_ascii_alphanumeric())
            && end.chars().any(|c| c.is_ascii_alphabetic())
    })
}

/// FS-ND-2: the kinds an empty document can be made of.
fn is_new_document_kind(kind: &str) -> bool {
    is_text_kind(kind) && !matches!(kind, "html" | "htm" | "xhtml")
}

impl FileService {
    /// FS-FO-1: a person's or workspace folder that is not a code repository.
    // spec: ordin-desktop/components/FileService#FS-FO-1
    async fn folder_place(&self, place_id: PlaceId) -> Result<PlaceRow, FileError> {
        let place = self.place_row(place_id).await?;
        if !matches!(
            place.kind,
            PlaceKind::PersonsFolder | PlaceKind::WorkspaceFolder
        ) {
            return Err(FileError::FolderPlaceRefused);
        }
        let git = place.root.join(".git");
        if blocking(move || std::fs::symlink_metadata(&git).is_ok()).await? {
            return Err(FileError::FolderPlaceRefused);
        }
        Ok(place)
    }

    /// Makes one empty text document (FS-ND-1 to FS-ND-3). Called by: Service API
    /// `files.create_document`.
    // spec: ordin-desktop/components/FileService#FS-ND-1
    pub async fn create_document(
        &self,
        place_id: PlaceId,
        folder: &str,
        name: &str,
    ) -> Result<FileEntry, FileError> {
        let place = self.folder_place(place_id).await?;
        let folder = normalise_relative(folder)?;
        // FS-ND-2
        // spec: ordin-desktop/components/FileService#FS-ND-2
        let first = folder.split('/').next().unwrap_or_default();
        if place.kind == PlaceKind::WorkspaceFolder && first.eq_ignore_ascii_case(KNOWLEDGE_FOLDER)
        {
            return Err(FileError::FolderKept);
        }
        check_name(name)?;
        let name = if has_ending(name) {
            name.to_owned()
        } else {
            format!("{name}.md")
        };
        check_name(&name)?;
        let kind = kind_of(&name);
        if !is_new_document_kind(&kind) {
            return Err(FileError::NewKindUnsupported);
        }
        if folder.split('/').count() > MAX_FOLDER_DEPTH {
            return Err(FileError::FolderTooDeep);
        }
        // FS-ND-3
        // spec: ordin-desktop/components/FileService#FS-ND-3
        let path = joined(&folder, &name);
        let abs = paths::confine(&place.root, &path)?;
        let (beside, wanted) = (paths::confine(&place.root, &folder)?, name.to_lowercase());
        let taken = blocking(move || {
            std::fs::read_dir(beside).map(|entries| {
                entries
                    .flatten()
                    .any(|e| e.file_name().to_string_lossy().to_lowercase() == wanted)
            })
        })
        .await?
        .map_err(|_| FileError::WriteFailed)?;
        if taken {
            return Err(FileError::MoveNameTaken { name });
        }
        let hash = hash_of(&[]);
        self.store_copy(&hash, Vec::new()).await?;
        self.note_recent(place_id, &path, &hash);
        let target = abs.clone();
        let made = blocking(move || {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(target)
        })
        .await?;
        if let Err(e) = made {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                return Err(FileError::MoveNameTaken { name });
            }
            self.forget_recent(place_id, &path);
            return Err(FileError::WriteFailed);
        }
        let origin = FileVersionOrigin::Person;
        let by = author_of(&origin).to_owned();
        let written = self
            .record_write(
                WriteArgs {
                    place_id,
                    path: path.clone(),
                    bytes: Vec::new(),
                    origin,
                    expected_hash: None,
                    by_ordin: false,
                },
                path.clone(),
                &abs,
                &hash,
                false,
            )
            .await;
        let version = match written {
            Ok(version) => version,
            Err(e) => {
                let _ = blocking(move || std::fs::remove_file(abs)).await;
                self.forget_recent(place_id, &path);
                return Err(e);
            }
        };
        Ok(FileEntry {
            place_id,
            path,
            name,
            is_folder: false,
            kind,
            size_bytes: 0,
            changed_at: version.created_at,
            changed_by: Some(by),
            has_versions: true,
        })
    }

    /// Creates one folder, and any missing folders above it. Called by: Service API
    /// `files.create_folder`.
    // spec: ordin-desktop/components/FileService#FS-FO-5
    pub async fn create_folder(
        &self,
        place_id: PlaceId,
        parent: &str,
        name: &str,
    ) -> Result<FileEntry, FileError> {
        let place = self.folder_place(place_id).await?;
        // FS-FO-3
        // spec: ordin-desktop/components/FileService#FS-FO-3
        let parent = normalise_relative(parent)?;
        check_name(name)?;
        let path = joined(&parent, name);
        if path.split('/').count() > MAX_FOLDER_DEPTH {
            return Err(FileError::FolderTooDeep);
        }
        let abs = paths::confine(&place.root, &path)?;
        let probe = abs.clone();
        let on_disk = blocking(move || std::fs::symlink_metadata(&probe).is_ok()).await?;
        if on_disk || self.history_at_or_under(place_id, &path).await? {
            return Err(FileError::MoveNameTaken {
                name: name.to_owned(),
            });
        }
        self.mark_quiet(place_id, &path);
        let target = abs.clone();
        blocking(move || std::fs::create_dir_all(&target))
            .await?
            .map_err(|_| FileError::WriteFailed)?;
        // The new folder, and any parent made with it, go into the index at once: an indexed place
        // is listed from the index, and the watcher is quiet on this path, so it would not add them.
        self.index_new_folders(place_id, &place.root, &path).await?;
        // spec: ordin-desktop/components/FileService#FS-FO-9
        self.emit(folder_change(
            place_id,
            &path,
            PlaceChangeKind::Created,
            true,
        ));
        Ok(FileEntry {
            place_id,
            path: format!("{path}/"),
            name: name.to_owned(),
            is_folder: true,
            kind: String::new(),
            size_bytes: 0,
            changed_at: Timestamp::now(),
            changed_by: None,
            has_versions: false,
        })
    }

    /// Indexes `path` and each folder above it that the index does not hold yet.
    async fn index_new_folders(
        &self,
        place_id: PlaceId,
        root: &std::path::Path,
        path: &str,
    ) -> Result<(), FileError> {
        let mut at = String::new();
        for segment in path.split('/') {
            at = if at.is_empty() {
                segment.to_owned()
            } else {
                format!("{at}/{segment}")
            };
            if self.index_row(place_id, &format!("{at}/")).await?.is_some() {
                continue;
            }
            let abs = root.join(&at);
            let mtime =
                blocking(move || std::fs::metadata(&abs).map(|m| crate::versions::mtime_ns(&m)))
                    .await?
                    .map_err(|_| FileError::WriteFailed)?;
            self.index_folder(place_id, &at, mtime).await?;
        }
        Ok(())
    }

    /// Gives a file or a folder a new name in the same folder, keeping its history. Called by:
    /// Service API `files.rename`.
    // spec: ordin-desktop/components/FileService#FS-FO-6
    pub async fn rename_entry(
        &self,
        place_id: PlaceId,
        path: &str,
        new_name: &str,
    ) -> Result<Moved, FileError> {
        let place = self.folder_place(place_id).await?;
        let from = normalise_relative(path)?;
        if from.is_empty() {
            return Err(FileError::NameInvalid);
        }
        // FS-FO-4
        // spec: ordin-desktop/components/FileService#FS-FO-4
        if place.kind == PlaceKind::WorkspaceFolder && from == KNOWLEDGE_FOLDER {
            return Err(FileError::FolderKept);
        }
        check_name(new_name)?;
        let folder = parent_of(&from).to_owned();
        let old_name = name_of(&from).to_owned();
        let entry = |at: &str| MoveEntry {
            from_place: place_id,
            from: at.to_owned(),
            to_place: place_id,
            to_folder: folder.clone(),
            on_clash: OnClash::Ask,
        };
        if new_name != old_name && new_name.to_lowercase() == old_name.to_lowercase() {
            // A change of case only: through a temporary name, so case-insensitive disks take it.
            let temporary = format!("{TEMP_PREFIX}{}", uuid::Uuid::new_v4().simple());
            let parked = self
                .move_entry_inner(entry(&from), Some(&temporary))
                .await?;
            let parked_path = parked.path.trim_end_matches('/').to_owned();
            return self
                .move_entry_inner(entry(&parked_path), Some(new_name))
                .await;
        }
        self.move_entry_inner(entry(&from), Some(new_name)).await
    }

    /// Moves a folder and everything in it to the system's bin, recording each file's version
    /// first. Called by: Service API `files.move_folder_to_bin`.
    // spec: ordin-desktop/components/FileService#FS-FO-7
    pub async fn move_folder_to_bin(
        &self,
        place_id: PlaceId,
        path: &str,
    ) -> Result<FolderBinTicket, FileError> {
        let place = self.folder_place(place_id).await?;
        let folder = normalise_relative(path)?;
        if folder.is_empty() {
            return Err(FileError::NameInvalid);
        }
        if place.kind == PlaceKind::WorkspaceFolder && folder == KNOWLEDGE_FOLDER {
            return Err(FileError::FolderKept);
        }
        let abs = paths::confine(&place.root, &folder)?;
        let probe = abs.clone();
        let is_folder = blocking(move || std::fs::symlink_metadata(&probe).map(|m| m.is_dir()))
            .await?
            .map_err(|_| FileError::NotFound)?;
        if !is_folder {
            return Err(FileError::NotFound);
        }
        // 1. The in-use rule of FS-MV-3.
        if let Some(claim) = self.claim_at_or_under(place_id, &folder).await? {
            return Err(FileError::MoveInUse {
                by_run: claim.run_id,
            });
        }
        // 2. The cap.
        let root = abs.clone();
        let contents = blocking(move || walk(&root))
            .await?
            .map_err(|()| FileError::FolderUnreadable)?;
        if contents.files.len() > FOLDER_BIN_MAX_FILES {
            return Err(FileError::FolderTooLarge {
                files: u32::try_from(contents.files.len()).unwrap_or(u32::MAX),
            });
        }
        let under = |rel: &str| {
            if rel.is_empty() {
                folder.clone()
            } else {
                format!("{folder}/{rel}")
            }
        };
        // 3. Every file gets a version it can be restored from.
        let mut files: Vec<BinTicket> = Vec::with_capacity(contents.files.len());
        let mut kept = Vec::with_capacity(contents.files.len());
        for rel in &contents.files {
            let file = under(rel);
            let abs_file = paths::confine(&place.root, &file)?;
            let version = self.keep_for_bin(place_id, &file, &abs_file).await?;
            files.push(BinTicket {
                place_id,
                path: file.clone(),
                file_version_id: version.id,
            });
            kept.push(version);
        }
        // 4. The folder goes to the bin as one item.
        for rel in contents.files.iter().chain(contents.folders.iter()) {
            self.mark_quiet(place_id, &under(rel));
        }
        let bin = self.bin.clone();
        let target = abs.clone();
        if blocking(move || bin.delete(&target)).await?.is_err() {
            return Err(FileError::BinUnavailable);
        }
        self.remove_index_path(place_id, &folder).await?;
        self.remove_index_prefix(place_id, &format!("{folder}/"))
            .await?;
        self.emit(folder_change(
            place_id,
            &folder,
            PlaceChangeKind::Removed,
            true,
        ));
        let now = Timestamp::now();
        for version in &kept {
            self.emit(PlaceChange {
                place_id,
                path: version.path.clone(),
                change: PlaceChangeKind::Removed,
                observed_at: now,
                by_ordin: true,
                version: Some(version.version),
                origin: Some(version.origin.clone()),
            });
        }
        // 5. The ticket.
        files.sort_by(|a, b| a.path.cmp(&b.path));
        let mut folders: Vec<String> = contents
            .folders
            .iter()
            .map(|rel| format!("{}/", under(rel)))
            .collect();
        folders.sort();
        // 6.
        self.record(
            "folder_moved_to_bin",
            None,
            None,
            "The person moved a folder to the Bin.",
            serde_json::json!({
                "place_id": place_id.to_string(),
                "files": files.len(),
            }),
        )
        .await;
        crate::log::folder_moved_to_bin(place_id, files.len());
        Ok(FolderBinTicket {
            place_id,
            path: format!("{folder}/"),
            files,
            folders,
        })
    }

    /// Puts a binned folder back, with its files at their recorded versions. Called by: Service
    /// API `files.restore_folder_from_bin`.
    // spec: ordin-desktop/components/FileService#FS-FO-8
    pub async fn restore_folder_from_bin(
        &self,
        ticket: &FolderBinTicket,
    ) -> Result<FileEntry, FileError> {
        let place = self.folder_place(ticket.place_id).await?;
        let folder = normalise_relative(&ticket.path)?;
        if folder.is_empty() {
            return Err(FileError::NameInvalid);
        }
        let abs = paths::confine(&place.root, &folder)?;
        let probe = abs.clone();
        if blocking(move || std::fs::symlink_metadata(&probe).is_ok()).await? {
            return Err(FileError::RestoreTargetExists);
        }
        let mut made = Vec::with_capacity(ticket.folders.len() + 1);
        for each in std::iter::once(&ticket.path).chain(ticket.folders.iter()) {
            let rel = normalise_relative(each)?;
            if rel != folder && !rel.starts_with(&format!("{folder}/")) {
                return Err(FileError::PathEscapesPlace);
            }
            made.push(paths::confine(&place.root, &rel)?);
        }
        for file in &ticket.files {
            if file.place_id != ticket.place_id
                || !normalise_relative(&file.path)?.starts_with(&format!("{folder}/"))
            {
                return Err(FileError::PathEscapesPlace);
            }
        }
        self.mark_quiet(ticket.place_id, &folder);
        blocking(move || made.iter().try_for_each(std::fs::create_dir_all))
            .await?
            .map_err(|_| FileError::WriteFailed)?;
        let mut skipped = 0;
        for file in &ticket.files {
            match self.restore_from_bin(file).await {
                Ok(_) => {}
                Err(FileError::VersionCopyMissing | FileError::VersionNotFound) => skipped += 1,
                Err(e) => return Err(e),
            }
        }
        if !ticket.files.is_empty() && skipped == ticket.files.len() {
            let gone = abs.clone();
            let _ = blocking(move || std::fs::remove_dir_all(&gone)).await;
            return Err(FileError::VersionCopyMissing);
        }
        self.emit(folder_change(
            ticket.place_id,
            &folder,
            PlaceChangeKind::Created,
            true,
        ));
        crate::log::folder_restored(ticket.place_id, ticket.files.len() - skipped, skipped);
        Ok(FileEntry {
            place_id: ticket.place_id,
            path: format!("{folder}/"),
            name: name_of(&folder).to_owned(),
            is_folder: true,
            kind: String::new(),
            size_bytes: 0,
            changed_at: Timestamp::now(),
            changed_by: None,
            has_versions: false,
        })
    }

    /// FS-GR-1, FS-GR-3: a workspace's own folder, or `FILE_FOLDER_PLACE_REFUSED`.
    async fn own_folder(&self, place_id: PlaceId) -> Result<PlaceRow, FileError> {
        let place = self.place_row(place_id).await?;
        if place.kind != PlaceKind::WorkspaceFolder {
            return Err(FileError::FolderPlaceRefused);
        }
        Ok(place)
    }

    /// Removes a folder of a workspace's own folder that holds nothing at all. Called by: the
    /// Workspace Service when a group's folder has been emptied (WorkspaceService.md WS-GR-9).
    // spec: ordin-desktop/components/FileService#FS-GR-1
    pub async fn remove_empty_folder(
        &self,
        place_id: PlaceId,
        path: &str,
    ) -> Result<(), FileError> {
        let place = self.own_folder(place_id).await?;
        let folder = normalise_relative(path)?;
        if folder.is_empty()
            || folder == KNOWLEDGE_FOLDER
            || folder.starts_with(&format!("{KNOWLEDGE_FOLDER}/"))
        {
            return Err(FileError::FolderKept);
        }
        let abs = paths::confine(&place.root, &folder)?;
        let probe = abs.clone();
        let is_folder =
            blocking(move || std::fs::symlink_metadata(&probe).is_ok_and(|m| m.is_dir())).await?;
        if !is_folder {
            return Err(FileError::NotFound);
        }
        // Any entry at all, hidden ones (`.DS_Store`) and this service's temporary files included.
        let probe = abs.clone();
        let holds_any =
            blocking(move || std::fs::read_dir(&probe).map(|mut entries| entries.next().is_some()))
                .await?
                .map_err(|_| FileError::FolderUnreadable)?;
        if holds_any {
            return Err(FileError::FolderNotEmpty);
        }
        // FS-FO-3's quiet window: the watcher does not announce this removal a second time.
        self.mark_quiet(place_id, &folder);
        let target = abs.clone();
        if blocking(move || std::fs::remove_dir(&target))
            .await?
            .is_err()
        {
            // Something arrived between the check and the removal.
            if abs.is_dir() {
                return Err(FileError::FolderNotEmpty);
            }
            return Err(FileError::WriteFailed);
        }
        self.remove_index_path(place_id, &format!("{folder}/"))
            .await?;
        // spec: ordin-desktop/components/FileService#FS-FO-9
        self.emit(folder_change(
            place_id,
            &folder,
            PlaceChangeKind::Removed,
            true,
        ));
        Ok(())
    }

    /// Writes Ordin's listing for agents to `<root>/.ordin/groups.md` of a workspace's own folder,
    /// with no version recorded. Called by: the Workspace Service (WorkspaceService.md WS-GR-11).
    // spec: ordin-desktop/components/FileService#FS-GR-3
    pub async fn write_listing(&self, place_id: PlaceId, bytes: Vec<u8>) -> Result<(), FileError> {
        let place = self.own_folder(place_id).await?;
        if bytes.len() > LISTING_MAX_BYTES {
            return Err(FileError::TooLarge {
                limit_bytes: LISTING_MAX_BYTES as u64,
            });
        }
        let target = paths::confine(&place.root, &format!("{LISTING_FOLDER}/{LISTING_FILE}"))?;
        // A temporary file beside the target, then a rename; `.ordin/` is made when missing.
        blocking(move || crate::versions::atomic_write(&target, &bytes))
            .await?
            .map_err(|_| FileError::WriteFailed)?;
        Ok(())
    }
}

#[cfg(test)]
mod unit {
    use super::*;
    use crate::NAME_MAX_BYTES;

    #[test]
    fn names() {
        for ok in [
            "notes", "2026", "a b", "v1.2", "COM0", "LPT10", "console", "é",
        ] {
            assert!(check_name(ok).is_ok(), "{ok}");
        }
        for bad in [
            "", "  ", "a/b", "a\\b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "a\tb", ".",
            "..", ".hidden", "notes.", "notes ", "CON", "con.txt", "Nul", "COM1", "lpt9.md",
        ] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
        assert!(check_name(&"a".repeat(NAME_MAX_BYTES)).is_ok());
        assert!(check_name(&"a".repeat(NAME_MAX_BYTES + 1)).is_err());
    }
}
