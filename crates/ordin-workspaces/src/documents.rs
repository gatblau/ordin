//! Copied local folders of a team workspace (WorkspaceService.md amendment 2026-12-12, ADR-141):
//! the team documents folders (WS-SY-1), the survey and copy of a linked local folder (WS-SY-2,
//! WS-SY-3), this person's changes in them (WS-SY-4) and the documents the team sends (WS-SY-5). The
//! pattern is the results folder's (WS-TW-1, WS-TW-3, WS-TW-4): a `working_copy` place under ordin's
//! reserved folder, written from the team with `store_fetched`, watched for this person's changes.

use ordin_files::{AddPlace, FolderSort, Place, PlaceChange, PlaceChangeKind, PlaceKind};
use ordin_types::domain::places::{SourceLinkKind, SourceLinkState};
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::{PlaceId, SourceLinkId, WorkspaceId};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;

use crate::error::{file_failed, WorkspaceError};
use crate::log;
use crate::service::WorkspaceService;
use crate::store;
use crate::team::check_result_path;

/// 50 MiB: the largest document copied into, or stored from, a team documents folder.
pub const TEAM_DOCUMENT_MAX_BYTES: u64 = 52_428_800;
/// 500 MiB: the most a copied folder may hold.
pub const TEAM_DOCUMENTS_FOLDER_MAX_BYTES: u64 = 524_288_000;
/// `<documents>/ordin/Linked copies/team-documents-<WorkspaceId>/<key>/`.
pub const TEAM_DOCUMENTS_DIR_PREFIX: &str = "team-documents-";
/// WS-SY-2: the walk stops after this many entries and reports the folder as too large.
const SURVEY_MAX_ENTRIES: usize = 100_000;

/// WS-SY-2: what copying a linked local folder would do. Nothing is stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LocalFolderSurvey {
    /// Files of at most 50 MiB with a WS-TW-9 path, which would be copied.
    pub files: u32,
    pub total_bytes: u64,
    /// Files over 50 MiB: (path, bytes).
    pub too_large: Vec<(String, u64)>,
    /// `total_bytes` over 500 MiB, or more than 100,000 entries.
    pub folder_too_large: bool,
    /// Files whose path breaks WS-TW-9 (never copied).
    pub unshareable_paths: u32,
}

/// WS-SY-3: the team documents folder a local folder was copied into.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LocalFolderCopied {
    pub place: Place,
    pub copied: u32,
    /// The paths that stay on this computer: the too-large ones, then the unshareable ones.
    pub left_here: Vec<String>,
}

/// WS-SY-1: one live team documents folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TeamDocumentsFolder {
    pub key: String,
    pub place_id: PlaceId,
    pub name: String,
}

/// WS-SY-4: one document not yet sent as it is; `removed` with `size_bytes = 0` for a removal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TeamDocumentFile {
    pub key: String,
    pub path: String,
    pub sha256: Sha256Hex,
    pub size_bytes: u64,
    pub removed: bool,
}

/// The survey and the files it would copy, with their sizes.
struct Walk {
    survey: LocalFolderSurvey,
    to_copy: Vec<String>,
    unshareable: Vec<String>,
}

fn size_i64(bytes: u64) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

fn check_key(key: &str) -> Result<(), WorkspaceError> {
    if key.chars().count() == 36 {
        Ok(())
    } else {
        Err(WorkspaceError::Invalid("SRC_NAME_INVALID"))
    }
}

fn folder_row(row: &SqliteRow) -> Result<TeamDocumentsFolder, WorkspaceError> {
    Ok(TeamDocumentsFolder {
        key: row.try_get("key")?,
        place_id: store::id_of(row, "place_id")?,
        name: row.try_get("name")?,
    })
}

impl WorkspaceService {
    // ---- WS-SY-1 The team documents folder

    /// WS-SY-1: the team documents folder `key` of a team workspace, made once; a second call returns
    /// it, renaming its place when `name` changed.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-1
    pub async fn make_team_documents_folder(
        &self,
        id: WorkspaceId,
        key: &str,
        name: &str,
    ) -> Result<Place, WorkspaceError> {
        self.made_documents_folder(id, key, name)
            .await
            .map(|(place, _)| place)
    }

    /// WS-SY-1, and whether this call made the folder.
    async fn made_documents_folder(
        &self,
        id: WorkspaceId,
        key: &str,
        name: &str,
    ) -> Result<(Place, bool), WorkspaceError> {
        self.ensure_active(id).await?;
        if self.live_results_place(id).await?.is_none() {
            return Err(WorkspaceError::NotTeam);
        }
        check_key(key)?;
        let name_len = name.chars().count();
        if !(1..=120).contains(&name_len) {
            return Err(WorkspaceError::Invalid("SRC_NAME_INVALID"));
        }
        if let Some(folder) = self.live_documents_folder(id, key).await? {
            let place = if folder.name == name {
                self.files
                    .place(folder.place_id)
                    .await
                    .map_err(file_failed)?
            } else {
                let place = self
                    .files
                    .rename_place(folder.place_id, name.to_owned())
                    .await
                    .map_err(file_failed)?;
                sqlx::query(
                    "UPDATE team_documents_folders SET name = ?3 WHERE workspace_id = ?1 AND key = ?2",
                )
                .bind(id.to_string())
                .bind(key)
                .bind(name)
                .execute(&self.pool)
                .await?;
                place
            };
            return Ok((place, false));
        }
        let folder = self
            .linked_copies_root()
            .join(format!("{TEAM_DOCUMENTS_DIR_PREFIX}{id}"))
            .join(key);
        let made = folder.clone();
        tokio::task::spawn_blocking(move || std::fs::create_dir_all(&made))
            .await
            .map_err(|_| WorkspaceError::FilesFailed)?
            .map_err(|_| WorkspaceError::FilesFailed)?;
        let place = self
            .files
            .add_place(AddPlace {
                path: folder,
                friendly_name: Some(name.to_owned()),
                kind: PlaceKind::WorkingCopy,
            })
            .await
            .map_err(file_failed)?;
        let now = Timestamp::now().to_wire();
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT OR IGNORE INTO workspace_places (workspace_id, place_id, added_at) VALUES (?1, ?2, ?3)",
        )
        .bind(id.to_string())
        .bind(place.id.to_string())
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        // A row an earlier `end_team` left for the same key is made live again on the new place.
        sqlx::query(
            "INSERT INTO team_documents_folders (workspace_id, key, place_id, name, created_at, ended_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, NULL) ON CONFLICT (workspace_id, key) DO UPDATE SET \
             place_id = excluded.place_id, name = excluded.name, created_at = excluded.created_at, ended_at = NULL",
        )
        .bind(id.to_string())
        .bind(key)
        .bind(place.id.to_string())
        .bind(name)
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        if let Err(error) = self.files.watch(&[place.id]).await {
            log::background_failed("watch", error.code());
        }
        self.record(
            "team_documents_folder_made",
            Some(id),
            "A team documents folder was made for a team workspace.",
            serde_json::json!({ "workspace_id": id }),
        )
        .await;
        log::workspace_event("team_documents_folder_made", id);
        Ok((place, true))
    }

    /// WS-SY-1: the live team documents folders of a workspace, by name.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-1
    pub async fn team_documents_folders(
        &self,
        id: WorkspaceId,
    ) -> Result<Vec<TeamDocumentsFolder>, WorkspaceError> {
        self.workspace(id).await?;
        let rows = sqlx::query(
            "SELECT * FROM team_documents_folders WHERE workspace_id = ?1 AND ended_at IS NULL ORDER BY name, key",
        )
        .bind(id.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(folder_row).collect()
    }

    async fn live_documents_folder(
        &self,
        id: WorkspaceId,
        key: &str,
    ) -> Result<Option<TeamDocumentsFolder>, WorkspaceError> {
        let row = sqlx::query(
            "SELECT * FROM team_documents_folders WHERE workspace_id = ?1 AND key = ?2 AND ended_at IS NULL",
        )
        .bind(id.to_string())
        .bind(key)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(folder_row).transpose()
    }

    /// The place of a live team documents folder (`WS_NOT_FOUND`, `WS_DOCUMENTS_FOLDER_NOT_FOUND`).
    async fn documents_place(&self, id: WorkspaceId, key: &str) -> Result<PlaceId, WorkspaceError> {
        self.workspace(id).await?;
        self.live_documents_folder(id, key)
            .await?
            .map(|f| f.place_id)
            .ok_or(WorkspaceError::DocumentsFolderNotFound)
    }

    // ---- WS-SY-2 The survey

    /// WS-SY-2: what copying a linked local folder would copy and leave here. Nothing is stored.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-2
    pub async fn survey_local_folder(
        &self,
        id: WorkspaceId,
        link: SourceLinkId,
    ) -> Result<LocalFolderSurvey, WorkspaceError> {
        let (_, place) = self.local_folder_link(id, link).await?;
        Ok(self.survey_walk(place).await?.survey)
    }

    /// The link's place, when it is an active local folder link of `id` (else `WS_LINK_NOT_FOUND`).
    async fn local_folder_link(
        &self,
        id: WorkspaceId,
        link: SourceLinkId,
    ) -> Result<(String, PlaceId), WorkspaceError> {
        let found = store::load_link(&self.pool, link).await?;
        match (found.kind, found.state, found.place_id) {
            (SourceLinkKind::LocalFolder, SourceLinkState::Active, Some(place))
                if found.workspace_id == id =>
            {
                Ok((found.display_name, place))
            }
            _ => Err(WorkspaceError::LinkNotFound),
        }
    }

    async fn survey_walk(&self, place: PlaceId) -> Result<Walk, WorkspaceError> {
        let mut survey = LocalFolderSurvey {
            files: 0,
            total_bytes: 0,
            too_large: Vec::new(),
            folder_too_large: false,
            unshareable_paths: 0,
        };
        let mut to_copy = Vec::new();
        let mut unshareable = Vec::new();
        let mut folders = vec![String::new()];
        let mut entries = 0usize;
        'walk: while let Some(folder) = folders.pop() {
            let mut cursor = None;
            loop {
                let page = self
                    .files
                    .list_folder(place, &folder, FolderSort::NameAsc, cursor)
                    .await
                    .map_err(file_failed)?;
                for entry in page.items {
                    entries += 1;
                    if entries > SURVEY_MAX_ENTRIES {
                        survey.folder_too_large = true;
                        break 'walk;
                    }
                    if entry.path.ends_with('/') {
                        folders.push(entry.path);
                    } else if check_result_path(&entry.path).is_err() {
                        survey.unshareable_paths += 1;
                        unshareable.push(entry.path);
                    } else if entry.size_bytes > TEAM_DOCUMENT_MAX_BYTES {
                        survey.too_large.push((entry.path, entry.size_bytes));
                    } else {
                        survey.files += 1;
                        survey.total_bytes = survey.total_bytes.saturating_add(entry.size_bytes);
                        to_copy.push(entry.path);
                    }
                }
                match page.next_cursor {
                    Some(next) => cursor = Some(next),
                    None => break,
                }
            }
        }
        if survey.total_bytes > TEAM_DOCUMENTS_FOLDER_MAX_BYTES {
            survey.folder_too_large = true;
        }
        survey.too_large.sort();
        to_copy.sort();
        unshareable.sort();
        Ok(Walk {
            survey,
            to_copy,
            unshareable,
        })
    }

    // ---- WS-SY-3 Copying

    /// WS-SY-3: copies a linked local folder into a team documents folder; the link's grants follow
    /// and the link is removed. The folder on disk and its files are not changed.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-3
    pub async fn copy_local_folder(
        &self,
        id: WorkspaceId,
        link: SourceLinkId,
        key: &str,
    ) -> Result<LocalFolderCopied, WorkspaceError> {
        let (name, link_place) = self.local_folder_link(id, link).await?;
        let walk = self.survey_walk(link_place).await?;
        if walk.survey.folder_too_large {
            return Err(WorkspaceError::FolderTooLarge);
        }
        let (team_place, made) = self.made_documents_folder(id, key, &name).await?;
        let copied = match self
            .copy_files(id, key, link_place, team_place.id, &walk.to_copy)
            .await
        {
            Ok(copied) => copied,
            Err(error) => {
                self.undo_copy(id, key, &team_place, made, &[]).await;
                return Err(error);
            }
        };
        let held: Vec<_> = self
            .grants_of(id)
            .await?
            .into_iter()
            .filter(|g| g.place_id == link_place)
            .collect();
        let mut granted = Vec::new();
        for grant in &held {
            if let Err(error) = self
                .set_grant(id, grant.grantee, team_place.id, Some(grant.access))
                .await
            {
                log::background_failed("set_grant", error.code());
                self.undo_copy(id, key, &team_place, made, &granted).await;
                return Err(WorkspaceError::FilesFailed);
            }
            granted.push(grant.grantee);
        }
        if let Err(error) = self.remove_link(link).await {
            self.undo_copy(id, key, &team_place, made, &granted).await;
            log::background_failed("remove_link", error.code());
            return Err(WorkspaceError::FilesFailed);
        }
        let mut left_here: Vec<String> =
            walk.survey.too_large.into_iter().map(|(p, _)| p).collect();
        left_here.extend(walk.unshareable);
        self.record(
            "local_folder_copied",
            Some(id),
            "A local folder was copied into the team folder.",
            serde_json::json!({ "workspace_id": id, "files": copied }),
        )
        .await;
        log::workspace_event("local_folder_copied", id);
        self.changed(id).await;
        Ok(LocalFolderCopied {
            place: team_place,
            copied,
            left_here,
        })
    }

    async fn copy_files(
        &self,
        id: WorkspaceId,
        key: &str,
        from: PlaceId,
        to: PlaceId,
        paths: &[String],
    ) -> Result<u32, WorkspaceError> {
        let mut copied = 0u32;
        for path in paths {
            let bytes = self
                .files
                .read_file(from, path)
                .await
                .map_err(|_| WorkspaceError::FilesFailed)?
                .bytes;
            let size = bytes.len() as u64;
            let now = Timestamp::now();
            let hash = self
                .files
                .store_fetched(to, path, bytes, None, now)
                .await
                .map_err(|_| WorkspaceError::FilesFailed)?;
            sqlx::query(
                "INSERT INTO team_document_files (workspace_id, key, path, sha256, size_bytes, sent_sha256, \
                 synced_sha256, removed, changed_at) VALUES (?1, ?2, ?3, ?4, ?5, NULL, NULL, 0, ?6) \
                 ON CONFLICT (workspace_id, key, path) DO UPDATE SET sha256 = excluded.sha256, \
                 size_bytes = excluded.size_bytes, removed = 0, changed_at = excluded.changed_at",
            )
            .bind(id.to_string())
            .bind(key)
            .bind(path)
            .bind(&hash.0)
            .bind(size_i64(size))
            .bind(now.to_wire())
            .execute(&self.pool)
            .await?;
            copied += 1;
        }
        Ok(copied)
    }

    /// WS-SY-3: a failure before `remove_link` removes the team place and its rows again; the link
    /// is unchanged. A folder this call did not make is kept.
    async fn undo_copy(
        &self,
        id: WorkspaceId,
        key: &str,
        team_place: &Place,
        made: bool,
        granted: &[ordin_types::domain::places::Grantee],
    ) {
        for grantee in granted {
            if let Err(error) = self.set_grant(id, *grantee, team_place.id, None).await {
                log::rollback_failed("set_grant", error.code());
            }
        }
        if !made {
            return;
        }
        if self.files.remove_place(team_place.id).await.is_err() {
            log::rollback_failed("remove_place", "WS_FILES_FAILED");
        }
        let ws = id.to_string();
        let place = team_place.id.to_string();
        let undone = async {
            let mut tx = self.pool.begin().await?;
            sqlx::query("DELETE FROM team_document_files WHERE workspace_id = ?1 AND key = ?2")
                .bind(&ws)
                .bind(key)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM team_documents_folders WHERE workspace_id = ?1 AND key = ?2")
                .bind(&ws)
                .bind(key)
                .execute(&mut *tx)
                .await?;
            sqlx::query("DELETE FROM workspace_places WHERE workspace_id = ?1 AND place_id = ?2")
                .bind(&ws)
                .bind(&place)
                .execute(&mut *tx)
                .await?;
            tx.commit().await
        };
        if undone.await.is_err() {
            log::rollback_failed("delete_rows", "WS_DATASTORE_UNAVAILABLE");
        }
        // The folder holds only the copies this call made.
        let folder = std::path::PathBuf::from(&team_place.path);
        let _ = tokio::task::spawn_blocking(move || std::fs::remove_dir_all(folder)).await;
    }

    // ---- WS-SY-4 Changes here

    /// WS-SY-4: a File Service change on a team documents folder's place.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-4
    pub(crate) async fn documents_place_change(&self, change: &PlaceChange) {
        let rows = sqlx::query(
            "SELECT workspace_id, key FROM team_documents_folders WHERE place_id = ?1 AND ended_at IS NULL",
        )
        .bind(change.place_id.to_string())
        .fetch_all(&self.pool)
        .await;
        let Ok(rows) = rows else { return };
        for row in &rows {
            let Ok(ws) = store::id_of::<WorkspaceId>(row, "workspace_id") else {
                continue;
            };
            let Ok(key) = row.try_get::<String, _>("key") else {
                continue;
            };
            if let Err(error) = self.document_change(ws, &key, change).await {
                log::background_failed("document_change", error.code());
            }
        }
    }

    async fn document_change(
        &self,
        ws: WorkspaceId,
        key: &str,
        change: &PlaceChange,
    ) -> Result<(), WorkspaceError> {
        match &change.change {
            PlaceChangeKind::Created | PlaceChangeKind::Modified => {
                self.record_document(ws, key, change).await
            }
            PlaceChangeKind::Removed => {
                self.mark_removed(ws, key, &change.path, change.observed_at)
                    .await?;
                self.changed(ws).await;
                Ok(())
            }
            PlaceChangeKind::Renamed { from } => {
                self.mark_removed(ws, key, from, change.observed_at).await?;
                self.record_document(ws, key, change).await
            }
        }
    }

    async fn mark_removed(
        &self,
        ws: WorkspaceId,
        key: &str,
        path: &str,
        at: Timestamp,
    ) -> Result<(), WorkspaceError> {
        sqlx::query(
            "UPDATE team_document_files SET removed = 1, changed_at = ?4 \
             WHERE workspace_id = ?1 AND key = ?2 AND path = ?3",
        )
        .bind(ws.to_string())
        .bind(key)
        .bind(path)
        .bind(at.to_wire())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn record_document(
        &self,
        ws: WorkspaceId,
        key: &str,
        change: &PlaceChange,
    ) -> Result<(), WorkspaceError> {
        let place = change.place_id;
        let path = change.path.as_str();
        // A file the person made in another app has no File Service version; its hash comes from
        // reading it, as for the results folder (WS-TW-3).
        let hash = match self
            .files
            .current_version(place, path)
            .await
            .map_err(file_failed)?
        {
            Some(found) => found.hash,
            None => {
                self.files
                    .read_file(place, path)
                    .await
                    .map_err(file_failed)?
                    .hash
            }
        };
        let synced: Option<String> = sqlx::query(
            "SELECT synced_sha256 FROM team_document_files WHERE workspace_id = ?1 AND key = ?2 AND path = ?3",
        )
        .bind(ws.to_string())
        .bind(key)
        .bind(path)
        .fetch_optional(&self.pool)
        .await?
        .map(|r| r.try_get::<Option<String>, _>("synced_sha256"))
        .transpose()?
        .flatten();
        if synced.as_deref() == Some(hash.0.as_str()) {
            return Ok(());
        }
        let size = self.result_size(place, path).await?;
        sqlx::query(
            "INSERT INTO team_document_files (workspace_id, key, path, sha256, size_bytes, sent_sha256, \
             synced_sha256, removed, changed_at) VALUES (?1, ?2, ?3, ?4, ?5, NULL, NULL, 0, ?6) \
             ON CONFLICT (workspace_id, key, path) DO UPDATE SET sha256 = excluded.sha256, \
             size_bytes = excluded.size_bytes, removed = 0, changed_at = excluded.changed_at",
        )
        .bind(ws.to_string())
        .bind(key)
        .bind(path)
        .bind(&hash.0)
        .bind(size_i64(size))
        .bind(change.observed_at.to_wire())
        .execute(&self.pool)
        .await?;
        self.changed(ws).await;
        Ok(())
    }

    /// WS-SY-4: the documents not sent as they are, and the sent ones removed here, by key then path.
    /// A path that breaks WS-TW-9 is never listed, so it stays on this computer.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-4
    pub async fn unsent_documents(
        &self,
        id: WorkspaceId,
    ) -> Result<Vec<TeamDocumentFile>, WorkspaceError> {
        self.workspace(id).await?;
        let rows = sqlx::query(
            "SELECT f.* FROM team_document_files f JOIN team_documents_folders d \
             ON d.workspace_id = f.workspace_id AND d.key = f.key AND d.ended_at IS NULL \
             WHERE f.workspace_id = ?1 AND ( \
               (f.removed = 0 AND (f.sent_sha256 IS NULL OR f.sent_sha256 != f.sha256)) \
               OR (f.removed = 1 AND f.sent_sha256 IS NOT NULL)) \
             ORDER BY f.key, f.path",
        )
        .bind(id.to_string())
        .fetch_all(&self.pool)
        .await?;
        let mut unsent = Vec::with_capacity(rows.len());
        for row in &rows {
            let path: String = row.try_get("path")?;
            if check_result_path(&path).is_err() {
                continue;
            }
            let removed = row.try_get::<i64, _>("removed")? == 1;
            let size: i64 = row.try_get("size_bytes")?;
            unsent.push(TeamDocumentFile {
                key: row.try_get("key")?,
                path,
                sha256: Sha256Hex(row.try_get("sha256")?),
                size_bytes: if removed {
                    0
                } else {
                    u64::try_from(size).map_err(|_| WorkspaceError::DatastoreUnavailable)?
                },
                removed,
            });
        }
        Ok(unsent)
    }

    /// WS-SY-4: the bytes of one document.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-4
    pub async fn read_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
    ) -> Result<Vec<u8>, WorkspaceError> {
        check_result_path(path)?;
        let place = self.documents_place(id, key).await?;
        Ok(self
            .files
            .read_file(place, path)
            .await
            .map_err(file_failed)?
            .bytes)
    }

    /// WS-SY-4: records what was sent, per row; a removed row that is sent is deleted.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-4
    pub async fn mark_documents_sent(
        &self,
        id: WorkspaceId,
        sent: Vec<(String, String, Sha256Hex)>,
    ) -> Result<(), WorkspaceError> {
        for (key, path, _) in &sent {
            check_result_path(path)?;
            self.documents_place(id, key).await?;
        }
        let ws = id.to_string();
        let mut tx = self.pool.begin().await?;
        for (key, path, hash) in &sent {
            sqlx::query(
                "DELETE FROM team_document_files WHERE workspace_id = ?1 AND key = ?2 AND path = ?3 AND removed = 1",
            )
            .bind(&ws)
            .bind(key)
            .bind(path)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "UPDATE team_document_files SET sent_sha256 = ?4 WHERE workspace_id = ?1 AND key = ?2 AND path = ?3",
            )
            .bind(&ws)
            .bind(key)
            .bind(path)
            .bind(&hash.0)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    // ---- WS-SY-5 Documents from the team

    /// WS-SY-5: stores a document from the team, recorded as sent and synced so the change it causes
    /// is neither sent back nor counted as this person's.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-5
    pub async fn store_team_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
        bytes: Vec<u8>,
    ) -> Result<Sha256Hex, WorkspaceError> {
        check_result_path(path)?;
        if bytes.len() as u64 > TEAM_DOCUMENT_MAX_BYTES {
            return Err(WorkspaceError::FileTooLarge);
        }
        let place = self.documents_place(id, key).await?;
        let size = bytes.len() as u64;
        let now = Timestamp::now();
        let hash = self
            .files
            .store_fetched(place, path, bytes, None, now)
            .await
            .map_err(file_failed)?;
        sqlx::query(
            "INSERT INTO team_document_files (workspace_id, key, path, sha256, size_bytes, sent_sha256, \
             synced_sha256, removed, changed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?4, ?4, 0, ?6) \
             ON CONFLICT (workspace_id, key, path) DO UPDATE SET sha256 = excluded.sha256, \
             size_bytes = excluded.size_bytes, sent_sha256 = excluded.sha256, \
             synced_sha256 = excluded.sha256, removed = 0, changed_at = excluded.changed_at",
        )
        .bind(id.to_string())
        .bind(key)
        .bind(path)
        .bind(&hash.0)
        .bind(size_i64(size))
        .bind(now.to_wire())
        .execute(&self.pool)
        .await?;
        Ok(hash)
    }

    /// WS-SY-5: a document the team removed goes to ordin's Bin, from which the person can restore it.
    // spec: ordin-desktop/components/WorkspaceService#WS-SY-5
    pub async fn remove_team_document(
        &self,
        id: WorkspaceId,
        key: &str,
        path: &str,
    ) -> Result<(), WorkspaceError> {
        check_result_path(path)?;
        let place = self.documents_place(id, key).await?;
        self.files
            .move_to_bin(place, path)
            .await
            .map_err(file_failed)?;
        sqlx::query(
            "DELETE FROM team_document_files WHERE workspace_id = ?1 AND key = ?2 AND path = ?3",
        )
        .bind(id.to_string())
        .bind(key)
        .bind(path)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
