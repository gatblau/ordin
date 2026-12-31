//! A team workspace stays in step by itself (TeamKnowledgeService.md amendment 2026-12-12, ADR-141):
//! the schedule (TW-SY-3), when a share is allowed (TW-SY-4), the standing approval (TW-SY-5), what a
//! share carries and a get takes in besides knowledge (TW-SY-1, TW-SY-2), the later share winning
//! (TW-SY-7), **Sync with the team now**, pause and resume (TW-SY-8, TW-SY-10), local folders
//! (TW-SY-9), the status (TW-SY-11), what goes wrong (TW-SY-12) and quitting (TW-SY-13).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use git2::Oid;
use ordin_types::domain::runs::DashboardSource;
use ordin_types::domain::{SourceLink, SourceLinkKind, SourceLinkState, TeamAccess};
use ordin_types::num::Sha256Hex;
use ordin_types::time::Timestamp;
use ordin_types::{
    ApprovalId, DashboardId, PlaceId, SourceLinkId, TeamActivityId, WorkflowId, WorkspaceId,
};
use ordin_workspaces::{LocalFolderSurvey, WorkspaceError};
use sqlx::Row;

use crate::error::TeamError;
use crate::files::{self, PathKind, TeamDocumentsFolderFile};
use crate::git;
use crate::model::*;
use crate::ports::{TeamDashboardHere, TeamDashboardIn};
use crate::service::{lock, sha256_hex, TeamKnowledgeService, Tip};
use crate::store::{self, Binding, ShareScope};
use crate::sync::Plan;
use crate::text;

// spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
mod minutes;
mod register;
pub use register::RegisterSync;

/// TW-SY-28: at most this many folders in each list.
const FOLDERS_IN_SIGHT_MAX: usize = 100;
/// TW-SY-28 item 2: a copy is said for 14 days.
const COPIED_IN_SIGHT_MS: i64 = 14 * 24 * 60 * 60 * 1000;

/// TW-SY-28 item 2: a file the system makes by itself, not counted as left behind.
fn system_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(name, ".DS_Store" | "Thumbs.db" | "desktop.ini") || name.starts_with("._")
}

/// At most 5,000 copied documents taken in per get (TW-SY-2 step 2).
const MAX_DOCUMENTS_PER_GET: usize = 5_000;
/// TW-SY-7 step 2: the revwalk of TW-J step 2.
const HISTORY_LIMIT: usize = 2_000;
/// TW-SY-9 step 2: a link's survey is read at most once a minute.
const SURVEY_TTL: Duration = Duration::from_secs(60);
/// `TeamFolderOffer.too_large_files` holds at most 20 names.
const OFFER_NAMES: usize = 20;

/// The intervals of TW-SY-3 and SA-TEAM-SY-05. The defaults are the specification's values; a test
/// build may shorten them through [`TeamKnowledgeService::set_sync_timing`] so a journey does not wait
/// for real minutes (plan 42 RISK-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncTiming {
    /// The get cycle: every 300 s, the first at an offset in [0, cycle) (SA-TEAM-SY-06).
    pub cycle: Duration,
    /// A share 120 s after the last change; each change restarts the wait.
    pub share_after: Duration,
}

impl Default for SyncTiming {
    fn default() -> Self {
        SyncTiming {
            cycle: Duration::from_secs(300),
            share_after: Duration::from_secs(120),
        }
    }
}

/// What the service's event sink forwards for SA-TEAM-SY-04.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyncEvent {
    Place(PlaceId),
    Pages(WorkspaceId),
    /// `dashboard_changed` (JA-TD-1; TW-SY-16's SA-TEAM-SY-04 addition).
    Dashboard(WorkspaceId),
}

/// The in-memory state of one team workspace's schedule (TW-SY-3).
#[derive(Default)]
pub(crate) struct SyncSlot {
    pub dirty: bool,
    pub last_change_at: Option<Instant>,
    pub timer: Option<tokio::task::JoinHandle<()>>,
    /// The code of the latest attempt that could not reach the host or sign in (TW-SY-11).
    pub attempt: Option<&'static str>,
    /// The state last logged as `team.sync_waiting`, so it is logged once per change.
    pub logged: Option<TeamSyncState>,
}

/// One row of `team_sync_files`.
#[derive(Debug, Clone)]
pub(crate) struct SyncRecord {
    pub kind: String,
    pub blob: String,
    pub local_sha256: Option<String>,
}

/// The codes TW-SY-12 says are not drawn as an error line.
fn quiet(code: &str) -> bool {
    unreachable(code) || code == "TEAM_SIGN_IN_NEEDED"
}

/// Either carrier's own code for a place that does not answer.
fn unreachable(code: &str) -> bool {
    code == "TEAM_REMOTE_UNREACHABLE" || code == "TCAR_UNREACHABLE"
}

fn uuid7() -> String {
    uuid::Uuid::now_v7().hyphenated().to_string()
}

/// A uniform offset in [0, `max`) from the operating system's random source (SA-TEAM-SY-06).
pub(crate) fn first_offset(max: Duration) -> Duration {
    let millis = max.as_millis() as u64;
    if millis == 0 {
        return Duration::ZERO;
    }
    let random = uuid::Uuid::new_v4().as_u128() as u64;
    Duration::from_millis(random % millis)
}

fn oid_hash(bytes: &[u8]) -> Option<Oid> {
    Oid::hash_object(git2::ObjectType::Blob, bytes).ok()
}

fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// §E step 5's rule for a whole file: written when absent from the tip, or when it differs from a
/// tip blob that this computer last synced (a colleague's newer file is taken by the get first).
pub(crate) fn should_write(
    path: &str,
    bytes: &[u8],
    tip: &Tip,
    records: &HashMap<String, SyncRecord>,
) -> bool {
    match tip.files.get(path) {
        None => true,
        Some(oid) => {
            oid_hash(bytes) != Some(*oid)
                && records.get(path).is_some_and(|r| r.blob == oid.to_string())
        }
    }
}

/// The offer of one local folder (TW-SY-9).
fn offer_of(link: &SourceLink, s: &LocalFolderSurvey) -> TeamFolderOffer {
    TeamFolderOffer {
        source_link_id: link.id,
        display_name: link.display_name.clone(),
        files: s.files,
        total_bytes: s.total_bytes,
        too_large_files: s
            .too_large
            .iter()
            .take(OFFER_NAMES)
            .map(|(p, _)| file_name(p))
            .collect(),
        too_large_count: s.too_large.len() as u32,
        folder_too_large: s.folder_too_large,
    }
}

fn local_folder(l: &SourceLink) -> bool {
    l.kind == SourceLinkKind::LocalFolder && l.state == SourceLinkState::Active
}

impl TeamKnowledgeService {
    // ---- timing and slots ----

    /// Shortens the schedule's intervals. For a test build only (plan 42 RISK-001); a program build
    /// keeps the specification's 300 s and 120 s.
    pub fn set_sync_timing(&self, timing: SyncTiming) {
        *lock(&self.timing) = timing;
    }

    pub(crate) fn timing(&self) -> SyncTiming {
        *lock(&self.timing)
    }

    pub(crate) fn is_dirty(&self, ws: WorkspaceId) -> bool {
        lock(&self.slots).get(&ws).is_some_and(|s| s.dirty)
    }

    pub(crate) fn set_dirty(&self, ws: WorkspaceId, dirty: bool) {
        lock(&self.slots).entry(ws).or_default().dirty = dirty;
    }

    fn attempt(&self, ws: WorkspaceId) -> Option<&'static str> {
        lock(&self.slots).get(&ws).and_then(|s| s.attempt)
    }

    pub(crate) fn note_attempt(&self, ws: WorkspaceId, code: Option<&'static str>) {
        lock(&self.slots).entry(ws).or_default().attempt = code;
    }

    /// Drops the workspace's schedule (TW-SY-14, a deleted workspace).
    pub(crate) fn forget_slot(&self, ws: WorkspaceId) {
        if let Some(slot) = lock(&self.slots).remove(&ws) {
            if let Some(t) = slot.timer {
                t.abort();
            }
        }
    }

    // ---- rows ----

    /// SA-TEAM-SY-01: a workspace in state `team`.
    pub(crate) async fn synced_team(
        &self,
        ws: WorkspaceId,
    ) -> Result<Option<TeamRowSync>, TeamError> {
        let row = sqlx::query(
            "SELECT sync_approval_id, sync_paused, last_synced_at FROM team_workspaces WHERE workspace_id = ?1 AND state = 'team'",
        )
        .bind(ws.to_string())
        .fetch_optional(self.pool()?)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let approval: Option<String> = row.try_get("sync_approval_id")?;
        Ok(Some(TeamRowSync {
            approval: approval.and_then(|a| ApprovalId::parse(&a).ok()),
            paused: row.try_get::<i64, _>("sync_paused")? == 1,
            last_synced_at: store::ts(row.try_get("last_synced_at")?),
        }))
    }

    async fn team_workspace_ids(&self) -> Vec<WorkspaceId> {
        let Ok(pool) = self.pool() else {
            return Vec::new();
        };
        sqlx::query_scalar::<_, String>(
            "SELECT workspace_id FROM team_workspaces WHERE state = 'team' ORDER BY workspace_id",
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|w| WorkspaceId::parse(&w).ok())
        .collect()
    }

    pub(crate) async fn set_sync_approval(
        &self,
        ws: WorkspaceId,
        approval: Option<ApprovalId>,
    ) -> Result<(), TeamError> {
        sqlx::query(
            "UPDATE team_workspaces SET sync_approval_id = ?2, sync_approved_at = CASE WHEN ?2 IS NULL THEN NULL ELSE ?3 END WHERE workspace_id = ?1",
        )
        .bind(ws.to_string())
        .bind(approval.map(|a| a.to_string()))
        .bind(store::now())
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    pub(crate) async fn set_last_synced(&self, ws: WorkspaceId) -> Result<(), TeamError> {
        sqlx::query("UPDATE team_workspaces SET last_synced_at = ?2 WHERE workspace_id = ?1")
            .bind(ws.to_string())
            .bind(store::now())
            .execute(self.pool()?)
            .await?;
        Ok(())
    }

    async fn sync_records(
        &self,
        ws: WorkspaceId,
    ) -> Result<HashMap<String, SyncRecord>, TeamError> {
        let rows = sqlx::query(
            "SELECT path, kind, blob, local_sha256 FROM team_sync_files WHERE workspace_id = ?1",
        )
        .bind(ws.to_string())
        .fetch_all(self.pool()?)
        .await?;
        let mut out = HashMap::new();
        for r in rows {
            out.insert(
                r.try_get("path")?,
                SyncRecord {
                    kind: r.try_get("kind")?,
                    blob: r.try_get("blob")?,
                    local_sha256: r.try_get("local_sha256")?,
                },
            );
        }
        Ok(out)
    }

    async fn put_sync_record(
        &self,
        ws: WorkspaceId,
        path: &str,
        kind: &str,
        blob: &str,
        sha: Option<&str>,
    ) -> Result<(), TeamError> {
        sqlx::query(
            "INSERT INTO team_sync_files (workspace_id, path, kind, blob, local_sha256, synced_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT (workspace_id, path) DO UPDATE SET kind = excluded.kind, blob = excluded.blob, \
             local_sha256 = excluded.local_sha256, synced_at = excluded.synced_at",
        )
        .bind(ws.to_string())
        .bind(path)
        .bind(kind)
        .bind(blob)
        .bind(sha)
        .bind(store::now())
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    async fn drop_sync_record(&self, ws: WorkspaceId, path: &str) -> Result<(), TeamError> {
        sqlx::query("DELETE FROM team_sync_files WHERE workspace_id = ?1 AND path = ?2")
            .bind(ws.to_string())
            .bind(path)
            .execute(self.pool()?)
            .await?;
        Ok(())
    }

    /// key → workflow of `team_workspace_workflows`.
    async fn workflow_rows(
        &self,
        ws: WorkspaceId,
    ) -> Result<BTreeMap<String, WorkflowId>, TeamError> {
        let rows = sqlx::query(
            "SELECT key, workflow_id FROM team_workspace_workflows WHERE workspace_id = ?1",
        )
        .bind(ws.to_string())
        .fetch_all(self.pool()?)
        .await?;
        let mut out = BTreeMap::new();
        for r in rows {
            let id: String = r.try_get("workflow_id")?;
            if let Ok(id) = WorkflowId::parse(&id) {
                out.insert(r.try_get("key")?, id);
            }
        }
        Ok(out)
    }

    async fn put_workflow_row(
        &self,
        ws: WorkspaceId,
        key: &str,
        workflow: WorkflowId,
    ) -> Result<(), TeamError> {
        sqlx::query(
            "INSERT INTO team_workspace_workflows (workspace_id, key, workflow_id) VALUES (?1, ?2, ?3) \
             ON CONFLICT (workspace_id, key) DO UPDATE SET workflow_id = excluded.workflow_id",
        )
        .bind(ws.to_string())
        .bind(key)
        .bind(workflow.to_string())
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    async fn drop_workflow_row(&self, ws: WorkspaceId, key: &str) -> Result<(), TeamError> {
        sqlx::query("DELETE FROM team_workspace_workflows WHERE workspace_id = ?1 AND key = ?2")
            .bind(ws.to_string())
            .bind(key)
            .execute(self.pool()?)
            .await?;
        Ok(())
    }

    /// The `team_workspace_documents` rows: the links answered, and the keys copied.
    async fn document_rows(
        &self,
        ws: WorkspaceId,
    ) -> Result<(HashSet<String>, HashSet<String>), TeamError> {
        let rows = sqlx::query(
            "SELECT key, source_link_id FROM team_workspace_documents WHERE workspace_id = ?1",
        )
        .bind(ws.to_string())
        .fetch_all(self.pool()?)
        .await?;
        let mut links = HashSet::new();
        let mut keys = HashSet::new();
        for r in rows {
            if let Some(l) = r.try_get::<Option<String>, _>("source_link_id")? {
                links.insert(l);
            }
            if let Some(k) = r.try_get::<Option<String>, _>("key")? {
                keys.insert(k);
            }
        }
        Ok((links, keys))
    }

    async fn put_document_row(
        &self,
        ws: WorkspaceId,
        key: Option<&str>,
        link: Option<SourceLinkId>,
        reason: Option<&str>,
        name: &str,
    ) -> Result<(), TeamError> {
        sqlx::query(
            "INSERT OR IGNORE INTO team_workspace_documents (workspace_id, key, source_link_id, state, reason, name, decided_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .bind(ws.to_string())
        .bind(key)
        .bind(link.map(|l| l.to_string()))
        .bind(if key.is_some() { "copied" } else { "declined" })
        .bind(reason)
        .bind(cut(name, 120))
        .bind(store::now())
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    /// TW-SY-7 step 2: one `replaced` entry; none, logged, when the earlier author is not found.
    pub(crate) async fn record_replaced(
        &self,
        ws: WorkspaceId,
        b: &Binding,
        tip: &Tip,
        path: &str,
        change: &str,
        subject: &str,
    ) -> Result<(), TeamError> {
        let by = match tip.commit {
            Some(t) => {
                let clone = self.clone_path(ws);
                let (folder, p) = (b.folder.clone(), path.to_owned());
                tokio::task::spawn_blocking(move || {
                    let repo = git2::Repository::open_bare(&clone).ok()?;
                    git::author_login_of(&repo, t, &folder, &p, HISTORY_LIMIT)
                })
                .await
                .ok()
                .flatten()
                .filter(|l| files::login_ok(l))
            }
            None => None,
        };
        let me = self.login(&b.host).await.ok();
        let (Some(by), Some(me)) = (by, me) else {
            tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), "team.replaced_unattributed");
            return Ok(());
        };
        let subject = cut(subject, 120);
        if subject.is_empty() {
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO team_activity (id, workspace_id, mine, kind, by_login, by_confirmed, at, task, agent, outcome, results, change, subject, replaced_by, replaced_by_confirmed, run_id, blob, shared_at) \
             VALUES (?1, ?2, 1, 'replaced', ?3, 1, ?4, NULL, NULL, NULL, '[]', ?5, ?6, ?7, 1, NULL, NULL, NULL)",
        )
        .bind(TeamActivityId::new().to_string())
        .bind(ws.to_string())
        .bind(&by)
        .bind(store::now())
        .bind(change)
        .bind(&subject)
        .bind(&me)
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    // ---- TW-SY-3 the schedule ----

    /// TW-SY-3 step 1 at `run` and on open: a get of each team workspace.
    pub(crate) async fn sync_start(&self) {
        for ws in self.team_workspace_ids().await {
            self.adopt_earlier_consent(ws).await;
            self.background_get(ws, false).await;
        }
    }

    /// TW-SY-24: a team workspace started, shared or opened before syncing existed has no standing
    /// approval; joining it was the consent, so with read-write access one is recorded at `run`.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-24
    async fn adopt_earlier_consent(&self, ws: WorkspaceId) {
        if !matches!(self.synced_team(ws).await, Ok(Some(r)) if r.approval.is_none()) {
            return;
        }
        let Ok(b) = self.bound(ws).await else {
            return;
        };
        if b.access != TeamAccess::ReadWrite {
            return;
        }
        match self.record_consent(ws, &b).await {
            Ok(_) => {
                tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), "team.sync_consent_adopted")
            }
            Err(e) => {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.sync_consent_failed")
            }
        }
    }

    /// TW-SY-3 step 1, every cycle: each team workspace not paused gets, then marks what it has to share.
    pub(crate) async fn sync_cycle(&self) {
        for ws in self.team_workspace_ids().await {
            if matches!(self.synced_team(ws).await, Ok(Some(r)) if !r.paused)
                && !self.feed_is_enough(ws).await
            {
                self.background_get(ws, true).await;
            }
        }
    }

    /// A server-carried workspace is woken by its feed; the timer receives only when the last
    /// receive is 15 minutes old, failed, or left something to share (TeamCarrier.md, Internal
    /// Logic 6).
    async fn feed_is_enough(&self, ws: WorkspaceId) -> bool {
        if self.is_dirty(ws) || self.attempt(ws).is_some() {
            return false;
        }
        match self.bound(ws).await {
            Ok(b) if b.server().is_some() => self
                .carriers
                .received_within(ws, crate::server_carrier::SAFETY_TIMER),
            _ => false,
        }
    }

    /// A get as a long command with `busy: getting`; skipped while another runs (§H).
    pub(crate) async fn background_get(&self, ws: WorkspaceId, cycle: bool) {
        if self.bound(ws).await.is_err() {
            return;
        }
        let _ = self
            .start_long(ws, TeamBusy::Getting, move |me| async move {
                me.sync_get(ws, cycle).await
            })
            .await;
    }

    /// The get of TW-SY-3 step 1; the caller holds the workspace's lock. A network or sign-in failure is
    /// noted, not returned (TW-SY-12).
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-3
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-TC-1
    pub(crate) async fn sync_get(&self, ws: WorkspaceId, cycle: bool) -> Result<(), TeamError> {
        let carrier = self.carriers.for_workspace(ws)?;
        match carrier.receive(ws, None).await {
            Ok(_) => {
                self.note_attempt(ws, None);
                let mut to_share = false;
                if let (true, Some(tip)) = (cycle, self.take_tip(ws)) {
                    match self.has_to_share(ws, &tip).await {
                        Ok(true) => to_share = true,
                        Ok(false) => {}
                        Err(e) if quiet(e.code) => self.note_attempt(ws, Some(e.code)),
                        Err(_) => {}
                    }
                }
                if to_share {
                    self.mark_change(ws).await;
                } else if !self.is_dirty(ws) {
                    self.set_last_synced(ws).await?;
                }
                tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), got = true, to_share, "team.sync_cycle");
                Ok(())
            }
            Err(e) if quiet(e.code) => {
                self.note_attempt(ws, Some(e.code));
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    /// §D step 5's `to_share` with the team workspace's files: is there anything a share would send?
    async fn has_to_share(&self, ws: WorkspaceId, tip: &Tip) -> Result<bool, TeamError> {
        let b = self.bound(ws).await?;
        if b.access != TeamAccess::ReadWrite {
            return Ok(false);
        }
        let name = self.person_name().await;
        let (plan, _) = self
            .plan_share(ws, &b, tip, ShareScope::All, &name, None)
            .await?;
        Ok(!plan.nothing_to_share())
    }

    /// SA-TEAM-SY-04: what an event names becomes a change of its team workspace.
    pub(crate) async fn on_sync_event(&self, event: SyncEvent) {
        match event {
            SyncEvent::Pages(ws) | SyncEvent::Dashboard(ws) => self.mark_change(ws).await,
            SyncEvent::Place(place) => {
                for ws in self.team_workspace_ids().await {
                    let results = self.deps.workspaces.results_folder(ws).await.ok().flatten();
                    let documents = self
                        .deps
                        .workspaces
                        .team_documents_folders(ws)
                        .await
                        .unwrap_or_default();
                    if results == Some(place) || documents.iter().any(|d| d.place_id == place) {
                        self.mark_change(ws).await;
                    }
                }
            }
        }
    }

    /// TW-SY-3 step 2: `dirty`, `last_change_at`, and the share timer (re)started.
    pub(crate) async fn mark_change(&self, ws: WorkspaceId) {
        if !matches!(self.synced_team(ws).await, Ok(Some(_))) {
            return;
        }
        self.arm_share_timer(ws);
    }

    /// The share timer of TW-SY-3 step 2, (re)started at `share_after`; `dirty` is set.
    pub(crate) fn arm_share_timer(&self, ws: WorkspaceId) {
        let Some(me) = self.me.upgrade() else {
            return;
        };
        let after = self.timing().share_after;
        let mut slots = lock(&self.slots);
        let slot = slots.entry(ws).or_default();
        slot.dirty = true;
        slot.last_change_at = Some(Instant::now());
        if let Some(t) = slot.timer.take() {
            t.abort();
        }
        let at = tokio::time::Instant::now() + after;
        slot.timer = Some(tokio::spawn(async move {
            tokio::time::sleep_until(at).await;
            // Detached, so a later change that aborts this timer never cuts a share in half.
            tokio::spawn(async move { me.share_due(ws).await });
        }));
    }

    /// TW-SY-3 step 3: the timer fired.
    async fn share_due(self: std::sync::Arc<Self>, ws: WorkspaceId) {
        #[cfg(test)]
        {
            let record = lock(&self.seams).record_due.clone();
            if let Some(record) = record {
                lock(&record).push((ws, tokio::time::Instant::now()));
                return;
            }
        }
        if !self.is_dirty(ws) || !self.share_allowed(ws).await {
            return;
        }
        let _ = self
            .start_long(ws, TeamBusy::Sharing, move |me| async move {
                me.sync_share(ws).await
            })
            .await;
    }

    /// The share of TW-SY-3 step 3; the caller holds the workspace's lock.
    pub(crate) async fn sync_share(&self, ws: WorkspaceId) -> Result<(), TeamError> {
        // What changes while this share is built is marked again and goes in the next share.
        self.set_dirty(ws, false);
        let carrier = self.carriers.for_workspace(ws)?;
        let batch = crate::carrier::ShareBatch {
            workspace_id: ws,
            items: Vec::new(),
            author: self.person_name().await,
            agent: None,
        };
        match carrier.share(batch).await {
            Ok(_) => {
                self.note_attempt(ws, None);
                Ok(())
            }
            Err(e) if e.code == "TEAM_NOTHING_TO_SHARE" => {
                self.note_attempt(ws, None);
                self.set_last_synced(ws).await
            }
            Err(e) if quiet(e.code) => {
                self.set_dirty(ws, true);
                self.note_attempt(ws, Some(e.code));
                Ok(())
            }
            Err(e) if e.code == "PUSH_APPROVAL_MISSING" => {
                self.set_dirty(ws, true);
                Ok(())
            }
            Err(e) => {
                self.set_dirty(ws, true);
                Err(e)
            }
        }
    }

    /// TW-SY-4.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-4
    pub(crate) async fn share_allowed(&self, ws: WorkspaceId) -> bool {
        let Ok(Some(row)) = self.synced_team(ws).await else {
            return false;
        };
        let Ok(b) = self.bound(ws).await else {
            return false;
        };
        let Ok(pool) = self.pool() else {
            return false;
        };
        b.access == TeamAccess::ReadWrite
            && !row.paused
            && row.approval.is_some()
            && matches!(store::open_share(pool, ws).await, Ok(None))
            && self.attempt(ws) != Some("TEAM_SIGN_IN_NEEDED")
    }

    // ---- TW-SY-11 status ----

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-11
    pub(crate) async fn sync_status(
        &self,
        ws: WorkspaceId,
        b: Option<&Binding>,
    ) -> Result<TeamSyncStatus, TeamError> {
        let row = self.synced_team(ws).await?;
        let paused = row.as_ref().is_some_and(|r| r.paused);
        let approval = row.as_ref().and_then(|r| r.approval);
        let attempt = self.attempt(ws);
        // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-25
        let push_refused = store::latest_share_result(self.pool()?, ws)
            .await?
            .as_deref()
            == Some("PUSH_REVIEW_REQUIRED");
        let state = if self.busy(ws).is_some() {
            TeamSyncState::Syncing
        } else if paused {
            TeamSyncState::Paused
        } else if attempt == Some("TEAM_SIGN_IN_NEEDED") {
            TeamSyncState::SignInNeeded
        } else if b.is_some_and(|b| b.access == TeamAccess::ReadOnly) {
            TeamSyncState::ReadOnly
        } else if approval.is_none() {
            // TW-SY-21: nothing is shared until the person approves, so the approval comes first.
            TeamSyncState::NeedsApproval
        } else if push_refused {
            TeamSyncState::PushRefused
        } else if attempt.is_some_and(unreachable) {
            TeamSyncState::WaitingForNetwork
        } else {
            TeamSyncState::InStep
        };
        let changed = {
            let mut slots = lock(&self.slots);
            let slot = slots.entry(ws).or_default();
            let changed = slot.logged != Some(state);
            slot.logged = Some(state);
            changed
        };
        if changed && state != TeamSyncState::InStep && state != TeamSyncState::Syncing {
            tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), state = state.wire_name(), "team.sync_waiting");
        }
        Ok(TeamSyncStatus {
            state,
            last_synced_at: row.and_then(|r| r.last_synced_at),
        })
    }

    /// TW-SY-9 step 2: the local folders linked to a team workspace that the person has not answered.
    pub(crate) async fn folders_offered(
        &self,
        ws: WorkspaceId,
    ) -> Result<Vec<TeamFolderOffer>, TeamError> {
        if self.synced_team(ws).await?.is_none() {
            return Ok(Vec::new());
        }
        let (answered, _) = self.document_rows(ws).await?;
        let links = self
            .deps
            .workspaces
            .source_links(ws)
            .await
            .unwrap_or_default();
        let mut out = Vec::new();
        for link in links.iter().filter(|l| local_folder(l)) {
            if answered.contains(&link.id.to_string()) {
                continue;
            }
            if let Some(survey) = self.survey(ws, link.id).await {
                out.push(offer_of(link, &survey));
            }
        }
        Ok(out)
    }

    /// TW-SY-28: the live team documents folders, and the local folders copied here in the last
    /// 14 days with the files they left on this computer (system files not counted).
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-28
    pub(crate) async fn documents_in_sight(
        &self,
        ws: WorkspaceId,
    ) -> Result<(Vec<TeamDocumentsFolderView>, Vec<TeamFolderCopied>), TeamError> {
        let folders = match self.deps.workspaces.team_documents_folders(ws).await {
            Ok(f) => f,
            Err(e) => {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code(), "team.documents_folders_unread");
                return Ok((Vec::new(), Vec::new()));
            }
        };
        let views: Vec<TeamDocumentsFolderView> = folders
            .iter()
            .take(FOLDERS_IN_SIGHT_MAX)
            .map(|f| TeamDocumentsFolderView {
                key: f.key.clone(),
                place_id: f.place_id,
                name: f.name.clone(),
            })
            .collect();
        let since =
            Timestamp::from_unix_millis(Timestamp::now().unix_millis() - COPIED_IN_SIGHT_MS)
                .map(|t| t.to_wire())
                .unwrap_or_default();
        let rows = sqlx::query(
            "SELECT key, name, decided_at FROM team_workspace_documents \
             WHERE workspace_id = ?1 AND state = 'copied' AND decided_at >= ?2 \
             ORDER BY decided_at DESC, key",
        )
        .bind(ws.to_string())
        .bind(&since)
        .fetch_all(self.pool()?)
        .await?;
        let mut copied = Vec::new();
        for r in rows {
            let Some(key) = r.try_get::<Option<String>, _>("key")? else {
                continue;
            };
            if !folders.iter().any(|f| f.key == key) {
                continue;
            }
            let Some(copied_at) = store::ts(Some(r.try_get("decided_at")?)) else {
                continue;
            };
            let paths: Vec<String> = sqlx::query_scalar(
                "SELECT path FROM team_knowledge_problems WHERE workspace_id = ?1 AND substr(path, 1, ?3) = ?2",
            )
            .bind(ws.to_string())
            .bind(files::document_path(&key, ""))
            .bind(files::document_path(&key, "").len() as i64)
            .fetch_all(self.pool()?)
            .await?;
            let left_here = paths.iter().filter(|p| !system_file(p)).count() as u32;
            copied.push(TeamFolderCopied {
                key,
                name: r.try_get("name")?,
                copied_at,
                left_here,
            });
            if copied.len() == FOLDERS_IN_SIGHT_MAX {
                break;
            }
        }
        Ok((views, copied))
    }

    /// A link's survey, read at most once a minute (TW-SY-9 step 2).
    async fn survey(&self, ws: WorkspaceId, link: SourceLinkId) -> Option<LocalFolderSurvey> {
        if let Some((at, s)) = lock(&self.surveys).get(&link) {
            if at.elapsed() < SURVEY_TTL {
                return Some(s.clone());
            }
        }
        let s = self
            .deps
            .workspaces
            .survey_local_folder(ws, link)
            .await
            .ok()?;
        lock(&self.surveys).insert(link, (Instant::now(), s.clone()));
        Some(s)
    }

    /// TW-SY-9 step 1: an offer per `LocalFolder` link, for the share preview.
    pub(crate) async fn local_folder_offers(&self, ws: WorkspaceId) -> Vec<TeamFolderOffer> {
        let links = self
            .deps
            .workspaces
            .source_links(ws)
            .await
            .unwrap_or_default();
        let mut out = Vec::new();
        for link in links.iter().filter(|l| local_folder(l)) {
            if let Ok(s) = self.deps.workspaces.survey_local_folder(ws, link.id).await {
                out.push(offer_of(link, &s));
            }
        }
        out
    }

    // ---- TW-SY-8 to TW-SY-10, TW-SY-5 step 4: the person's commands ----

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-8
    pub async fn sync_now(&self, ws: WorkspaceId) -> Result<TeamKnowledgeStatus, TeamError> {
        let Some(row) = self.synced_team(ws).await? else {
            return Err(TeamError::permanent("TEAM_WS_NOT_TEAM"));
        };
        if row.paused {
            return Err(TeamError::permanent("TEAM_WS_SYNC_PAUSED"));
        }
        self.bound(ws).await?;
        if self.busy(ws).is_some() {
            return self.status(ws).await;
        }
        self.journal(
            "synced_now",
            ws,
            "The workspace was brought in step with the team.",
            serde_json::json!({ "workspace_id": ws }),
        )
        .await;
        self.start_long(ws, TeamBusy::Syncing, move |me| async move {
            if me.share_allowed(ws).await {
                me.sync_share(ws).await
            } else {
                me.sync_get(ws, false).await
            }
        })
        .await
    }

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-10
    pub async fn pause_sync(&self, ws: WorkspaceId) -> Result<TeamKnowledgeStatus, TeamError> {
        if self.synced_team(ws).await?.is_none() {
            return Err(TeamError::permanent("TEAM_WS_NOT_TEAM"));
        }
        {
            let guard = self.workspace_lock(ws);
            let _held = guard.lock().await;
            let pool = self.pool()?.clone();
            sqlx::query("UPDATE team_workspaces SET sync_paused = 1, sync_paused_at = ?2 WHERE workspace_id = ?1")
                .bind(ws.to_string())
                .bind(store::now())
                .execute(&pool)
                .await?;
            // §C step 1's rule: a share waiting for its card is withdrawn; one being sent finishes.
            if let Some(open) = store::open_share(&pool, ws).await? {
                if open.state == "proposed" {
                    let _ = self.deps.push.withdraw_team_share(open.id).await;
                    store::set_share_state(&pool, open.id, "abandoned", None).await?;
                }
            }
        }
        self.journal(
            "sync_paused",
            ws,
            "Syncing with the team was paused.",
            serde_json::json!({ "workspace_id": ws }),
        )
        .await;
        self.changed(ws).await;
        self.status(ws).await
    }

    pub async fn resume_sync(&self, ws: WorkspaceId) -> Result<TeamKnowledgeStatus, TeamError> {
        if self.synced_team(ws).await?.is_none() {
            return Err(TeamError::permanent("TEAM_WS_NOT_TEAM"));
        }
        sqlx::query("UPDATE team_workspaces SET sync_paused = 0, sync_paused_at = NULL WHERE workspace_id = ?1")
            .bind(ws.to_string())
            .execute(self.pool()?)
            .await?;
        self.journal(
            "sync_resumed",
            ws,
            "Syncing with the team was resumed.",
            serde_json::json!({ "workspace_id": ws }),
        )
        .await;
        self.changed(ws).await;
        self.sync_now(ws).await
    }

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-5
    pub async fn keep_in_step(&self, ws: WorkspaceId) -> Result<TeamKnowledgeStatus, TeamError> {
        let Some(row) = self.synced_team(ws).await? else {
            return Err(TeamError::permanent("TEAM_WS_NOT_TEAM"));
        };
        if row.approval.is_some() {
            return self.status(ws).await;
        }
        let b = self.bound(ws).await?;
        if b.access == TeamAccess::ReadOnly {
            return Err(TeamError::permanent("TEAM_READ_ONLY"));
        }
        // TW-SY-5 step 4: pressing the button is the consent; no card follows.
        self.record_consent(ws, &b).await?;
        self.status(ws).await
    }

    /// TW-SY-5 step 3 (amended 2026-12-14, decision 113): the consent given where the workspace was
    /// opened, or on the sync button, becomes the standing approval at once; no card is shown.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-23
    pub(crate) async fn record_consent(
        &self,
        ws: WorkspaceId,
        b: &Binding,
    ) -> Result<ApprovalId, TeamError> {
        let name = self
            .active_workspace(ws)
            .await
            .map(|w| w.name)
            .unwrap_or_default();
        let card = text::sync_card(&name, b, None);
        let approval = self
            .deps
            .push
            .record_team_sync_consent(ordin_push::TeamSyncProposal {
                workspace_id: ws,
                host: match &b.shown {
                    Some(name) => name.clone(),
                    None => b.host.clone(),
                },
                repository: b.shown_name().to_owned(),
                card,
            })
            .await
            .map_err(|e| TeamError::per_cause("TEAM_PUSH_FAILED", e.retryable))?;
        self.set_sync_approval(ws, Some(approval)).await?;
        self.changed(ws).await;
        if self.is_dirty(ws) {
            self.mark_change(ws).await;
        }
        Ok(approval)
    }

    /// `TeamSyncDecided` (PSH-SY-2): approved → the standing approval; rejected → gets continue.
    pub(crate) async fn sync_decided(&self, ws: WorkspaceId, approval: ApprovalId, approved: bool) {
        if !approved {
            self.server_share_decided(ws, approval, false).await;
            self.changed(ws).await;
            return;
        }
        if let Err(e) = self.set_sync_approval(ws, Some(approval)).await {
            tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.sync_approval_failed");
            return;
        }
        self.changed(ws).await;
        self.server_share_decided(ws, approval, true).await;
        if self.is_dirty(ws) {
            self.mark_change(ws).await;
        }
    }

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-9
    pub async fn copy_folder(
        &self,
        ws: WorkspaceId,
        link: SourceLinkId,
        copy: bool,
    ) -> Result<TeamKnowledgeStatus, TeamError> {
        if self.synced_team(ws).await?.is_none() {
            return Err(TeamError::permanent("TEAM_WS_NOT_TEAM"));
        }
        let links = self
            .deps
            .workspaces
            .source_links(ws)
            .await
            .map_err(|_| TeamError::permanent("TEAM_LINK_NOT_SUITABLE"))?;
        let Some(found) = links.into_iter().find(|l| l.id == link && local_folder(l)) else {
            return Err(TeamError::permanent("TEAM_LINK_NOT_SUITABLE"));
        };
        let b = self.bound(ws).await?;
        if b.access == TeamAccess::ReadOnly {
            return Err(TeamError::permanent("TEAM_READ_ONLY"));
        }
        {
            let guard = self.workspace_lock(ws);
            let _held = guard.lock().await;
            if !copy {
                self.put_document_row(ws, None, Some(link), Some("person"), &found.display_name)
                    .await?;
            } else {
                let survey = self
                    .deps
                    .workspaces
                    .survey_local_folder(ws, link)
                    .await
                    .map_err(|e| copy_error(&e))?;
                if survey.folder_too_large {
                    self.put_document_row(
                        ws,
                        None,
                        Some(link),
                        Some("too_large"),
                        &found.display_name,
                    )
                    .await?;
                    self.changed(ws).await;
                    return Err(TeamError::permanent("TEAM_WS_FOLDER_TOO_LARGE"));
                }
                self.copy_one(ws, link, &found.display_name).await?;
            }
            lock(&self.surveys).remove(&link);
        }
        if copy {
            self.mark_change(ws).await;
        }
        self.changed(ws).await;
        self.status(ws).await
    }

    /// TW-SY-9 step 3. The caller holds the workspace's lock.
    pub(crate) async fn copy_one(
        &self,
        ws: WorkspaceId,
        link: SourceLinkId,
        name: &str,
    ) -> Result<(), TeamError> {
        let key = uuid7();
        let copied = self
            .deps
            .workspaces
            .copy_local_folder(ws, link, &key)
            .await
            .map_err(|e| copy_error(&e))?;
        self.put_document_row(ws, Some(&key), Some(link), None, name)
            .await?;
        let pool = self.pool()?.clone();
        for p in &copied.left_here {
            store::put_problem(
                &pool,
                ws,
                &files::document_path(&key, p),
                "TEAM_WS_DOCUMENT_TOO_LARGE",
                "",
            )
            .await?;
        }
        self.journal(
            "folder_copied",
            ws,
            "A local folder was copied to the team folder.",
            serde_json::json!({ "workspace_id": ws, "files": copied.copied, "left_here": copied.left_here.len() }),
        )
        .await;
        tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), files = copied.copied, left_here = copied.left_here.len(), "team.folder_copied");
        Ok(())
    }

    /// TW-SY-9 step 1, before the first share is rendered: each named folder is copied, or answered
    /// `declined` with reason `too_large`. The caller holds the workspace's lock.
    pub(crate) async fn copy_named_folders(
        &self,
        ws: WorkspaceId,
        named: &[SourceLinkId],
    ) -> Result<(), TeamError> {
        if named.is_empty() {
            return Ok(());
        }
        let links = self
            .deps
            .workspaces
            .source_links(ws)
            .await
            .unwrap_or_default();
        for id in named {
            let Some(link) = links.iter().find(|l| l.id == *id && local_folder(l)) else {
                continue;
            };
            let survey = self
                .deps
                .workspaces
                .survey_local_folder(ws, *id)
                .await
                .map_err(|e| copy_error(&e))?;
            if survey.folder_too_large {
                self.put_document_row(ws, None, Some(*id), Some("too_large"), &link.display_name)
                    .await?;
                continue;
            }
            self.copy_one(ws, *id, &link.display_name).await?;
        }
        Ok(())
    }

    /// TW-SY-9 step 1's check of `copy_folders`.
    pub(crate) async fn check_copy_folders(
        &self,
        ws: WorkspaceId,
        named: &[SourceLinkId],
    ) -> Result<(), TeamError> {
        if named.is_empty() {
            return Ok(());
        }
        let links = self
            .deps
            .workspaces
            .source_links(ws)
            .await
            .unwrap_or_default();
        for id in named {
            if !links.iter().any(|l| l.id == *id && local_folder(l)) {
                return Err(TeamError::permanent("TEAM_LINK_NOT_SUITABLE"));
            }
        }
        Ok(())
    }

    // ---- TW-SY-13 quitting ----

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-13
    pub async fn share_before_quit(&self, deadline: Duration) {
        let dirty: Vec<WorkspaceId> = {
            let mut slots = lock(&self.slots);
            let mut out = Vec::new();
            for (ws, slot) in slots.iter_mut() {
                if slot.dirty {
                    if let Some(t) = slot.timer.take() {
                        t.abort();
                    }
                    out.push(*ws);
                }
            }
            out.sort();
            out
        };
        let finished = std::sync::atomic::AtomicU32::new(0);
        let work = async {
            for ws in &dirty {
                if !self.share_allowed(*ws).await {
                    continue;
                }
                let guard = self.workspace_lock(*ws);
                let _held = guard.lock().await;
                if self.sync_share(*ws).await.is_ok() {
                    finished.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            }
        };
        let _ = tokio::time::timeout(deadline, work).await;
        tracing::info!(target: "ordin::team_knowledge", workspaces = dirty.len(), finished = finished.load(std::sync::atomic::Ordering::Relaxed), "team.quit_share");
    }

    // ---- TW-SY-1 what a share carries ----

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-1
    /// Workflows and copied documents, added to `plan`. Called for a share of scope `all` of a
    /// workspace in state `team`.
    pub(crate) async fn plan_sync_parts(
        &self,
        ws: WorkspaceId,
        tip: &Tip,
        login: &str,
        plan: &mut Plan,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        let records = self.sync_records(ws).await?;

        // 1. Workflows.
        let rows = self.workflow_rows(ws).await?;
        let by_id: HashMap<WorkflowId, String> =
            rows.iter().map(|(k, w)| (*w, k.clone())).collect();
        match self.deps.workflows.list(ws).await {
            Ok(listed) => {
                let listed_ids: HashSet<WorkflowId> =
                    listed.iter().map(|w| w.workflow_id).collect();
                for w in &listed {
                    let key = match by_id.get(&w.workflow_id) {
                        Some(k) => k.clone(),
                        None => {
                            let k = uuid7();
                            self.put_workflow_row(ws, &k, w.workflow_id).await?;
                            k
                        }
                    };
                    let path = files::workflow_path(&key);
                    let bytes = match self
                        .deps
                        .workflows
                        .export(w.workflow_id, w.latest_version)
                        .await
                    {
                        Ok(yaml) if yaml.len() as u64 <= files::TEAM_WORKFLOW_FILE_MAX_BYTES => {
                            yaml.into_bytes()
                        }
                        _ => {
                            store::put_problem(&pool, ws, &path, "TEAM_WS_WORKFLOW_NOT_TAKEN", "")
                                .await?;
                            continue;
                        }
                    };
                    self.clear_own_problem(ws, &path, "TEAM_WS_WORKFLOW_NOT_TAKEN")
                        .await?;
                    if should_write(&path, &bytes, tip, &records) {
                        plan.changes.insert(path, Some(bytes));
                        plan.workflows += 1;
                    }
                }
                for (key, id) in &rows {
                    if listed_ids.contains(id) {
                        continue;
                    }
                    let path = files::workflow_path(key);
                    let ours = records.get(&path).is_some_and(|r| {
                        tip.files.get(&path).map(|o| o.to_string()).as_deref()
                            == Some(r.blob.as_str())
                    });
                    if ours {
                        plan.changes.insert(path, None);
                        plan.workflows += 1;
                    }
                }
            }
            Err(e) => {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.workflows_unread");
            }
        }

        // 3. Dashboards (TW-SY-16). They need only the workflows' keys, so they are planned here,
        // before the documents' early return.
        self.plan_dashboards(ws, tip, login, plan).await?;

        // 4. Agent definitions (TW-SY-15), also before the documents' early return.
        self.plan_agents(ws, tip, &records, plan).await?;

        // 5. Minutes the person chose to share (TW-SY-31), also before the documents' early return.
        self.plan_minutes(ws, tip, login, plan).await?;

        // 2. Copied documents.
        let Ok(folders) = self.deps.workspaces.team_documents_folders(ws).await else {
            return Ok(());
        };
        let keys: HashSet<String> = folders.iter().map(|f| f.key.clone()).collect();
        for f in &folders {
            let path = files::documents_folder_path(&f.key);
            let remote = tip.files.get(&path).copied();
            let remote_name = match remote {
                Some(oid) => self
                    .read_blobs(
                        self.clone_path(ws),
                        vec![(path.clone(), oid, files::DOCUMENTS_FOLDER_FILE_MAX_BYTES)],
                    )
                    .await?
                    .remove(&path)
                    .flatten()
                    .and_then(|b| files::parse_documents_folder(&b, &f.key).ok())
                    .map(|d| d.name),
                None => None,
            };
            let name = cut(&f.name, 120);
            let write = match remote {
                None => true,
                Some(oid) => {
                    remote_name.as_deref() != Some(name.as_str())
                        && records
                            .get(&path)
                            .is_some_and(|r| r.blob == oid.to_string())
                }
            };
            if write {
                let file = TeamDocumentsFolderFile {
                    format: 1,
                    key: f.key.clone(),
                    name,
                    changed_by: login.to_owned(),
                    changed_at: Timestamp::now(),
                };
                plan.changes.insert(path, Some(files::render(&file)));
                plan.document_folders += 1;
            }
        }
        let mut unsent = self
            .deps
            .workspaces
            .unsent_documents(ws)
            .await
            .unwrap_or_default();
        unsent.sort_by(|a, b| (&a.key, &a.path).cmp(&(&b.key, &b.path)));
        let unsent_paths: HashSet<String> = unsent
            .iter()
            .map(|d| files::document_path(&d.key, &d.path))
            .collect();
        // Each folder's total already in the team folder, less the files this share replaces.
        let mut kept: Vec<(String, Oid)> = Vec::new();
        for (p, oid) in &tip.files {
            if let Some(PathKind::Document { key, .. }) = files::classify(p) {
                if keys.contains(&key) && !unsent_paths.contains(p) {
                    kept.push((key, *oid));
                }
            }
        }
        let sizes = self
            .blob_sizes(ws, kept.iter().map(|(_, o)| *o).collect())
            .await;
        let mut totals: HashMap<String, u64> = HashMap::new();
        for ((key, _), size) in kept.iter().zip(sizes) {
            *totals.entry(key.clone()).or_default() += size;
        }
        for d in &unsent {
            if !keys.contains(&d.key) {
                continue;
            }
            let path = files::document_path(&d.key, &d.path);
            if d.removed {
                let ours = records.get(&path).is_some_and(|r| {
                    tip.files.get(&path).map(|o| o.to_string()).as_deref() == Some(r.blob.as_str())
                });
                if ours {
                    plan.changes.insert(path, None);
                    plan.documents += 1;
                }
                continue;
            }
            let total = totals.entry(d.key.clone()).or_default();
            if d.size_bytes > files::TEAM_DOCUMENT_MAX_BYTES
                || *total + d.size_bytes > files::TEAM_DOCUMENTS_FOLDER_MAX_BYTES
            {
                store::put_problem(&pool, ws, &path, "TEAM_WS_DOCUMENT_TOO_LARGE", "").await?;
                continue;
            }
            let Ok(bytes) = self
                .deps
                .workspaces
                .read_document(ws, &d.key, &d.path)
                .await
            else {
                continue;
            };
            if bytes.len() as u64 > files::TEAM_DOCUMENT_MAX_BYTES {
                store::put_problem(&pool, ws, &path, "TEAM_WS_DOCUMENT_TOO_LARGE", "").await?;
                continue;
            }
            self.clear_own_problem(ws, &path, "TEAM_WS_DOCUMENT_TOO_LARGE")
                .await?;
            if should_write(&path, &bytes, tip, &records) {
                *total += bytes.len() as u64;
                plan.changes.insert(path, Some(bytes));
                plan.documents += 1;
            }
        }
        Ok(())
    }

    /// Clears a problem this computer recorded (its blob is empty), leaving a colleague's file's.
    async fn clear_own_problem(
        &self,
        ws: WorkspaceId,
        path: &str,
        code: &str,
    ) -> Result<(), TeamError> {
        sqlx::query("DELETE FROM team_knowledge_problems WHERE workspace_id = ?1 AND path = ?2 AND code = ?3 AND blob = ''")
            .bind(ws.to_string())
            .bind(path)
            .bind(code)
            .execute(self.pool()?)
            .await?;
        Ok(())
    }

    async fn blob_sizes(&self, ws: WorkspaceId, oids: Vec<Oid>) -> Vec<u64> {
        let path = self.clone_path(ws);
        let n = oids.len();
        tokio::task::spawn_blocking(move || {
            let Ok(repo) = git2::Repository::open_bare(&path) else {
                return vec![0; n];
            };
            oids.iter()
                .map(|o| git::blob_size(&repo, *o).unwrap_or(0))
                .collect()
        })
        .await
        .unwrap_or_else(|_| vec![0; n])
    }

    /// §G step 1 for the TW-SY-1 files: their records, the documents marked sent, and the rows of
    /// removed workflows.
    pub(crate) async fn sync_share_sent(
        &self,
        share: &store::Share,
        blobs: &HashMap<String, Option<Vec<u8>>>,
    ) -> Result<(), TeamError> {
        let ws = share.workspace_id;
        let mut sent: Vec<(String, String, Sha256Hex)> = Vec::new();
        let mut removed_rows: Option<HashMap<(String, String), Sha256Hex>> = None;
        for p in &share.planned {
            let bytes = blobs.get(&p.path).cloned().flatten();
            match (files::classify(&p.path), &p.blob) {
                (Some(PathKind::Workflow { .. }), Some(blob)) => {
                    let sha = bytes.as_deref().map(sha256_hex);
                    self.put_sync_record(ws, &p.path, "workflow", blob, sha.as_deref())
                        .await?;
                }
                (Some(PathKind::Workflow { key }), None) => {
                    self.drop_sync_record(ws, &p.path).await?;
                    self.drop_workflow_row(ws, &key).await?;
                }
                (Some(PathKind::Dashboard { key }), Some(blob)) => {
                    // The record's digest is the dashboard as this computer renders it (TW-SY-17).
                    let sha = self.dashboard_sha_of(ws, &key).await;
                    self.put_sync_record(ws, &p.path, "dashboard", blob, sha.as_deref())
                        .await?;
                }
                (Some(PathKind::Dashboard { key }), None) => {
                    self.drop_sync_record(ws, &p.path).await?;
                    self.drop_dashboard_row(ws, &key).await?;
                }
                // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
                (Some(PathKind::Minutes { key }), Some(blob)) => {
                    let sha = self.minutes_sha_of(ws, &key).await;
                    self.put_sync_record(ws, &p.path, "minutes", blob, sha.as_deref())
                        .await?;
                }
                (Some(PathKind::Minutes { key }), None) => {
                    self.drop_sync_record(ws, &p.path).await?;
                    self.drop_minutes_row(ws, &key).await?;
                }
                (Some(PathKind::Register), _) => {
                    self.register_sent(ws, bytes.as_deref()).await?;
                }
                // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-15
                (Some(PathKind::Agent { .. }), Some(blob)) => {
                    self.put_sync_record(ws, &p.path, "agent", blob, None)
                        .await?;
                }
                (Some(PathKind::Agent { .. }), None) => {
                    self.drop_sync_record(ws, &p.path).await?;
                }
                (Some(PathKind::DocumentsFolder { .. }), Some(blob)) => {
                    self.put_sync_record(ws, &p.path, "documents_folder", blob, None)
                        .await?;
                }
                (Some(PathKind::DocumentsFolder { .. }), None) => {
                    self.drop_sync_record(ws, &p.path).await?;
                }
                (Some(PathKind::Document { key, path }), Some(blob)) => {
                    let sha = bytes
                        .as_deref()
                        .map(sha256_hex)
                        .unwrap_or_else(|| "0".repeat(64));
                    self.put_sync_record(ws, &p.path, "document", blob, Some(&sha))
                        .await?;
                    sent.push((key, path, Sha256Hex(sha)));
                }
                (Some(PathKind::Document { key, path }), None) => {
                    self.drop_sync_record(ws, &p.path).await?;
                    if removed_rows.is_none() {
                        let rows = self
                            .deps
                            .workspaces
                            .unsent_documents(ws)
                            .await
                            .unwrap_or_default();
                        removed_rows = Some(
                            rows.into_iter()
                                .filter(|d| d.removed)
                                .map(|d| ((d.key, d.path), d.sha256))
                                .collect(),
                        );
                    }
                    if let Some(sha) = removed_rows
                        .as_ref()
                        .and_then(|m| m.get(&(key.clone(), path.clone())))
                    {
                        sent.push((key, path, sha.clone()));
                    }
                }
                _ => {}
            }
        }
        if !sent.is_empty() {
            if let Err(e) = self.deps.workspaces.mark_documents_sent(ws, sent).await {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code(), "team.documents_mark_failed");
            }
        }
        if self.synced_team(ws).await?.is_some() {
            self.note_attempt(ws, None);
            self.set_last_synced(ws).await?;
        }
        Ok(())
    }

    // ---- TW-SY-2 what a get takes in ----

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-2
    /// Copied folders, copied documents and workflows, after TW-D, TW-F step 4 and TW-G step 5.
    pub(crate) async fn get_sync_parts(
        &self,
        ws: WorkspaceId,
        b: &Binding,
        tip: &Tip,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        let records = self.sync_records(ws).await?;
        let path = self.clone_path(ws);

        // 1. Copied folders.
        let mut folder_files = Vec::new();
        for (p, oid) in &tip.files {
            if let Some(PathKind::DocumentsFolder { key }) = files::classify(p) {
                if records.get(p).is_some_and(|r| r.blob == oid.to_string()) {
                    continue;
                }
                folder_files.push((p.clone(), key, *oid));
            }
        }
        let wanted = folder_files
            .iter()
            .map(|(p, _, o)| (p.clone(), *o, files::DOCUMENTS_FOLDER_FILE_MAX_BYTES))
            .collect();
        let blobs = self.read_blobs(path.clone(), wanted).await?;
        for (p, key, oid) in &folder_files {
            let parsed = blobs
                .get(p)
                .cloned()
                .flatten()
                .and_then(|b| files::parse_documents_folder(&b, key).ok());
            let Some(file) = parsed else {
                store::put_problem(&pool, ws, p, "TEAM_FILE_UNREADABLE", &oid.to_string()).await?;
                continue;
            };
            if let Err(e) = self
                .deps
                .workspaces
                .make_team_documents_folder(ws, key, &file.name)
                .await
            {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code(), "team.documents_folder_failed");
                continue;
            }
            self.put_document_row(ws, Some(key), None, None, &file.name)
                .await?;
            store::clear_problem(&pool, ws, p).await?;
            self.put_sync_record(ws, p, "documents_folder", &oid.to_string(), None)
                .await?;
        }
        let here: HashSet<String> = self
            .deps
            .workspaces
            .team_documents_folders(ws)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|f| f.key)
            .collect();

        // 2. Copied documents.
        let changed_here: HashMap<(String, String), bool> = self
            .deps
            .workspaces
            .unsent_documents(ws)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|d| ((d.key, d.path), d.removed))
            .collect();
        let mut taken = 0usize;
        for (p, oid) in &tip.files {
            let Some(PathKind::Document { key, path: inner }) = files::classify(p) else {
                continue;
            };
            if !here.contains(&key) || records.get(p).is_some_and(|r| r.blob == oid.to_string()) {
                continue;
            }
            taken += 1;
            if taken > MAX_DOCUMENTS_PER_GET {
                break;
            }
            if changed_here.contains_key(&(key.clone(), inner.clone())) {
                // TW-SY-7: this computer's version is kept and sent by the next share.
                let sha = records.get(p).and_then(|r| r.local_sha256.clone());
                self.put_sync_record(ws, p, "document", &oid.to_string(), sha.as_deref())
                    .await?;
                self.record_replaced(ws, b, tip, p, "document_changed", &file_name(&inner))
                    .await?;
                continue;
            }
            let bytes = self
                .read_blobs(
                    path.clone(),
                    vec![(p.clone(), *oid, files::TEAM_DOCUMENT_MAX_BYTES)],
                )
                .await?
                .remove(p)
                .flatten();
            let Some(bytes) = bytes else {
                store::put_problem(&pool, ws, p, "TEAM_WS_DOCUMENT_TOO_LARGE", &oid.to_string())
                    .await?;
                continue;
            };
            match self
                .deps
                .workspaces
                .store_team_document(ws, &key, &inner, bytes)
                .await
            {
                Ok(sha) => {
                    self.put_sync_record(ws, p, "document", &oid.to_string(), Some(&sha.0))
                        .await?;
                    store::clear_problem(&pool, ws, p).await?;
                }
                Err(e) => {
                    tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code(), "team.document_not_stored");
                }
            }
        }
        for (p, r) in &records {
            if tip.files.contains_key(p) {
                continue;
            }
            match (r.kind.as_str(), files::classify(p)) {
                ("document", Some(PathKind::Document { key, path: inner })) => {
                    match changed_here.get(&(key.clone(), inner.clone())) {
                        Some(false) => {
                            // Changed here: kept, sent again at the next share.
                            self.drop_sync_record(ws, p).await?;
                            self.record_replaced(
                                ws,
                                b,
                                tip,
                                p,
                                "document_removed",
                                &file_name(&inner),
                            )
                            .await?;
                        }
                        Some(true) => self.drop_sync_record(ws, p).await?,
                        None => {
                            if let Err(e) = self
                                .deps
                                .workspaces
                                .remove_team_document(ws, &key, &inner)
                                .await
                            {
                                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code(), "team.document_not_removed");
                                continue;
                            }
                            self.drop_sync_record(ws, p).await?;
                        }
                    }
                }
                ("documents_folder", _) => self.drop_sync_record(ws, p).await?,
                _ => {}
            }
        }

        // 3. Workflows.
        self.get_workflows(ws, b, tip, &records).await?;

        // 4. Dashboards (TW-SY-17), after the workflows.
        self.get_dashboards(ws, b, tip, &records).await?;

        // 5. Minutes (TW-SY-32).
        self.get_minutes(ws, b, tip, &records).await?;

        // 6. The register the workspace names (TW-RG-3).
        self.get_register(ws, b, tip).await
    }

    /// The digest of a workflow's latest version as this computer exports it now.
    async fn workflow_sha(&self, ws: WorkspaceId, id: WorkflowId) -> Option<(String, String)> {
        let listed = self.deps.workflows.list(ws).await.ok()?;
        let w = listed.into_iter().find(|w| w.workflow_id == id)?;
        let yaml = self
            .deps
            .workflows
            .export(id, w.latest_version)
            .await
            .ok()?;
        Some((sha256_hex(yaml.as_bytes()), w.name))
    }

    async fn get_workflows(
        &self,
        ws: WorkspaceId,
        b: &Binding,
        tip: &Tip,
        records: &HashMap<String, SyncRecord>,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        let rows = self.workflow_rows(ws).await?;
        let problems: HashMap<String, String> = store::problems(&pool, ws)
            .await?
            .into_iter()
            .filter(|(p, _)| p.code == "TEAM_WS_WORKFLOW_NOT_TAKEN")
            .map(|(p, blob)| (p.path, blob))
            .collect();
        for (p, oid) in &tip.files {
            let Some(PathKind::Workflow { key }) = files::classify(p) else {
                continue;
            };
            let record = records.get(p);
            if record.is_some_and(|r| r.blob == oid.to_string()) {
                continue;
            }
            // Tried again only when the file changes.
            if problems.get(p).is_some_and(|blob| *blob == oid.to_string()) {
                continue;
            }
            let existing = rows.get(&key).copied();
            if let Some(id) = existing {
                let now = self.workflow_sha(ws, id).await;
                let changed = match (&now, record) {
                    (Some((sha, _)), Some(r)) => r.local_sha256.as_deref() != Some(sha.as_str()),
                    (Some(_), None) => true,
                    (None, _) => false,
                };
                if changed {
                    // TW-SY-7: this computer's version is kept and sent by the next share.
                    let sha = record.and_then(|r| r.local_sha256.clone());
                    self.put_sync_record(ws, p, "workflow", &oid.to_string(), sha.as_deref())
                        .await?;
                    let name = now.map(|(_, n)| n).unwrap_or_default();
                    self.record_replaced(ws, b, tip, p, "workflow_changed", &name)
                        .await?;
                    continue;
                }
            }
            let yaml = self
                .read_blobs(
                    self.clone_path(ws),
                    vec![(p.clone(), *oid, files::TEAM_WORKFLOW_FILE_MAX_BYTES)],
                )
                .await?
                .remove(p)
                .flatten()
                .and_then(|b| String::from_utf8(b).ok());
            let Some(yaml) = yaml else {
                store::put_problem(&pool, ws, p, "TEAM_WS_WORKFLOW_NOT_TAKEN", &oid.to_string())
                    .await?;
                continue;
            };
            let by = match tip.commit {
                Some(t) => {
                    let clone = self.clone_path(ws);
                    let (folder, path) = (b.folder.clone(), p.clone());
                    tokio::task::spawn_blocking(move || {
                        let repo = git2::Repository::open_bare(&clone).ok()?;
                        git::author_login_of(&repo, t, &folder, &path, HISTORY_LIMIT)
                    })
                    .await
                    .ok()
                    .flatten()
                    .filter(|l| files::login_ok(l))
                }
                None => None,
            };
            let note = match by {
                Some(login) => format!("From your team: {login}"),
                None => "From your team".to_owned(),
            };
            match self
                .deps
                .workflows
                .take(ws, existing, yaml.clone(), note)
                .await
            {
                Ok((id, _version)) => {
                    self.put_workflow_row(ws, &key, id).await?;
                    let sha = self
                        .workflow_sha(ws, id)
                        .await
                        .map(|(s, _)| s)
                        .unwrap_or_else(|| sha256_hex(yaml.as_bytes()));
                    self.put_sync_record(ws, p, "workflow", &oid.to_string(), Some(&sha))
                        .await?;
                    store::clear_problem(&pool, ws, p).await?;
                }
                Err(e) => {
                    tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.workflow_not_taken");
                    store::put_problem(
                        &pool,
                        ws,
                        p,
                        "TEAM_WS_WORKFLOW_NOT_TAKEN",
                        &oid.to_string(),
                    )
                    .await?;
                }
            }
        }
        for (p, r) in records {
            if r.kind != "workflow" || tip.files.contains_key(p) {
                continue;
            }
            let Some(PathKind::Workflow { key }) = files::classify(p) else {
                continue;
            };
            let Some(id) = rows.get(&key).copied() else {
                self.drop_sync_record(ws, p).await?;
                continue;
            };
            match self.workflow_sha(ws, id).await {
                Some((sha, name)) if r.local_sha256.as_deref() != Some(sha.as_str()) => {
                    // Changed here: kept, sent again at the next share.
                    self.drop_sync_record(ws, p).await?;
                    self.record_replaced(ws, b, tip, p, "workflow_removed", &name)
                        .await?;
                }
                _ => {
                    if let Err(e) = self.deps.workflows.remove(id).await {
                        tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.workflow_not_removed");
                        continue;
                    }
                    self.drop_workflow_row(ws, &key).await?;
                    self.drop_sync_record(ws, p).await?;
                }
            }
        }
        Ok(())
    }

    // ---- TW-SY-16 to TW-SY-17 dashboards ----

    /// key → dashboard of `team_workspace_dashboards`.
    async fn dashboard_rows(
        &self,
        ws: WorkspaceId,
    ) -> Result<HashMap<String, DashboardId>, TeamError> {
        let rows = sqlx::query(
            "SELECT key, dashboard_id FROM team_workspace_dashboards WHERE workspace_id = ?1",
        )
        .bind(ws.to_string())
        .fetch_all(self.pool()?)
        .await?;
        let mut out = HashMap::new();
        for r in rows {
            let key: String = r.try_get("key")?;
            let id: String = r.try_get("dashboard_id")?;
            if let Ok(id) = uuid::Uuid::parse_str(&id) {
                out.insert(key, DashboardId(id));
            }
        }
        Ok(out)
    }

    async fn put_dashboard_row(
        &self,
        ws: WorkspaceId,
        key: &str,
        dashboard: DashboardId,
    ) -> Result<(), TeamError> {
        sqlx::query(
            "INSERT INTO team_workspace_dashboards (workspace_id, key, dashboard_id) VALUES (?1, ?2, ?3) \
             ON CONFLICT (workspace_id, key) DO UPDATE SET dashboard_id = excluded.dashboard_id",
        )
        .bind(ws.to_string())
        .bind(key)
        .bind(dashboard.to_string())
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    async fn drop_dashboard_row(&self, ws: WorkspaceId, key: &str) -> Result<(), TeamError> {
        sqlx::query("DELETE FROM team_workspace_dashboards WHERE workspace_id = ?1 AND key = ?2")
            .bind(ws.to_string())
            .bind(key)
            .execute(self.pool()?)
            .await?;
        Ok(())
    }

    /// A dashboard of this computer as its team file (TW-SY-16 step 1): `None` when it is made by a
    /// workflow with no key in the team folder. `report` and `changed_by` are the caller's.
    fn dashboard_file(
        d: &TeamDashboardHere,
        workflow_keys: &HashMap<WorkflowId, String>,
        report: Option<ordin_journal::TeamReport>,
        changed_by: String,
    ) -> Option<files::TeamDashboardFile> {
        let made_by = match &d.made_by {
            DashboardSource::Workflow { workflow_id, .. } => files::TeamDashboardSource::Workflow {
                workflow_key: workflow_keys.get(workflow_id)?.clone(),
            },
            DashboardSource::Task { .. } | DashboardSource::Conversation => {
                files::TeamDashboardSource::Request
            }
        };
        Some(files::TeamDashboardFile {
            format: 1,
            name: d.name.clone(),
            made_by,
            inputs: d.inputs.clone(),
            report,
            changed_by,
        })
    }

    /// The digest TW-SY-17 step 3 compares to tell a dashboard changed here since the last sync: its
    /// file as this computer renders it now, with the newest report as listed and no `changed_by`.
    fn dashboard_sha(
        d: &TeamDashboardHere,
        workflow_keys: &HashMap<WorkflowId, String>,
    ) -> Option<String> {
        Self::dashboard_file(d, workflow_keys, d.newest.clone(), String::new())
            .map(|f| sha256_hex(&files::render(&f)))
    }

    /// workflow → key of `team_workspace_workflows`.
    async fn workflow_keys(
        &self,
        ws: WorkspaceId,
    ) -> Result<HashMap<WorkflowId, String>, TeamError> {
        Ok(self
            .workflow_rows(ws)
            .await?
            .into_iter()
            .map(|(k, w)| (w, k))
            .collect())
    }

    /// [`Self::dashboard_sha`] of the dashboard a row's key names; `None` when it is not here.
    async fn dashboard_sha_of(&self, ws: WorkspaceId, key: &str) -> Option<String> {
        let id = *self.dashboard_rows(ws).await.ok()?.get(key)?;
        let keys = self.workflow_keys(ws).await.ok()?;
        let listed = self.deps.dashboards.list(ws).await.ok()?;
        listed
            .iter()
            .find(|d| d.dashboard_id == id)
            .and_then(|d| Self::dashboard_sha(d, &keys))
    }

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-16
    /// TW-SY-16: the workspace's dashboards, added to `plan`. Runs after the workflows, so every
    /// workflow of the workspace has its key.
    pub(crate) async fn plan_dashboards(
        &self,
        ws: WorkspaceId,
        tip: &Tip,
        login: &str,
        plan: &mut Plan,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        let records = self.sync_records(ws).await?;
        let listed = match self.deps.dashboards.list(ws).await {
            Ok(listed) => listed,
            Err(e) => {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.dashboards_unread");
                return Ok(());
            }
        };
        let workflow_keys = self.workflow_keys(ws).await?;
        let rows = self.dashboard_rows(ws).await?;
        let by_id: HashMap<DashboardId, String> =
            rows.iter().map(|(k, d)| (*d, k.clone())).collect();
        let listed_ids: HashSet<DashboardId> = listed.iter().map(|d| d.dashboard_id).collect();
        for d in &listed {
            let key = match by_id.get(&d.dashboard_id) {
                Some(k) => k.clone(),
                None => {
                    let k = uuid7();
                    self.put_dashboard_row(ws, &k, d.dashboard_id).await?;
                    k
                }
            };
            let path = files::dashboard_path(&key);
            // 2. The team report got earlier keeps its login; a report made here takes this person's.
            let report = d.newest.clone().map(|mut r| {
                if r.refreshed_by.is_empty() {
                    r.refreshed_by = login.to_owned();
                }
                r
            });
            // 3. The record's `changed_by` when nothing else changed; otherwise this person's.
            let recorded = match (records.get(&path), tip.files.get(&path)) {
                (Some(r), Some(oid)) if r.blob == oid.to_string() => self
                    .read_blobs(
                        self.clone_path(ws),
                        vec![(path.clone(), *oid, files::TEAM_DASHBOARD_FILE_MAX_BYTES)],
                    )
                    .await?
                    .remove(&path)
                    .flatten()
                    .and_then(|b| files::parse_dashboard(&b).ok()),
                _ => None,
            };
            let Some(mut file) = Self::dashboard_file(d, &workflow_keys, report, login.to_owned())
            else {
                store::put_problem(&pool, ws, &path, "TEAM_WS_DASHBOARD_NOT_TAKEN", "").await?;
                continue;
            };
            if let Some(rec) = recorded {
                let same = files::TeamDashboardFile {
                    changed_by: rec.changed_by.clone(),
                    ..file.clone()
                };
                if same == rec {
                    file.changed_by = rec.changed_by;
                }
            }
            let bytes = files::render(&file);
            // 4. Over 5 MB: left out, kept on this computer.
            if bytes.len() as u64 > files::TEAM_DASHBOARD_FILE_MAX_BYTES {
                store::put_problem(&pool, ws, &path, "TEAM_WS_DASHBOARD_NOT_TAKEN", "").await?;
                continue;
            }
            self.clear_own_problem(ws, &path, "TEAM_WS_DASHBOARD_NOT_TAKEN")
                .await?;
            if should_write(&path, &bytes, tip, &records) {
                plan.changes.insert(path, Some(bytes));
                plan.dashboards += 1;
            }
        }
        // 4. A row whose dashboard is gone, with the folder's file as last synced → delete.
        for (key, id) in &rows {
            if listed_ids.contains(id) {
                continue;
            }
            let path = files::dashboard_path(key);
            let ours = records.get(&path).is_some_and(|r| {
                tip.files.get(&path).map(|o| o.to_string()).as_deref() == Some(r.blob.as_str())
            });
            if ours {
                plan.changes.insert(path, None);
                plan.dashboards += 1;
            }
        }
        Ok(())
    }

    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-17
    /// TW-SY-17: each dashboard file new or changed against its record, after the workflows so a
    /// dashboard's workflow is already here.
    pub(crate) async fn get_dashboards(
        &self,
        ws: WorkspaceId,
        b: &Binding,
        tip: &Tip,
        records: &HashMap<String, SyncRecord>,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        let rows = self.dashboard_rows(ws).await?;
        let workflow_keys = self.workflow_keys(ws).await?;
        let workflows_here = self.deps.workflows.list(ws).await.unwrap_or_default();
        let here: HashMap<DashboardId, TeamDashboardHere> = match self
            .deps
            .dashboards
            .list(ws)
            .await
        {
            Ok(listed) => listed.into_iter().map(|d| (d.dashboard_id, d)).collect(),
            Err(e) => {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.dashboards_unread");
                return Ok(());
            }
        };
        // Changed here since the last sync: its digest differs from the record's.
        let changed_here = |id: DashboardId, record: Option<&SyncRecord>| -> bool {
            let Some(d) = here.get(&id) else {
                return false;
            };
            let now = Self::dashboard_sha(d, &workflow_keys);
            match record {
                Some(r) => r.local_sha256 != now,
                None => true,
            }
        };
        for (p, oid) in &tip.files {
            let Some(PathKind::Dashboard { key }) = files::classify(p) else {
                continue;
            };
            let record = records.get(p);
            if record.is_some_and(|r| r.blob == oid.to_string()) {
                continue;
            }
            // 1. Unreadable or a newer format: nothing changed here, tried again when it changes.
            let parsed = self
                .read_blobs(
                    self.clone_path(ws),
                    vec![(p.clone(), *oid, files::TEAM_DASHBOARD_FILE_MAX_BYTES)],
                )
                .await?
                .remove(p)
                .flatten()
                .and_then(|b| files::parse_dashboard(&b).ok());
            let Some(file) = parsed else {
                store::put_problem(
                    &pool,
                    ws,
                    p,
                    "TEAM_WS_DASHBOARD_NOT_TAKEN",
                    &oid.to_string(),
                )
                .await?;
                continue;
            };
            // 2. Its workflow, by key; none here → tried again at the next get.
            let made_by = match &file.made_by {
                files::TeamDashboardSource::Workflow { workflow_key } => {
                    let found = workflow_keys
                        .iter()
                        .find(|(_, k)| *k == workflow_key)
                        .and_then(|(id, _)| {
                            workflows_here
                                .iter()
                                .find(|w| w.workflow_id == *id)
                                .map(|w| (*id, w.latest_version))
                        });
                    match found {
                        Some((workflow_id, version)) => DashboardSource::Workflow {
                            workflow_id,
                            version,
                        },
                        None => {
                            store::put_problem(
                                &pool,
                                ws,
                                p,
                                "TEAM_WS_DASHBOARD_NOT_TAKEN",
                                &oid.to_string(),
                            )
                            .await?;
                            continue;
                        }
                    }
                }
                files::TeamDashboardSource::Request => DashboardSource::Conversation,
            };
            let existing = rows.get(&key).copied().filter(|id| here.contains_key(id));
            // 3. Changed here too → TW-SY-7: this computer's version is kept and sent by the next
            // share; the record takes the remote blob.
            if let Some(id) = existing {
                if changed_here(id, record) {
                    let sha = record.and_then(|r| r.local_sha256.clone());
                    self.put_sync_record(ws, p, "dashboard", &oid.to_string(), sha.as_deref())
                        .await?;
                    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-20
                    let name = here.get(&id).map(|d| d.name.clone()).unwrap_or_default();
                    self.record_replaced(ws, b, tip, p, "dashboard_changed", &name)
                        .await?;
                    continue;
                }
            }
            let input = TeamDashboardIn {
                name: file.name.clone(),
                made_by,
                inputs: file.inputs.clone(),
                report: file.report.clone(),
            };
            match self.deps.dashboards.keep(ws, existing, input).await {
                Ok(id) => {
                    self.put_dashboard_row(ws, &key, id).await?;
                    let sha = match self.deps.dashboards.list(ws).await {
                        Ok(listed) => listed
                            .iter()
                            .find(|d| d.dashboard_id == id)
                            .and_then(|d| Self::dashboard_sha(d, &workflow_keys)),
                        Err(_) => None,
                    };
                    self.put_sync_record(ws, p, "dashboard", &oid.to_string(), sha.as_deref())
                        .await?;
                    store::clear_problem(&pool, ws, p).await?;
                }
                Err(e) => {
                    tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.dashboard_not_taken");
                    store::put_problem(
                        &pool,
                        ws,
                        p,
                        "TEAM_WS_DASHBOARD_NOT_TAKEN",
                        &oid.to_string(),
                    )
                    .await?;
                }
            }
        }
        // 4. A file removed from the folder: unchanged here → removed; changed here → kept, sent
        // again.
        for (p, r) in records {
            if r.kind != "dashboard" || tip.files.contains_key(p) {
                continue;
            }
            let Some(PathKind::Dashboard { key }) = files::classify(p) else {
                continue;
            };
            let Some(id) = rows.get(&key).copied().filter(|id| here.contains_key(id)) else {
                self.drop_dashboard_row(ws, &key).await?;
                self.drop_sync_record(ws, p).await?;
                continue;
            };
            if changed_here(id, Some(r)) {
                // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-20
                let name = here.get(&id).map(|d| d.name.clone()).unwrap_or_default();
                self.record_replaced(ws, b, tip, p, "dashboard_removed", &name)
                    .await?;
                self.drop_sync_record(ws, p).await?;
                continue;
            }
            if let Err(e) = self.deps.dashboards.remove(id).await {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.dashboard_not_removed");
                continue;
            }
            self.drop_dashboard_row(ws, &key).await?;
            self.drop_sync_record(ws, p).await?;
        }
        Ok(())
    }

    /// Whether `share` was sent under the workspace's standing approval.
    pub(crate) async fn is_standing_share(&self, share: &store::Share) -> bool {
        let Ok(Some(row)) = self.synced_team(share.workspace_id).await else {
            return false;
        };
        let Some(standing) = row.approval else {
            return false;
        };
        let Ok(pool) = self.pool() else {
            return false;
        };
        store::share_approval(pool, share.id).await == Some(standing.to_string())
    }
}

/// The sync columns of a `team_workspaces` row in state `team`.
#[derive(Debug, Clone)]
pub(crate) struct TeamRowSync {
    pub approval: Option<ApprovalId>,
    pub paused: bool,
    pub last_synced_at: Option<Timestamp>,
}

// SPEC-GAP-11: TW-SY-9 names no code for a copy the Workspace Service fails (`WS_FILES_FAILED`, a
// datastore error); it is reported as TEAM_DATASTORE_UNAVAILABLE, retryable per its cause.
fn copy_error(e: &WorkspaceError) -> TeamError {
    match e.code() {
        "WS_FOLDER_TOO_LARGE" => TeamError::permanent("TEAM_WS_FOLDER_TOO_LARGE"),
        "WS_SOURCE_NOT_FOUND" | "WS_NOT_TEAM" => TeamError::permanent("TEAM_LINK_NOT_SUITABLE"),
        _ => TeamError::per_cause("TEAM_DATASTORE_UNAVAILABLE", e.retryable()),
    }
}
