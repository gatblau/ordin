//! Groups of the Documents tree (WorkspaceService.md, amendment 2026-02-28, WS-GR-1 to WS-GR-13).
//! A folder of a workspace's Documents tree is a group of Ordin's: it holds own files and links
//! alike, and has a folder on disk, inside the own folder, only while it holds own files. A group
//! exists when a row of `document_groups` not in the Bin names it, or when its folder is on disk.
//! Groups never change a link's origin or working copy and write no Journal entry; log lines carry
//! ids and counts only (WS-GR-13).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ordin_files::{FolderBinTicket, FolderSort, PlaceChange, PlaceChangeKind};
use ordin_types::domain::places::{SourceLinkKind, SourceLinkState, Workspace, WorkspaceState};
use ordin_types::time::Timestamp;
use ordin_types::{PlaceId, WorkspaceId};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::error::{file_failed, WorkspaceError};
use crate::filing::{folder_of_change, is_filing_path, parent_of, reprefix_links};
use crate::log;
use crate::service::{lock, WorkspaceService};
use crate::store;

/// WS-GR-11: the listing of a workspace is written at most once every 2 s.
pub(crate) const LISTING_INTERVAL: Duration = Duration::from_secs(2);

/// Rows at or below `?2` (`designs` holds `designs/2026`, not `designsX`).
const AT_OR_BELOW: &str = "(path = ?2 OR substr(path, 1, length(?2) + 1) = ?2 || '/')";

/// One group of the Documents tree (2C W-GR-1). `path` is a *Group path*, without a trailing `/`.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GroupEntry {
    pub path: String,
    pub name: String,
    pub has_folder: bool,
}

/// The undo record of `bin_group` (2C W-GR-2); `folder_ticket` is absent when the group had no
/// folder on disk.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-2
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GroupBinTicket {
    pub workspace_id: WorkspaceId,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_ticket: Option<FolderBinTicket>,
}

/// A *Group path*: a *Filing path* that is not the top.
fn is_group_path(path: &str) -> bool {
    !path.is_empty() && is_filing_path(path)
}

/// The last segment of a group path.
fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn joined(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    }
}

/// The folder argument of `list_folder` for a group path; `""` is the own folder's root.
fn listed(path: &str) -> String {
    if path.is_empty() {
        String::new()
    } else {
        format!("{path}/")
    }
}

impl WorkspaceService {
    // ---- shared checks

    /// True when the group's folder is on disk in the own folder.
    pub(crate) async fn has_folder(&self, own: PlaceId, path: &str) -> bool {
        self.files
            .list_folder(own, &listed(path), FolderSort::NameAsc, None)
            .await
            .is_ok()
    }

    /// `(folder_made, in_bin)` of the row at `path`, when there is one.
    async fn group_row(
        &self,
        id: WorkspaceId,
        path: &str,
    ) -> Result<Option<(bool, bool)>, WorkspaceError> {
        let row = sqlx::query(
            "SELECT folder_made, in_bin FROM document_groups WHERE workspace_id = ?1 AND path = ?2",
        )
        .bind(id.to_string())
        .bind(path)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(row) => Ok(Some((
                row.try_get::<i64, _>("folder_made")? == 1,
                row.try_get::<i64, _>("in_bin")? == 1,
            ))),
            None => Ok(None),
        }
    }

    /// WS-GR-1: a group exists at `path` when a row not in the Bin names it, or its folder is on
    /// disk. The top (`""`) is not a group.
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-1
    pub(crate) async fn group_exists(
        &self,
        id: WorkspaceId,
        own: PlaceId,
        path: &str,
    ) -> Result<bool, WorkspaceError> {
        if !is_group_path(path) {
            return Ok(false);
        }
        if let Some((_, false)) = self.group_row(id, path).await? {
            return Ok(true);
        }
        Ok(self.has_folder(own, path).await)
    }

    /// True when an entry called `name` (any case: the disks of macOS and Windows ignore it) is on
    /// disk in the folder of `parent`. A parent with no folder on disk holds nothing.
    async fn name_on_disk(&self, own: PlaceId, parent: &str, name: &str) -> bool {
        // WS-GR-2 asks what is on disk, which the index may not show yet.
        if let Ok(places) = self.files.places(&[own], false).await {
            if let Some(place) = places.into_iter().next() {
                let mut on_disk = PathBuf::from(place.path);
                on_disk.extend(parent.split('/').filter(|part| !part.is_empty()));
                if tokio::fs::symlink_metadata(on_disk.join(name))
                    .await
                    .is_ok()
                {
                    return true;
                }
            }
        }
        let folder = listed(parent);
        let wanted = name.to_lowercase();
        let mut cursor = None;
        loop {
            let Ok(page) = self
                .files
                .list_folder(own, &folder, FolderSort::NameAsc, cursor)
                .await
            else {
                return false;
            };
            if page.items.iter().any(|e| e.name.to_lowercase() == wanted) {
                return true;
            }
            match page.next_cursor {
                Some(next) => cursor = Some(next),
                None => return false,
            }
        }
    }

    /// The paths of the workspace's rows not in the Bin, sorted.
    async fn group_paths(&self, id: WorkspaceId) -> Result<Vec<String>, WorkspaceError> {
        let rows = sqlx::query(
            "SELECT path FROM document_groups WHERE workspace_id = ?1 AND in_bin = 0 ORDER BY path",
        )
        .bind(id.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| Ok(row.try_get::<String, _>("path")?))
            .collect()
    }

    // ---- the Public Interface

    /// WS-GR-2: records a group below `parent`. Nothing is written on disk.
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-2
    pub async fn create_group(
        &self,
        id: WorkspaceId,
        parent: &str,
        name: &str,
    ) -> Result<GroupEntry, WorkspaceError> {
        let workspace = self.workspace(id).await?;
        if workspace.state == WorkspaceState::InBin {
            return Err(WorkspaceError::NotFound);
        }
        let own = workspace.own_folder_place_id;
        if !parent.is_empty() && !self.group_exists(id, own, parent).await? {
            return Err(WorkspaceError::GroupNotFound);
        }
        ordin_files::check_name(name).map_err(|_| WorkspaceError::FileNameInvalid)?;
        let path = joined(parent, name);
        if !is_group_path(&path) {
            return Err(WorkspaceError::FileNameInvalid);
        }
        if self.group_exists(id, own, &path).await? || self.name_on_disk(own, parent, name).await {
            return Err(WorkspaceError::GroupExists);
        }
        // A row left in the Bin at this path gives way to the new group.
        sqlx::query(
            "INSERT INTO document_groups (workspace_id, path, folder_made, in_bin, added_at) \
             VALUES (?1, ?2, 0, 0, ?3) \
             ON CONFLICT (workspace_id, path) DO UPDATE SET folder_made = 0, in_bin = 0, added_at = excluded.added_at",
        )
        .bind(id.to_string())
        .bind(&path)
        .bind(Timestamp::now().to_wire())
        .execute(&self.pool)
        .await?;
        log::group_event("group_made", id);
        self.changed(id).await;
        Ok(GroupEntry {
            path,
            name: name.to_owned(),
            has_folder: false,
        })
    }

    /// WS-GR-3: the groups directly below `parent` that have no folder on disk, sorted by name
    /// (byte order of the name lower-cased). Groups with a folder are listed by `files.list_folder`.
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-3
    pub async fn groups(
        &self,
        id: WorkspaceId,
        parent: &str,
    ) -> Result<Vec<GroupEntry>, WorkspaceError> {
        let workspace = self.workspace(id).await?;
        let own = workspace.own_folder_place_id;
        if !parent.is_empty() && !self.group_exists(id, own, parent).await? {
            return Err(WorkspaceError::GroupNotFound);
        }
        let mut out = Vec::new();
        for path in self.group_paths(id).await? {
            if parent_of(&path) != parent || self.has_folder(own, &path).await {
                continue;
            }
            out.push(GroupEntry {
                name: name_of(&path).to_owned(),
                path,
                has_folder: false,
            });
        }
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name))
        });
        Ok(out)
    }

    /// WS-GR-5: makes the group's folder on disk, and those above it, top first, when missing.
    /// Folders already made stay when a later one fails.
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-5
    pub async fn ensure_group_folder(
        &self,
        id: WorkspaceId,
        path: &str,
    ) -> Result<(), WorkspaceError> {
        let workspace = self.workspace(id).await?;
        let own = workspace.own_folder_place_id;
        if !self.group_exists(id, own, path).await? {
            return Err(WorkspaceError::GroupNotFound);
        }
        let mut at = String::new();
        for segment in path.split('/') {
            let parent = at.clone();
            at = joined(&parent, segment);
            if self.has_folder(own, &at).await {
                continue;
            }
            self.files
                .create_folder(own, &parent, segment)
                .await
                .map_err(file_failed)?;
            // WS-GR-1: Ordin made this folder, so only Ordin removes it again (WS-GR-9).
            sqlx::query(
                "INSERT INTO document_groups (workspace_id, path, folder_made, in_bin, added_at) \
                 VALUES (?1, ?2, 1, 0, ?3) \
                 ON CONFLICT (workspace_id, path) DO UPDATE SET folder_made = 1",
            )
            .bind(id.to_string())
            .bind(&at)
            .bind(Timestamp::now().to_wire())
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    /// WS-GR-6: renames a group, its folder on disk first when it has one; the rows and the links'
    /// filing at or below it take the new prefix in one transaction.
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-6
    pub async fn rename_group(
        &self,
        id: WorkspaceId,
        path: &str,
        new_name: &str,
    ) -> Result<GroupEntry, WorkspaceError> {
        let workspace = self.workspace(id).await?;
        let own = workspace.own_folder_place_id;
        if !self.group_exists(id, own, path).await? {
            return Err(WorkspaceError::GroupNotFound);
        }
        ordin_files::check_name(new_name).map_err(|_| WorkspaceError::FileNameInvalid)?;
        let new_path = joined(parent_of(path), new_name);
        if !is_group_path(&new_path) {
            return Err(WorkspaceError::FileNameInvalid);
        }
        if new_path == path {
            return Ok(GroupEntry {
                has_folder: self.has_folder(own, path).await,
                name: new_name.to_owned(),
                path: new_path,
            });
        }
        // A change of case only finds the group itself on a disk that ignores case.
        let case_only = new_path.to_lowercase() == path.to_lowercase();
        if !case_only && self.group_exists(id, own, &new_path).await? {
            return Err(WorkspaceError::GroupExists);
        }
        if self.has_folder(own, path).await {
            self.files
                .rename_entry(own, path, new_name)
                .await
                .map_err(file_failed)?;
        }
        let mut tx = self.pool.begin().await?;
        reprefix_groups(&mut tx, id, path, &new_path).await?;
        reprefix_links(&mut tx, id, path, &new_path).await?;
        tx.commit().await?;
        log::group_event("group_renamed", id);
        self.changed(id).await;
        Ok(GroupEntry {
            has_folder: self.has_folder(own, &new_path).await,
            name: new_name.to_owned(),
            path: new_path,
        })
    }

    /// WS-GR-7: moves a group to the Bin, its folder on disk first when it has one; its links go to
    /// its parent and remember where they were (WS-LF-6).
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-7
    pub async fn bin_group(
        &self,
        id: WorkspaceId,
        path: &str,
    ) -> Result<GroupBinTicket, WorkspaceError> {
        let workspace = self.workspace(id).await?;
        let own = workspace.own_folder_place_id;
        if !self.group_exists(id, own, path).await? {
            return Err(WorkspaceError::GroupNotFound);
        }
        let folder_ticket = if self.has_folder(own, path).await {
            Some(
                self.files
                    .move_folder_to_bin(own, &listed(path))
                    .await
                    .map_err(file_failed)?,
            )
        } else {
            None
        };
        self.refile_for_bin_quiet(id, path).await?;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE document_groups SET in_bin = 1 WHERE workspace_id = ?1 AND {AT_OR_BELOW}"
        )))
        .bind(id.to_string())
        .bind(path)
        .execute(&self.pool)
        .await?;
        self.changed(id).await;
        Ok(GroupBinTicket {
            workspace_id: id,
            path: path.to_owned(),
            folder_ticket,
        })
    }

    /// WS-GR-8: brings a binned group back, its folder first when it had one; its links go back to
    /// where they were (WS-LF-7).
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-8
    pub async fn restore_group(
        &self,
        ticket: GroupBinTicket,
    ) -> Result<GroupEntry, WorkspaceError> {
        let id = ticket.workspace_id;
        let workspace = self.workspace(id).await?;
        let own = workspace.own_folder_place_id;
        if !is_group_path(&ticket.path) {
            return Err(WorkspaceError::GroupNotFound);
        }
        if self.group_exists(id, own, &ticket.path).await? {
            return Err(WorkspaceError::GroupExists);
        }
        if let Some(folder) = &ticket.folder_ticket {
            // SPEC-GAP-1: WS-GR-8 names no code for a ticket whose folder is not in this
            // workspace's own folder; it is refused as no group here, and nothing is restored.
            if folder.place_id != own {
                return Err(WorkspaceError::GroupNotFound);
            }
            self.files
                .restore_folder_from_bin(folder)
                .await
                .map_err(file_failed)?;
        }
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE document_groups SET in_bin = 0 WHERE workspace_id = ?1 AND {AT_OR_BELOW}"
        )))
        .bind(id.to_string())
        .bind(&ticket.path)
        .execute(&self.pool)
        .await?;
        self.refile_after_restore_quiet(id, &ticket.path).await?;
        self.changed(id).await;
        Ok(GroupEntry {
            name: name_of(&ticket.path).to_owned(),
            has_folder: self.has_folder(own, &ticket.path).await,
            path: ticket.path,
        })
    }

    // ---- following the disk (WS-GR-9, WS-GR-10)

    /// One File Service change on a workspace's own folder: a file removed or moved away may leave
    /// a folder Ordin made empty (WS-GR-9); a folder renamed or removed in another app takes the
    /// rows with it (WS-GR-10). Runs before WS-LF-4 and WS-LF-5 refile the links.
    pub(crate) async fn groups_for_place_change(&self, change: &PlaceChange) {
        let is_folder = change.path.ends_with('/');
        if is_folder && change.by_ordin {
            // WS-GR-6 to WS-GR-9 already changed the rows.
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
            if is_folder {
                self.follow_folder_change(ws, change).await;
            } else {
                self.remove_emptied_folders(ws, change).await;
            }
        }
    }

    /// WS-GR-9: the folder that held the file, and each above it, nearest first, goes when Ordin
    /// made it and it is empty; at the first refusal nothing above is tried. The group stays.
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-9
    async fn remove_emptied_folders(&self, id: WorkspaceId, change: &PlaceChange) {
        let held_by = match &change.change {
            PlaceChangeKind::Removed => parent_of(&change.path),
            PlaceChangeKind::Renamed { from } => parent_of(from),
            _ => return,
        };
        let mut folder = held_by.to_owned();
        let mut removed = 0u32;
        while is_group_path(&folder) {
            if !matches!(self.group_row(id, &folder).await, Ok(Some((true, _)))) {
                break;
            }
            if self
                .files
                .remove_empty_folder(change.place_id, &folder)
                .await
                .is_err()
            {
                break;
            }
            let cleared = sqlx::query(
                "UPDATE document_groups SET folder_made = 0 WHERE workspace_id = ?1 AND path = ?2",
            )
            .bind(id.to_string())
            .bind(&folder)
            .execute(&self.pool)
            .await;
            if cleared.is_err() {
                break;
            }
            log::group_event("group_folder_removed", id);
            removed += 1;
            folder = parent_of(&folder).to_owned();
        }
        if removed > 0 {
            self.changed(id).await;
        }
    }

    /// WS-GR-10: a folder renamed in another app re-prefixes the rows at or below it, as WS-GR-6
    /// does; a folder removed deletes them (WS-LF-5 then refiles their links). A folder created
    /// needs nothing: a folder on disk is a group.
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-10
    async fn follow_folder_change(&self, id: WorkspaceId, change: &PlaceChange) {
        let Some(folder) = folder_of_change(&change.path) else {
            return;
        };
        let outcome: Result<u64, WorkspaceError> = match &change.change {
            PlaceChangeKind::Renamed { from } => match folder_of_change(from) {
                Some(from) => self.reprefix_groups_now(id, from, folder).await,
                None => Ok(0),
            },
            PlaceChangeKind::Removed => sqlx::query(sqlx::AssertSqlSafe(format!(
                "DELETE FROM document_groups WHERE workspace_id = ?1 AND {AT_OR_BELOW}"
            )))
            .bind(id.to_string())
            .bind(folder)
            .execute(&self.pool)
            .await
            .map(|done| done.rows_affected())
            .map_err(WorkspaceError::from),
            _ => Ok(0),
        };
        match outcome {
            Ok(0) => {}
            Ok(_) => self.changed(id).await,
            Err(_) => log::background_failed("group_rows", "WS_DATASTORE_UNAVAILABLE"),
        }
    }

    async fn reprefix_groups_now(
        &self,
        id: WorkspaceId,
        from: &str,
        to: &str,
    ) -> Result<u64, WorkspaceError> {
        let mut tx = self.pool.begin().await?;
        let moved = reprefix_groups(&mut tx, id, from, to).await?;
        tx.commit().await?;
        Ok(moved)
    }

    // ---- the listing for agents (WS-GR-11)

    /// WS-GR-11: writes the workspace's listing now, then at most once every 2 s while changes keep
    /// arriving (a change within the 2 s writes once more after them).
    // spec: ordin-desktop/components/WorkspaceService#WS-GR-11
    pub(crate) fn schedule_listing(&self, id: WorkspaceId) {
        {
            let mut due = lock(&self.listing_due);
            if let Some(again) = due.get_mut(&id) {
                *again = true;
                return;
            }
            due.insert(id, false);
        }
        let Some(service) = self.me.upgrade() else {
            lock(&self.listing_due).remove(&id);
            return;
        };
        self.spawn(async move { service.listing_loop(id).await });
    }

    async fn listing_loop(self: Arc<Self>, id: WorkspaceId) {
        loop {
            self.write_group_listing(id).await;
            tokio::time::sleep(LISTING_INTERVAL).await;
            let again = {
                let mut due = lock(&self.listing_due);
                match due.get_mut(&id) {
                    Some(again) if *again => {
                        *again = false;
                        true
                    }
                    _ => {
                        due.remove(&id);
                        false
                    }
                }
            };
            if !again {
                return;
            }
        }
    }

    /// One write of the listing. A workspace deleted meanwhile has nothing to write; a failure is
    /// logged and written again on the next change.
    pub(crate) async fn write_group_listing(&self, id: WorkspaceId) {
        let Ok(workspace) = self.workspace(id).await else {
            return;
        };
        let written = match self.group_listing(&workspace).await {
            Ok(bytes) => self
                .files
                .write_listing(workspace.own_folder_place_id, bytes)
                .await
                .is_ok(),
            Err(_) => false,
        };
        if !written {
            log::group_listing_failed(id);
        }
    }

    /// The Markdown of WS-GR-11 for one workspace.
    async fn group_listing(&self, workspace: &Workspace) -> Result<Vec<u8>, WorkspaceError> {
        let own = workspace.own_folder_place_id;
        let root = self
            .files
            .places(&[own], false)
            .await
            .map_err(file_failed)?
            .into_iter()
            .next()
            .map(|place| place.path)
            .ok_or(WorkspaceError::FilesFailed)?;
        // Path → has a folder on disk.
        let mut groups: BTreeMap<String, bool> = BTreeMap::new();
        for path in self.disk_folders(own).await {
            groups.insert(path, true);
        }
        for path in self.group_paths(workspace.id).await? {
            groups.entry(path).or_insert(false);
        }
        let mut links: HashMap<String, Vec<ListedLink>> = HashMap::new();
        for link in self.links_of(workspace.id).await? {
            if link.state != SourceLinkState::Active {
                continue;
            }
            let location = match link.place_id {
                Some(place) => match self.files.places(&[place], false).await {
                    Ok(found) => found
                        .into_iter()
                        .next()
                        .map(|p| p.path)
                        .unwrap_or_else(|| link.origin_location.clone()),
                    Err(_) => link.origin_location.clone(),
                },
                None => link.origin_location.clone(),
            };
            if !link.filed_in.is_empty() {
                groups.entry(link.filed_in.clone()).or_insert(false);
            }
            links.entry(link.filed_in).or_default().push(ListedLink {
                name: link.display_name,
                kind: link.kind,
                location,
            });
        }
        Ok(render_listing(&root, &groups, &mut links).into_bytes())
    }

    /// Every folder on disk in the own folder that is a group (not `knowledge`, never `.ordin/`,
    /// at most 20 levels), through the File Service's listing.
    async fn disk_folders(&self, own: PlaceId) -> Vec<String> {
        let mut out = Vec::new();
        let mut queue = VecDeque::from([String::new()]);
        while let Some(folder) = queue.pop_front() {
            let mut cursor = None;
            loop {
                let Ok(page) = self
                    .files
                    .list_folder(own, &listed(&folder), FolderSort::NameAsc, cursor)
                    .await
                else {
                    break;
                };
                for entry in page.items.iter().filter(|e| e.is_folder) {
                    let path = entry.path.trim_end_matches('/').to_owned();
                    if !is_group_path(&path) {
                        continue;
                    }
                    queue.push_back(path.clone());
                    out.push(path);
                }
                match page.next_cursor {
                    Some(next) => cursor = Some(next),
                    None => break,
                }
            }
        }
        out
    }
}

/// The rows at or below `from` take the prefix `to` (WS-GR-6, WS-GR-10). Rows left in the Bin at
/// or below `to` give way first, so the primary key holds.
async fn reprefix_groups(
    conn: &mut sqlx::SqliteConnection,
    id: WorkspaceId,
    from: &str,
    to: &str,
) -> Result<u64, WorkspaceError> {
    if from.to_lowercase() != to.to_lowercase() {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM document_groups WHERE workspace_id = ?1 AND in_bin = 1 AND {AT_OR_BELOW}"
        )))
        .bind(id.to_string())
        .bind(to)
        .execute(&mut *conn)
        .await?;
    }
    let moved = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE document_groups SET path = ?3 || substr(path, length(?2) + 1) \
         WHERE workspace_id = ?1 AND {AT_OR_BELOW}"
    )))
    .bind(id.to_string())
    .bind(from)
    .bind(to)
    .execute(&mut *conn)
    .await?
    .rows_affected();
    Ok(moved)
}

/// One link line of the listing.
pub(crate) struct ListedLink {
    pub(crate) name: String,
    pub(crate) kind: SourceLinkKind,
    pub(crate) location: String,
}

/// The name a person reads for a link's kind in the listing.
fn kind_label(kind: SourceLinkKind) -> &'static str {
    match kind {
        SourceLinkKind::LocalFolder => "This computer",
        SourceLinkKind::GitRepositoryFolder | SourceLinkKind::GitRemote => "Code repository",
        SourceLinkKind::SharepointLocation => "SharePoint",
        SourceLinkKind::ConfluenceLocation => "Confluence",
        SourceLinkKind::JiraIssue => "Jira",
    }
}

/// One line of text: a line break in a display name or path would start a new Markdown line.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// WS-GR-11's Markdown: the top's links under `## (top)`, then every group sorted by path, each
/// with *Your files* when it has a folder on disk and its links sorted by display name.
// spec: ordin-desktop/components/WorkspaceService#WS-GR-11
pub(crate) fn render_listing(
    root: &str,
    groups: &BTreeMap<String, bool>,
    links: &mut HashMap<String, Vec<ListedLink>>,
) -> String {
    let mut out = String::from(
        "# Documents in this workspace\n\nWritten by Ordin. Each heading is a folder of the \
         Documents tree; under it are the documents it holds and where each is on this computer.\n",
    );
    let has_top = links.get("").is_some_and(|top| !top.is_empty());
    let mut section = |out: &mut String, heading: &str, folder: Option<String>, key: &str| {
        out.push_str(&format!("\n## {}\n", one_line(heading)));
        if let Some(folder) = folder {
            out.push_str(&format!("- Your files: {}\n", one_line(&folder)));
        }
        if let Some(listed) = links.get_mut(key) {
            listed.sort_by(|a, b| {
                a.name
                    .to_lowercase()
                    .cmp(&b.name.to_lowercase())
                    .then_with(|| a.name.cmp(&b.name))
            });
            for link in listed.iter() {
                out.push_str(&format!(
                    "- {} ({}): {}\n",
                    one_line(&link.name),
                    kind_label(link.kind),
                    one_line(&link.location)
                ));
            }
        }
    };
    if has_top {
        section(&mut out, "(top)", None, "");
    }
    for (path, has_folder) in groups {
        let folder = has_folder.then(|| {
            path.split('/')
                .fold(PathBuf::from(root), |at, segment| at.join(segment))
                .to_string_lossy()
                .into_owned()
        });
        section(&mut out, path, folder, path);
    }
    out
}
