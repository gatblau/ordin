//! TW-SY-31 and TW-SY-32: a meeting's minutes travel in the team folder once the person chooses to
//! share them, and a colleague's shared minutes are kept in step like a dashboard.

use std::collections::{HashMap, HashSet};

use ordin_types::{MinutesId, WorkspaceId};
use sqlx::Row;

use super::{should_write, uuid7, SyncRecord};
use crate::error::TeamError;
use crate::files::{self, PathKind, TeamMinutesFile};
use crate::ports::TeamMinutesHere;
use crate::service::{sha256_hex, TeamKnowledgeService, Tip};
use crate::store::{self, Binding};
use crate::sync::Plan;

const NOT_TAKEN: &str = "TEAM_WS_MINUTES_NOT_TAKEN";

/// TW-SY-32 item 2: SHA-256 of the title, source, source name and body, each followed by `\n`.
fn minutes_sha(m: &TeamMinutesHere) -> String {
    let source = serde_json::to_string(&m.source).unwrap_or_default();
    sha256_hex(format!("{}\n{source}\n{}\n{}\n", m.title, m.source_name, m.body).as_bytes())
}

fn file_of(m: &TeamMinutesHere, changed_by: String) -> TeamMinutesFile {
    TeamMinutesFile {
        format: 1,
        title: m.title.clone(),
        source: m.source,
        source_name: m.source_name.clone(),
        body: m.body.clone(),
        kept_at: m.kept_at,
        edited_at: m.edited_at,
        changed_by,
    }
}

impl TeamKnowledgeService {
    // ---- the person's choice (TW-SY-31 item 2) ----

    /// The workspace must be a team workspace in state `team`.
    async fn minutes_team(&self, ws: WorkspaceId) -> Result<(), TeamError> {
        match self.team_row(ws).await? {
            Some(row) if row.state == "team" => Ok(()),
            _ => Err(TeamError::permanent("TEAM_WS_NOT_TEAM")),
        }
    }

    /// TW-SY-31 item 2: the minutes the person chose to share.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
    pub async fn shared_minutes(&self, ws: WorkspaceId) -> Result<Vec<MinutesId>, TeamError> {
        self.minutes_team(ws).await?;
        let rows = sqlx::query(
            "SELECT minutes_id FROM team_shared_minutes WHERE workspace_id = ?1 ORDER BY minutes_id",
        )
        .bind(ws.to_string())
        .fetch_all(self.pool()?)
        .await?;
        Ok(rows
            .iter()
            .filter_map(|r| r.try_get::<String, _>("minutes_id").ok())
            .filter_map(|id| uuid::Uuid::parse_str(&id).ok().map(MinutesId))
            .collect())
    }

    /// TW-SY-31 item 2: shares one meeting's minutes, or stops sharing them.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
    pub async fn set_minutes_shared(
        &self,
        ws: WorkspaceId,
        minutes: MinutesId,
        shared: bool,
    ) -> Result<(), TeamError> {
        self.minutes_team(ws).await?;
        let here = self
            .deps
            .minutes
            .list(ws)
            .await
            .map_err(|e| TeamError::per_cause("TEAM_DATASTORE_UNAVAILABLE", e.retryable))?;
        if !here.iter().any(|m| m.minutes_id == minutes) {
            return Err(TeamError::permanent("TEAM_WS_MINUTES_NOT_FOUND"));
        }
        self.put_minutes_shared(ws, minutes, shared).await?;
        tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), minutes_id = minutes.to_string().as_str(), shared, "team.minutes_shared_set");
        self.mark_change(ws).await;
        Ok(())
    }

    async fn put_minutes_shared(
        &self,
        ws: WorkspaceId,
        minutes: MinutesId,
        shared: bool,
    ) -> Result<(), TeamError> {
        if shared {
            sqlx::query(
                "INSERT INTO team_shared_minutes (minutes_id, workspace_id, shared_at) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (minutes_id) DO NOTHING",
            )
            .bind(minutes.to_string())
            .bind(ws.to_string())
            .bind(store::now())
            .execute(self.pool()?)
            .await?;
        } else {
            sqlx::query("DELETE FROM team_shared_minutes WHERE minutes_id = ?1")
                .bind(minutes.to_string())
                .execute(self.pool()?)
                .await?;
        }
        Ok(())
    }

    async fn shared_set(&self, ws: WorkspaceId) -> Result<HashSet<MinutesId>, TeamError> {
        let rows =
            sqlx::query("SELECT minutes_id FROM team_shared_minutes WHERE workspace_id = ?1")
                .bind(ws.to_string())
                .fetch_all(self.pool()?)
                .await?;
        Ok(rows
            .iter()
            .filter_map(|r| r.try_get::<String, _>("minutes_id").ok())
            .filter_map(|id| uuid::Uuid::parse_str(&id).ok().map(MinutesId))
            .collect())
    }

    // ---- rows (TW-SY-31 item 1) ----

    /// key → minutes of `team_workspace_minutes`.
    async fn minutes_rows(&self, ws: WorkspaceId) -> Result<HashMap<String, MinutesId>, TeamError> {
        let rows = sqlx::query(
            "SELECT key, minutes_id FROM team_workspace_minutes WHERE workspace_id = ?1",
        )
        .bind(ws.to_string())
        .fetch_all(self.pool()?)
        .await?;
        let mut out = HashMap::new();
        for r in rows {
            let key: String = r.try_get("key")?;
            let id: String = r.try_get("minutes_id")?;
            if let Ok(u) = uuid::Uuid::parse_str(&id) {
                out.insert(key, MinutesId(u));
            }
        }
        Ok(out)
    }

    async fn put_minutes_row(
        &self,
        ws: WorkspaceId,
        key: &str,
        minutes: MinutesId,
    ) -> Result<(), TeamError> {
        sqlx::query(
            "INSERT INTO team_workspace_minutes (workspace_id, key, minutes_id) VALUES (?1, ?2, ?3) \
             ON CONFLICT (workspace_id, key) DO UPDATE SET minutes_id = excluded.minutes_id",
        )
        .bind(ws.to_string())
        .bind(key)
        .bind(minutes.to_string())
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    pub(super) async fn drop_minutes_row(
        &self,
        ws: WorkspaceId,
        key: &str,
    ) -> Result<(), TeamError> {
        sqlx::query("DELETE FROM team_workspace_minutes WHERE workspace_id = ?1 AND key = ?2")
            .bind(ws.to_string())
            .bind(key)
            .execute(self.pool()?)
            .await?;
        Ok(())
    }

    /// The digest of the minutes a row's key names; `None` when they are not here.
    pub(super) async fn minutes_sha_of(&self, ws: WorkspaceId, key: &str) -> Option<String> {
        let id = *self.minutes_rows(ws).await.ok()?.get(key)?;
        let listed = self.deps.minutes.list(ws).await.ok()?;
        listed.iter().find(|m| m.minutes_id == id).map(minutes_sha)
    }

    // ---- the share (TW-SY-31 item 4) ----

    /// TW-SY-31 item 4: the shared minutes, added to `plan`.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-31
    pub(super) async fn plan_minutes(
        &self,
        ws: WorkspaceId,
        tip: &Tip,
        login: &str,
        plan: &mut Plan,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        let records = self.sync_records(ws).await?;
        let listed = match self.deps.minutes.list(ws).await {
            Ok(listed) => listed,
            Err(e) => {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.minutes_unread");
                return Ok(());
            }
        };
        let shared = self.shared_set(ws).await?;
        let rows = self.minutes_rows(ws).await?;
        let by_id: HashMap<MinutesId, String> = rows.iter().map(|(k, m)| (*m, k.clone())).collect();
        let mut planned: HashSet<MinutesId> = HashSet::new();
        for m in listed.iter().filter(|m| shared.contains(&m.minutes_id)) {
            let key = match by_id.get(&m.minutes_id) {
                Some(k) => k.clone(),
                None => {
                    let k = uuid7();
                    self.put_minutes_row(ws, &k, m.minutes_id).await?;
                    k
                }
            };
            planned.insert(m.minutes_id);
            let path = files::minutes_path(&key);
            // The record's `changed_by` when nothing changed here since; otherwise this person's.
            let recorded = match (records.get(&path), tip.files.get(&path)) {
                (Some(r), Some(oid)) if r.blob == oid.to_string() => self
                    .read_blobs(
                        self.clone_path(ws),
                        vec![(path.clone(), *oid, files::TEAM_MINUTES_FILE_MAX_BYTES)],
                    )
                    .await?
                    .remove(&path)
                    .flatten()
                    .and_then(|b| files::parse_minutes(&b).ok()),
                _ => None,
            };
            let mut file = file_of(m, login.to_owned());
            if let Some(rec) = recorded {
                if (TeamMinutesFile {
                    changed_by: rec.changed_by.clone(),
                    ..file.clone()
                }) == rec
                {
                    file.changed_by = rec.changed_by;
                }
            }
            let bytes = files::render(&file);
            if bytes.len() as u64 > files::TEAM_MINUTES_FILE_MAX_BYTES {
                store::put_problem(&pool, ws, &path, NOT_TAKEN, "").await?;
                continue;
            }
            self.clear_own_problem(ws, &path, NOT_TAKEN).await?;
            if should_write(&path, &bytes, tip, &records) {
                plan.changes.insert(path, Some(bytes));
                plan.minutes += 1;
            }
        }
        // A row whose minutes are gone or no longer shared, with the file as last synced → delete.
        for (key, id) in &rows {
            if planned.contains(id) {
                continue;
            }
            let path = files::minutes_path(key);
            let ours = records.get(&path).is_some_and(|r| {
                tip.files.get(&path).map(|o| o.to_string()).as_deref() == Some(r.blob.as_str())
            });
            if ours {
                plan.changes.insert(path, None);
                plan.minutes += 1;
            }
        }
        Ok(())
    }

    // ---- the get (TW-SY-32) ----

    /// TW-SY-32: each minutes file new or changed against its record, and each one removed.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-SY-32
    pub(super) async fn get_minutes(
        &self,
        ws: WorkspaceId,
        b: &Binding,
        tip: &Tip,
        records: &HashMap<String, SyncRecord>,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?.clone();
        let rows = self.minutes_rows(ws).await?;
        let here: HashMap<MinutesId, TeamMinutesHere> = match self.deps.minutes.list(ws).await {
            Ok(listed) => listed.into_iter().map(|m| (m.minutes_id, m)).collect(),
            Err(e) => {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.minutes_unread");
                return Ok(());
            }
        };
        let changed_here = |id: MinutesId, record: Option<&SyncRecord>| -> bool {
            let Some(m) = here.get(&id) else {
                return false;
            };
            match record {
                Some(r) => r.local_sha256.as_deref() != Some(minutes_sha(m).as_str()),
                None => true,
            }
        };
        for (p, oid) in &tip.files {
            let Some(PathKind::Minutes { key }) = files::classify(p) else {
                continue;
            };
            let record = records.get(p);
            if record.is_some_and(|r| r.blob == oid.to_string()) {
                continue;
            }
            // 1. Unreadable or newer: nothing changes here; tried again when it changes.
            let parsed = self
                .read_blobs(
                    self.clone_path(ws),
                    vec![(p.clone(), *oid, files::TEAM_MINUTES_FILE_MAX_BYTES)],
                )
                .await?
                .remove(p)
                .flatten()
                .and_then(|b| files::parse_minutes(&b).ok());
            let Some(file) = parsed else {
                store::put_problem(&pool, ws, p, NOT_TAKEN, &oid.to_string()).await?;
                continue;
            };
            let existing = rows.get(&key).copied().filter(|id| here.contains_key(id));
            // 2. Changed here too: this computer's version is kept and shared next.
            if let Some(id) = existing {
                if changed_here(id, record) {
                    let sha = record.and_then(|r| r.local_sha256.clone());
                    self.put_sync_record(ws, p, "minutes", &oid.to_string(), sha.as_deref())
                        .await?;
                    let title = here.get(&id).map(|m| m.title.clone()).unwrap_or_default();
                    self.record_replaced(ws, b, tip, p, "minutes_changed", &title)
                        .await?;
                    continue;
                }
            }
            match self.deps.minutes.keep(ws, existing, file).await {
                Ok(id) => {
                    self.put_minutes_row(ws, &key, id).await?;
                    self.put_minutes_shared(ws, id, true).await?;
                    let sha = match self.deps.minutes.list(ws).await {
                        Ok(listed) => listed.iter().find(|m| m.minutes_id == id).map(minutes_sha),
                        Err(_) => None,
                    };
                    self.put_sync_record(ws, p, "minutes", &oid.to_string(), sha.as_deref())
                        .await?;
                    store::clear_problem(&pool, ws, p).await?;
                }
                Err(e) => {
                    tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.minutes_not_taken");
                    store::put_problem(&pool, ws, p, NOT_TAKEN, &oid.to_string()).await?;
                }
            }
        }
        // 3. A file removed from the folder: unchanged here → removed; changed here → kept, sent
        // again.
        for (p, r) in records {
            if r.kind != "minutes" || tip.files.contains_key(p) {
                continue;
            }
            let Some(PathKind::Minutes { key }) = files::classify(p) else {
                continue;
            };
            let Some(id) = rows.get(&key).copied().filter(|id| here.contains_key(id)) else {
                self.drop_minutes_row(ws, &key).await?;
                self.drop_sync_record(ws, p).await?;
                continue;
            };
            if changed_here(id, Some(r)) {
                let title = here.get(&id).map(|m| m.title.clone()).unwrap_or_default();
                self.record_replaced(ws, b, tip, p, "minutes_removed", &title)
                    .await?;
                self.drop_sync_record(ws, p).await?;
                continue;
            }
            if let Err(e) = self.deps.minutes.remove(id).await {
                tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), code = e.code, "team.minutes_not_removed");
                continue;
            }
            self.put_minutes_shared(ws, id, false).await?;
            self.drop_minutes_row(ws, &key).await?;
            self.drop_sync_record(ws, p).await?;
        }
        Ok(())
    }
}
