//! Links filed in the own folder's folders (WorkspaceService.md, amendment 2026-02-28, WS-LF-1 to
//! WS-LF-9). Filing is this service's record only: no File Service write, no working-copy change,
//! no Journal entry (WS-LF-8).

use ordin_files::{PlaceChange, PlaceChangeKind};
use ordin_types::domain::places::SourceLink;
use ordin_types::{SourceLinkId, WorkspaceId};
use sqlx::Row;

use crate::error::WorkspaceError;
use crate::log;
use crate::service::WorkspaceService;
use crate::store;

/// At most 20 folder levels (FS-FO-3).
const FILING_MAX_SEGMENTS: usize = 20;
/// At most 2 048 bytes, the column's CHECK.
const FILING_MAX_BYTES: usize = 2048;
/// The own folder's knowledge folder belongs to the Knowledge Service.
const KNOWLEDGE_FOLDER: &str = "knowledge";

/// *Filing path*: `/`-separated, no leading or trailing `/`, at most 20 segments and 2 048 bytes,
/// never `knowledge` or below it. `""` is the top.
// spec: ordin-desktop/components/WorkspaceService#WS-LF-3
pub(crate) fn is_filing_path(folder: &str) -> bool {
    if folder.is_empty() {
        return true;
    }
    if folder.len() > FILING_MAX_BYTES || folder.contains('\\') {
        return false;
    }
    let segments: Vec<&str> = folder.split('/').collect();
    if segments.len() > FILING_MAX_SEGMENTS
        || segments
            .iter()
            .any(|s| s.is_empty() || *s == "." || *s == "..")
    {
        return false;
    }
    segments[0] != KNOWLEDGE_FOLDER
}

/// True when `path` is `folder` or below it (`designs` holds `designs/2026`, not `designsX`).
pub(crate) fn at_or_below(path: &str, folder: &str) -> bool {
    path == folder
        || (path.len() > folder.len()
            && path.starts_with(folder)
            && path.as_bytes()[folder.len()] == b'/')
}

/// The parent of a filing path; `""` for a top folder.
pub(crate) fn parent_of(folder: &str) -> &str {
    folder.rfind('/').map_or("", |at| &folder[..at])
}

/// A folder `PlaceChange` path (`designs/`) as a filing path (`designs`); `None` for a file.
pub(crate) fn folder_of_change(path: &str) -> Option<&str> {
    path.strip_suffix('/').filter(|p| !p.is_empty())
}

impl WorkspaceService {
    /// WS-LF-3 as amended by WS-GR-4: `""` is always accepted; otherwise the path has the
    /// *Filing path* form and a group exists there (a row of `document_groups` not in the Bin, or a
    /// folder of the own folder on disk). Any refusal is `WS_LINK_FOLDER_NOT_FOUND`.
    // spec: ordin-desktop/components/WorkspaceService#WS-LF-3
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-4
    pub async fn check_link_folder(
        &self,
        id: WorkspaceId,
        folder: &str,
    ) -> Result<(), WorkspaceError> {
        let workspace = self.workspace(id).await?;
        self.folder_exists(id, workspace.own_folder_place_id, folder)
            .await
    }

    // spec: ordin-desktop/components/WorkspaceService#WS-GR-4
    pub(crate) async fn folder_exists(
        &self,
        id: WorkspaceId,
        own: ordin_types::PlaceId,
        folder: &str,
    ) -> Result<(), WorkspaceError> {
        if folder.is_empty() {
            return Ok(());
        }
        if !is_filing_path(folder) {
            return Err(WorkspaceError::LinkFolderNotFound);
        }
        match self.group_exists(id, own, folder).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(WorkspaceError::LinkFolderNotFound),
            Err(error) => Err(error),
        }
    }

    /// WS-LF-2: files one link of the workspace in `folder`.
    // spec: ordin-desktop/components/WorkspaceService#WS-LF-2
    pub async fn file_link(
        &self,
        link: SourceLinkId,
        folder: &str,
    ) -> Result<SourceLink, WorkspaceError> {
        let stored = store::load_link(&self.pool, link).await?;
        let workspace = self.workspace(stored.workspace_id).await?;
        if workspace.state == ordin_types::domain::places::WorkspaceState::InBin {
            return Err(WorkspaceError::NotFound);
        }
        self.folder_exists(workspace.id, workspace.own_folder_place_id, folder)
            .await?;
        if stored.filed_in == folder {
            return Ok(stored);
        }
        sqlx::query("UPDATE source_links SET filed_in = ?2, filed_before_bin = NULL WHERE id = ?1")
            .bind(link.to_string())
            .bind(folder)
            .execute(&self.pool)
            .await?;
        log::link_filed(workspace.id, link);
        self.changed(workspace.id).await;
        store::load_link(&self.pool, link).await
    }

    /// WS-LF-6: before a folder of the own folder goes to the Bin, every link filed at or below it
    /// goes to its parent and remembers where it was. Returns how many links moved.
    // spec: ordin-desktop/components/WorkspaceService#WS-LF-6
    pub async fn refile_for_bin(
        &self,
        id: WorkspaceId,
        folder: &str,
    ) -> Result<u32, WorkspaceError> {
        let moved = self.refile_for_bin_quiet(id, folder).await?;
        if moved > 0 {
            self.changed(id).await;
        }
        Ok(moved)
    }

    /// `refile_for_bin` without its `workspace_changed`, for a caller that sends its own
    /// (`bin_group`, WS-GR-7).
    pub(crate) async fn refile_for_bin_quiet(
        &self,
        id: WorkspaceId,
        folder: &str,
    ) -> Result<u32, WorkspaceError> {
        self.workspace(id).await?;
        if folder.is_empty() || !is_filing_path(folder) {
            return Ok(0);
        }
        let parent = parent_of(folder);
        // One statement, so the read and the write cannot be split by another writer.
        let moved = sqlx::query(
            "UPDATE source_links SET filed_before_bin = filed_in, filed_in = ?3 \
             WHERE workspace_id = ?1 AND (filed_in = ?2 OR substr(filed_in, 1, length(?2) + 1) = ?2 || '/')",
        )
        .bind(id.to_string())
        .bind(folder)
        .bind(parent)
        .execute(&self.pool)
        .await?
        .rows_affected() as u32;
        if moved > 0 {
            log::links_refiled(id, moved);
        }
        Ok(moved)
    }

    /// WS-LF-7: after a binned folder is restored, every link whose `filed_before_bin` is at or
    /// below it goes back when WS-LF-3 accepts that folder; `filed_before_bin` is cleared either way.
    // spec: ordin-desktop/components/WorkspaceService#WS-LF-7
    pub async fn refile_after_restore(
        &self,
        id: WorkspaceId,
        folder: &str,
    ) -> Result<u32, WorkspaceError> {
        let moved = self.refile_after_restore_quiet(id, folder).await?;
        if let Some(moved) = moved {
            log::links_refiled(id, moved);
            self.changed(id).await;
            return Ok(moved);
        }
        Ok(0)
    }

    /// `refile_after_restore` without its log line and `workspace_changed`, for a caller that sends
    /// its own (`restore_group`, WS-GR-8). `None` when no link remembered a folder at or below
    /// `folder`.
    pub(crate) async fn refile_after_restore_quiet(
        &self,
        id: WorkspaceId,
        folder: &str,
    ) -> Result<Option<u32>, WorkspaceError> {
        let workspace = self.workspace(id).await?;
        if folder.is_empty() || !is_filing_path(folder) {
            return Ok(None);
        }
        let rows = {
            let mut conn = self.pool.acquire().await?;
            filed_rows(&mut conn, id).await?
        };
        let mut back: Vec<(String, Option<String>)> = Vec::new();
        for (link, _, before) in rows {
            let Some(before) = before else { continue };
            if !at_or_below(&before, folder) {
                continue;
            }
            let accepted = self
                .folder_exists(id, workspace.own_folder_place_id, &before)
                .await
                .is_ok();
            back.push((link, accepted.then_some(before)));
        }
        if back.is_empty() {
            return Ok(None);
        }
        let mut tx = self.pool.begin().await?;
        let mut moved = 0u32;
        for (link, to) in &back {
            match to {
                Some(to) => {
                    sqlx::query(
                        "UPDATE source_links SET filed_in = ?2, filed_before_bin = NULL WHERE id = ?1",
                    )
                    .bind(link)
                    .bind(to)
                    .execute(&mut *tx)
                    .await?;
                    moved += 1;
                }
                None => {
                    sqlx::query("UPDATE source_links SET filed_before_bin = NULL WHERE id = ?1")
                        .bind(link)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }
        tx.commit().await?;
        Ok(Some(moved))
    }

    /// WS-LF-4 and WS-LF-5: a folder of a workspace's own folder renamed or removed, by Ordin or
    /// another app. A failure is logged and left for the next change of that place.
    pub(crate) async fn refile_for_place_change(&self, change: &PlaceChange) {
        let Some(folder) = folder_of_change(&change.path) else {
            return;
        };
        if !matches!(
            change.change,
            PlaceChangeKind::Renamed { .. } | PlaceChangeKind::Removed
        ) {
            return;
        }
        let rows = sqlx::query("SELECT id FROM workspaces WHERE own_folder_place_id = ?1")
            .bind(change.place_id.to_string())
            .fetch_all(&self.pool)
            .await;
        let Ok(rows) = rows else { return };
        for row in &rows {
            let Ok(ws) = store::id_of::<WorkspaceId>(row, "id") else {
                continue;
            };
            let outcome = match &change.change {
                PlaceChangeKind::Renamed { from } => match folder_of_change(from) {
                    Some(from) => self.refile_renamed(ws, from, folder).await,
                    None => Ok(0),
                },
                _ => self.refile_removed(ws, folder).await,
            };
            match outcome {
                Ok(0) => {}
                Ok(moved) => {
                    log::links_refiled(ws, moved);
                    self.changed(ws).await;
                }
                Err(_) => log::links_refile_failed(ws),
            }
        }
    }

    /// WS-LF-4: the prefix `from` becomes `to` in `filed_in` and, separately, `filed_before_bin`.
    // spec: ordin-desktop/components/WorkspaceService#WS-LF-4
    async fn refile_renamed(
        &self,
        id: WorkspaceId,
        from: &str,
        to: &str,
    ) -> Result<u32, WorkspaceError> {
        let mut conn = self.pool.acquire().await?;
        reprefix_links(&mut conn, id, from, to).await
    }

    /// WS-LF-5: each link at or below `folder` goes to the nearest folder above it that WS-LF-3
    /// still accepts, checked now (a folder already restored keeps its links).
    // spec: ordin-desktop/components/WorkspaceService#WS-LF-5
    async fn refile_removed(&self, id: WorkspaceId, folder: &str) -> Result<u32, WorkspaceError> {
        let workspace = self.workspace(id).await?;
        let rows = {
            let mut conn = self.pool.acquire().await?;
            filed_rows(&mut conn, id).await?
        };
        let mut targets: Vec<(String, String)> = Vec::new();
        for (link, filed_in, _) in rows {
            if !at_or_below(&filed_in, folder) {
                continue;
            }
            let mut at = filed_in.as_str();
            while self
                .folder_exists(id, workspace.own_folder_place_id, at)
                .await
                .is_err()
            {
                at = parent_of(at);
            }
            if at != filed_in {
                targets.push((link, at.to_owned()));
            }
        }
        if targets.is_empty() {
            return Ok(0);
        }
        let mut tx = self.pool.begin().await?;
        for (link, to) in &targets {
            sqlx::query("UPDATE source_links SET filed_in = ?2 WHERE id = ?1")
                .bind(link)
                .bind(to)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(targets.len() as u32)
    }
}

/// `(id, filed_in, filed_before_bin)` of every link of a workspace.
async fn filed_rows(
    conn: &mut sqlx::SqliteConnection,
    id: WorkspaceId,
) -> Result<Vec<(String, String, Option<String>)>, WorkspaceError> {
    let rows = sqlx::query(
        "SELECT id, filed_in, filed_before_bin FROM source_links WHERE workspace_id = ?1",
    )
    .bind(id.to_string())
    .fetch_all(&mut *conn)
    .await?;
    rows.iter()
        .map(|row| {
            Ok((
                row.try_get::<String, _>("id")?,
                row.try_get::<String, _>("filed_in")?,
                row.try_get::<Option<String>, _>("filed_before_bin")?,
            ))
        })
        .collect()
}

/// WS-LF-4 and WS-GR-6: the prefix `from` becomes `to` in `filed_in` and, separately,
/// `filed_before_bin`, of every link of the workspace at or below `from`. One statement, so it can
/// run inside a caller's transaction.
// spec: ordin-desktop/components/WorkspaceService#WS-LF-4
pub(crate) async fn reprefix_links(
    conn: &mut sqlx::SqliteConnection,
    id: WorkspaceId,
    from: &str,
    to: &str,
) -> Result<u32, WorkspaceError> {
    let moved = sqlx::query(
        "UPDATE source_links SET \
           filed_in = CASE WHEN filed_in = ?2 OR substr(filed_in, 1, length(?2) + 1) = ?2 || '/' \
             THEN ?3 || substr(filed_in, length(?2) + 1) ELSE filed_in END, \
           filed_before_bin = CASE WHEN filed_before_bin = ?2 OR substr(filed_before_bin, 1, length(?2) + 1) = ?2 || '/' \
             THEN ?3 || substr(filed_before_bin, length(?2) + 1) ELSE filed_before_bin END \
         WHERE workspace_id = ?1 AND ( \
           filed_in = ?2 OR substr(filed_in, 1, length(?2) + 1) = ?2 || '/' \
           OR filed_before_bin = ?2 OR substr(filed_before_bin, 1, length(?2) + 1) = ?2 || '/')",
    )
    .bind(id.to_string())
    .bind(from)
    .bind(to)
    .execute(&mut *conn)
    .await?
    .rows_affected() as u32;
    Ok(moved)
}
