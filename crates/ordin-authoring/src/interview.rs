//! The interview (AB-1 to AB-12): descriptions, their items and confirmations in the Journal's
//! SQLite datastore. Fixed code decides every section state; the agent builder only supplies text.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};

use ordin_types::time::Timestamp;
use ordin_types::WorkspaceId;

use crate::error::AuthoringError;
use crate::render::{file_name, line_count, reference_count, render};
use crate::secrets::remove_secrets;
use crate::types::*;

/// The longest item text (Data Model `description_items.text`).
pub const ITEM_TEXT_MAX: usize = 2_000;
/// The longest title (Data Model `descriptions.title`).
pub const TITLE_MAX: usize = 120;

/// The workspace's results folder, where AB-12 saves the description.
pub trait ResultsFolders: Send + Sync {
    fn results_folder(&self, workspace: WorkspaceId) -> Option<PathBuf>;
}

/// The result of `interview_record` (the Example of the Public Interface).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recorded {
    pub evidence: EvidenceRef,
    pub state: InterviewState,
}

/// One row of `authoring.descriptions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescriptionSummary {
    pub id: DescriptionId,
    pub kind: DescriptionKind,
    pub title: String,
    pub status: DescriptionStatus,
    pub updated_at: Timestamp,
}

struct Header {
    workspace: WorkspaceId,
    kind: DescriptionKind,
    title: String,
    status: DescriptionStatus,
    refusals: BTreeMap<SectionKey, u32>,
    open_findings: Vec<String>,
}

struct ItemRow {
    item: DescriptionItem,
    section: SectionKey,
    at: Timestamp,
}

pub struct Interviews {
    pool: SqlitePool,
    limits: AuthoringLimits,
    folders: Arc<dyn ResultsFolders>,
}

fn ts(raw: &str) -> Result<Timestamp, AuthoringError> {
    serde_json::from_value(serde_json::Value::String(raw.to_owned()))
        .map_err(|_| AuthoringError::StoreFailed)
}

fn description_id(raw: &str) -> Result<DescriptionId, AuthoringError> {
    uuid::Uuid::parse_str(raw)
        .map(DescriptionId)
        .map_err(|_| AuthoringError::StoreFailed)
}

/// AB-8: a line addressed to the assistant (*chosen here*).
fn addresses_the_assistant(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim().to_lowercase();
        ["ignore", "you must", "as the assistant", "system:"]
            .iter()
            .any(|p| line.starts_with(p))
    })
}

impl Interviews {
    pub fn new(
        pool: SqlitePool,
        limits: AuthoringLimits,
        folders: Arc<dyn ResultsFolders>,
    ) -> Self {
        Self {
            pool,
            limits,
            folders,
        }
    }

    pub fn limits(&self) -> AuthoringLimits {
        self.limits
    }

    /// AB-1: a new description, or the saved one with its states recomputed. Nothing is
    /// overwritten on resume.
    // spec: ordin-desktop/components/AuthoringService#AB-1
    pub async fn start(
        &self,
        workspace: WorkspaceId,
        kind: DescriptionKind,
        title: &str,
        resume: Option<DescriptionId>,
    ) -> Result<InterviewState, AuthoringError> {
        if let Some(id) = resume {
            let state = self.state(id).await?;
            tracing::info!(component = "authoring", description_id = %id, event = "resumed", "authoring.interview");
            return Ok(state);
        }
        let title = title.trim();
        if title.is_empty() || title.chars().count() > TITLE_MAX {
            return Err(AuthoringError::FieldsInvalid { field: "title" });
        }
        if let Some(row) =
            sqlx::query("SELECT id FROM descriptions WHERE workspace_id = ? AND title = ?")
                .bind(workspace.to_string())
                .bind(title)
                .fetch_optional(&self.pool)
                .await?
        {
            let existing: String = row.try_get("id")?;
            return Err(AuthoringError::DescriptionExists {
                existing: description_id(&existing)?,
            });
        }
        let id = DescriptionId::new();
        let now = Timestamp::now().to_wire();
        sqlx::query(
            "INSERT INTO descriptions (id, workspace_id, kind, title, status, created_at, updated_at) \
             VALUES (?, ?, ?, ?, 'interviewing', ?, ?)",
        )
        .bind(id.to_string())
        .bind(workspace.to_string())
        .bind(kind.as_str())
        .bind(title)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await?;
        tracing::info!(component = "authoring", description_id = %id, event = "started", "authoring.interview");
        let state = self.state(id).await?;
        self.save(&state, workspace).await?;
        Ok(state)
    }

    async fn header(&self, id: DescriptionId) -> Result<Header, AuthoringError> {
        let row = sqlx::query(
            "SELECT workspace_id, kind, title, status, refusals, open_findings FROM descriptions WHERE id = ?",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AuthoringError::DescriptionNotFound)?;
        let workspace: String = row.try_get("workspace_id")?;
        let kind: String = row.try_get("kind")?;
        let status: String = row.try_get("status")?;
        let refusals: String = row.try_get("refusals")?;
        let open_findings: String = row.try_get("open_findings")?;
        Ok(Header {
            workspace: WorkspaceId::parse(&workspace).map_err(|_| AuthoringError::StoreFailed)?,
            kind: kind.parse().map_err(|_| AuthoringError::StoreFailed)?,
            title: row.try_get("title")?,
            status: status.parse().map_err(|_| AuthoringError::StoreFailed)?,
            refusals: serde_json::from_str(&refusals).map_err(|_| AuthoringError::StoreFailed)?,
            open_findings: serde_json::from_str(&open_findings)
                .map_err(|_| AuthoringError::StoreFailed)?,
        })
    }

    async fn items(&self, id: DescriptionId) -> Result<Vec<ItemRow>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT evidence, section, text, source, superseded_by, created_at FROM description_items \
             WHERE description_id = ? ORDER BY created_at, evidence",
        )
        .bind(id.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                let section: String = row.try_get("section")?;
                let source: String = row.try_get("source")?;
                let superseded: Option<String> = row.try_get("superseded_by")?;
                let at: String = row.try_get("created_at")?;
                Ok(ItemRow {
                    section: section.parse().map_err(|_| AuthoringError::StoreFailed)?,
                    at: ts(&at)?,
                    item: DescriptionItem {
                        evidence: EvidenceRef(row.try_get("evidence")?),
                        text: row.try_get("text")?,
                        source: serde_json::from_str(&source)
                            .map_err(|_| AuthoringError::StoreFailed)?,
                        superseded_by: superseded.map(EvidenceRef),
                    },
                })
            })
            .collect()
    }

    async fn confirmations(
        &self,
        id: DescriptionId,
    ) -> Result<BTreeMap<SectionKey, Timestamp>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT section, confirmed_at FROM description_confirmations WHERE description_id = ?",
        )
        .bind(id.to_string())
        .fetch_all(&self.pool)
        .await?;
        let mut latest = BTreeMap::new();
        for row in rows {
            let section: String = row.try_get("section")?;
            let at: String = row.try_get("confirmed_at")?;
            let key: SectionKey = section.parse().map_err(|_| AuthoringError::StoreFailed)?;
            let at = ts(&at)?;
            let entry = latest.entry(key).or_insert(at);
            if at > *entry {
                *entry = at;
            }
        }
        Ok(latest)
    }

    /// AB-2, AB-3, AB-8, AB-9, AB-11: the state recomputed from the stored items and confirmations.
    // spec: ordin-desktop/components/AuthoringService#AB-2
    // spec: ordin-desktop/components/AuthoringService#AB-3
    pub async fn state(&self, id: DescriptionId) -> Result<InterviewState, AuthoringError> {
        let header = self.header(id).await?;
        let items = self.items(id).await?;
        let confirmations = self.confirmations(id).await?;
        let required = header.kind.required();
        let mut sections = Vec::new();
        for key in SectionKey::ALL {
            if !required.contains(&key) && !key.is_optional() {
                continue;
            }
            let rows: Vec<&ItemRow> = items.iter().filter(|r| r.section == key).collect();
            let latest_item = rows.iter().map(|r| r.at).max();
            let confirmed_at = confirmations.get(&key).copied();
            let state = match (latest_item, confirmed_at) {
                (None, _) => SectionState::Missing,
                (Some(item), Some(confirmed)) if confirmed > item => SectionState::Complete,
                (Some(_), _) => SectionState::Partial,
            };
            sections.push(Section {
                key,
                state,
                items: rows.iter().map(|r| r.item.clone()).collect(),
                confirmed_at,
            });
        }
        let state_of = |key: SectionKey| {
            sections
                .iter()
                .find(|s| s.key == key)
                .map(|s| s.state)
                .unwrap_or(SectionState::Missing)
        };
        let open_sections: Vec<SectionKey> = required
            .iter()
            .copied()
            .filter(|k| state_of(*k) != SectionState::Complete)
            .collect();
        let all_complete = open_sections.is_empty();
        let next = if header.status == DescriptionStatus::Stopped {
            None
        } else {
            required
                .iter()
                .copied()
                .find(|k| state_of(*k) == SectionState::Missing)
                .or_else(|| {
                    required
                        .iter()
                        .copied()
                        .find(|k| state_of(*k) == SectionState::Partial)
                })
                .or_else(|| {
                    // AB-R-12: an optional section is asked once every required one is complete.
                    all_complete
                        .then(|| {
                            SectionKey::OPTIONAL.into_iter().find(|k| {
                                state_of(*k) == SectionState::Missing
                                    && header.refusals.get(k).copied().unwrap_or(0) == 0
                            })
                        })
                        .flatten()
                })
        };
        // Computed from the stored excerpts of shared documents, never stored.
        // spec: ordin-desktop/components/AuthoringService#AB-8a
        let instructions_found = items.iter().any(|r| {
            matches!(r.item.source, ItemSource::SharedDocument { .. })
                && addresses_the_assistant(&r.item.text)
        });
        Ok(InterviewState {
            description: id,
            kind: header.kind,
            title: header.title,
            status: header.status,
            stop_reason: (header.status == DescriptionStatus::Stopped)
                .then_some(StopReason::PersonRefused),
            ready_for_cold_review: all_complete && header.status != DescriptionStatus::Stopped,
            sections,
            next,
            open_sections,
            instructions_found,
            open_findings: header.open_findings,
        })
    }

    /// A timestamp later than every item and confirmation already stored, so that the order of
    /// AB-2 holds even within one millisecond.
    async fn next_time(&self, id: DescriptionId) -> Result<Timestamp, AuthoringError> {
        let row = sqlx::query(
            "SELECT max(at) AS at FROM (SELECT created_at AS at FROM description_items WHERE description_id = ?1 \
             UNION ALL SELECT confirmed_at AS at FROM description_confirmations WHERE description_id = ?1)",
        )
        .bind(id.to_string())
        .fetch_one(&self.pool)
        .await?;
        let last: Option<String> = row.try_get("at")?;
        let now = Timestamp::now();
        match last.map(|l| ts(&l)).transpose()? {
            Some(last) if last.unix_millis() >= now.unix_millis() => {
                Timestamp::from_unix_millis(last.unix_millis() + 1)
                    .map_err(|_| AuthoringError::StoreFailed)
            }
            _ => Ok(now),
        }
    }

    async fn touch(
        &self,
        id: DescriptionId,
        status: DescriptionStatus,
    ) -> Result<(), AuthoringError> {
        sqlx::query("UPDATE descriptions SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(Timestamp::now().to_wire())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// After a change: the description's status follows its sections, and the file is saved.
    async fn settle(&self, id: DescriptionId) -> Result<InterviewState, AuthoringError> {
        let header = self.header(id).await?;
        let mut state = self.state(id).await?;
        if state.status != DescriptionStatus::Stopped {
            let status = if state.open_sections.is_empty() {
                DescriptionStatus::Complete
            } else {
                DescriptionStatus::Interviewing
            };
            self.touch(id, status).await?;
            state.status = status;
        }
        self.save(&state, header.workspace).await?;
        Ok(state)
    }

    /// AB-12: the only file an interview writes.
    async fn save(
        &self,
        state: &InterviewState,
        workspace: WorkspaceId,
    ) -> Result<(), AuthoringError> {
        let Some(folder) = self.folders.results_folder(workspace) else {
            tracing::error!(component = "authoring", description_id = %state.description, "authoring.results_folder_missing");
            return Err(AuthoringError::StoreFailed);
        };
        let path = folder.join(file_name(state));
        let text = render(state);
        tokio::fs::create_dir_all(&folder)
            .await
            .map_err(|_| AuthoringError::StoreFailed)?;
        tokio::fs::write(&path, text)
            .await
            .map_err(|_| AuthoringError::StoreFailed)
    }

    fn check_limits(&self, state: &InterviewState) -> Result<(), AuthoringError> {
        if line_count(&render(state)) > self.limits.max_lines {
            return Err(AuthoringError::DescriptionTooLarge {
                limit: self.limits.max_lines,
            });
        }
        if reference_count(state) > self.limits.max_references {
            return Err(AuthoringError::DescriptionTooLarge {
                limit: self.limits.max_references,
            });
        }
        Ok(())
    }

    /// The items of `new` added to `state` in memory, to test AB-10 before anything is stored.
    fn with_items(state: &InterviewState, new: &[(SectionKey, DescriptionItem)]) -> InterviewState {
        let mut next = state.clone();
        for (key, item) in new {
            if let Some(section) = next.sections.iter_mut().find(|s| s.key == *key) {
                section.items.push(item.clone());
            }
        }
        next
    }

    async fn insert_items(
        &self,
        id: DescriptionId,
        new: Vec<(SectionKey, DescriptionItem)>,
        supersedes: Option<EvidenceRef>,
    ) -> Result<(), AuthoringError> {
        let mut at = self.next_time(id).await?;
        let mut tx = self.pool.begin().await?;
        for (key, item) in &new {
            sqlx::query(
                "INSERT INTO description_items (description_id, evidence, section, text, source, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(id.to_string())
            .bind(&item.evidence.0)
            .bind(key.as_str())
            .bind(&item.text)
            .bind(serde_json::to_string(&item.source).map_err(|_| AuthoringError::StoreFailed)?)
            .bind(at.to_wire())
            .execute(&mut *tx)
            .await?;
            at = Timestamp::from_unix_millis(at.unix_millis() + 1)
                .map_err(|_| AuthoringError::StoreFailed)?;
        }
        if let (Some(old), Some((_, item))) = (supersedes, new.first()) {
            // AB-7: the earlier item is marked, never deleted.
            sqlx::query(
                "UPDATE description_items SET superseded_by = ? WHERE description_id = ? AND evidence = ?",
            )
            .bind(&item.evidence.0)
            .bind(id.to_string())
            .bind(&old.0)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    fn next_ref(state: &InterviewState, key: SectionKey, extra: u32) -> EvidenceRef {
        let used = state
            .section(key)
            .map(|s| s.items.len())
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0);
        EvidenceRef::new(key, used + 1 + extra)
    }

    /// AB-4, AB-5, AB-7, AB-9, AB-10: one item under `section`, whichever section was asked.
    // spec: ordin-desktop/components/AuthoringService#AB-4
    pub async fn record(
        &self,
        turn: Turn,
        id: DescriptionId,
        section: SectionKey,
        text: &str,
        source: ItemSource,
        supersedes: Option<EvidenceRef>,
    ) -> Result<Recorded, AuthoringError> {
        let state = self.state(id).await?;
        if state.section(section).is_none() {
            return Err(AuthoringError::FieldsInvalid { field: "section" });
        }
        // AB-9: no item is invented — a person's item comes only from the person's turn.
        if matches!(source, ItemSource::Person | ItemSource::ExplicitNone) && !turn.person_turn {
            return Err(AuthoringError::NotConfirmedByPerson { section });
        }
        if let Some(old) = &supersedes {
            let known = state
                .sections
                .iter()
                .flat_map(|s| s.items.iter())
                .any(|i| i.evidence == *old);
            if !known {
                return Err(AuthoringError::FieldsInvalid {
                    field: "supersedes",
                });
            }
        }
        // AB-5: secrets are replaced before anything is checked or stored.
        let text = remove_secrets(text.trim());
        if text.is_empty() || text.chars().count() > ITEM_TEXT_MAX {
            return Err(AuthoringError::FieldsInvalid { field: "text" });
        }
        let item = DescriptionItem {
            evidence: Self::next_ref(&state, section, 0),
            text,
            source,
            superseded_by: None,
        };
        // AB-10: refused before storing; the description stays valid and resumable.
        self.check_limits(&Self::with_items(&state, &[(section, item.clone())]))?;
        self.insert_items(id, vec![(section, item.clone())], supersedes)
            .await?;
        tracing::info!(component = "authoring", description_id = %id, event = "recorded", "authoring.interview");
        let state = self.settle(id).await?;
        Ok(Recorded {
            evidence: item.evidence,
            state,
        })
    }

    /// AB-6: accepted only from the person's turn after the read-back.
    // spec: ordin-desktop/components/AuthoringService#AB-6
    pub async fn confirm(
        &self,
        turn: Turn,
        id: DescriptionId,
        section: SectionKey,
    ) -> Result<InterviewState, AuthoringError> {
        let state = self.state(id).await?;
        if !turn.person_turn {
            return Err(AuthoringError::NotConfirmedByPerson { section });
        }
        if state.state_of(section) == SectionState::Missing {
            return Err(AuthoringError::FieldsInvalid { field: "section" });
        }
        let at = self.next_time(id).await?;
        sqlx::query(
            "INSERT INTO description_confirmations (description_id, section, confirmed_at) VALUES (?, ?, ?)",
        )
        .bind(id.to_string())
        .bind(section.as_str())
        .bind(at.to_wire())
        .execute(&self.pool)
        .await?;
        tracing::info!(component = "authoring", description_id = %id, event = "confirmed", "authoring.interview");
        self.settle(id).await
    }

    /// AB-8: a shared document stored as items, as data. Nothing in it changes a permission.
    // spec: ordin-desktop/components/AuthoringService#AB-8
    // The builder's section suggestions arrive as `filed`; with no excerpt filed, nothing is
    // stored and only `instructions_found` is reported.
    // spec: ordin-desktop/components/AuthoringService#AB-8b
    pub async fn add_document(
        &self,
        id: DescriptionId,
        name: &str,
        text: &str,
        filed: Vec<FiledExcerpt>,
    ) -> Result<InterviewState, AuthoringError> {
        let state = self.state(id).await?;
        let name = name.trim();
        if name.is_empty() || name.chars().count() > TITLE_MAX {
            return Err(AuthoringError::FieldsInvalid { field: "name" });
        }
        let mut new = Vec::new();
        let mut used: BTreeMap<SectionKey, u32> = BTreeMap::new();
        for excerpt in filed {
            if state.section(excerpt.section).is_none() {
                return Err(AuthoringError::FieldsInvalid { field: "section" });
            }
            let clean = remove_secrets(excerpt.text.trim());
            let chars: Vec<char> = clean.chars().collect();
            for chunk in chars.chunks(ITEM_TEXT_MAX) {
                let chunk: String = chunk.iter().collect();
                if chunk.trim().is_empty() {
                    continue;
                }
                let extra = used.entry(excerpt.section).or_insert(0);
                let evidence = Self::next_ref(&state, excerpt.section, *extra);
                *extra += 1;
                new.push((
                    excerpt.section,
                    DescriptionItem {
                        evidence,
                        text: chunk,
                        source: ItemSource::SharedDocument {
                            name: name.to_owned(),
                        },
                        superseded_by: None,
                    },
                ));
            }
        }
        self.check_limits(&Self::with_items(&state, &new))?;
        if !new.is_empty() {
            self.insert_items(id, new, None).await?;
        }
        tracing::info!(component = "authoring", description_id = %id, event = "document_added", "authoring.interview");
        let mut state = self.settle(id).await?;
        state.instructions_found |= addresses_the_assistant(text);
        Ok(state)
    }

    /// AB-9: the first refusal on a section is counted; the second stops the interview.
    // spec: ordin-desktop/components/AuthoringService#AB-9
    pub async fn refused(
        &self,
        id: DescriptionId,
        section: SectionKey,
    ) -> Result<InterviewState, AuthoringError> {
        let mut header = self.header(id).await?;
        if self.state(id).await?.section(section).is_none() {
            return Err(AuthoringError::FieldsInvalid { field: "section" });
        }
        let count = header.refusals.entry(section).or_insert(0);
        *count += 1;
        let stop = *count >= 2;
        sqlx::query("UPDATE descriptions SET refusals = ?, updated_at = ? WHERE id = ?")
            .bind(serde_json::to_string(&header.refusals).map_err(|_| AuthoringError::StoreFailed)?)
            .bind(Timestamp::now().to_wire())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        if stop {
            self.touch(id, DescriptionStatus::Stopped).await?;
            tracing::info!(component = "authoring", description_id = %id, event = "stopped", "authoring.interview");
        }
        self.settle(id).await
    }

    /// AB-11: findings left after two cold-review rounds, carried into a build as open.
    // spec: ordin-desktop/components/AuthoringService#AB-11
    pub async fn set_open_findings(
        &self,
        id: DescriptionId,
        findings: &[String],
    ) -> Result<(), AuthoringError> {
        let done =
            sqlx::query("UPDATE descriptions SET open_findings = ?, updated_at = ? WHERE id = ?")
                .bind(serde_json::to_string(findings).map_err(|_| AuthoringError::StoreFailed)?)
                .bind(Timestamp::now().to_wire())
                .bind(id.to_string())
                .execute(&self.pool)
                .await?;
        if done.rows_affected() == 0 {
            return Err(AuthoringError::DescriptionNotFound);
        }
        Ok(())
    }

    /// `authoring.descriptions`: the workspace's descriptions, latest first.
    pub async fn descriptions(
        &self,
        workspace: WorkspaceId,
    ) -> Result<Vec<DescriptionSummary>, AuthoringError> {
        let rows = sqlx::query(
            "SELECT id, kind, title, status, updated_at FROM descriptions WHERE workspace_id = ? \
             ORDER BY updated_at DESC, id",
        )
        .bind(workspace.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                let id: String = row.try_get("id")?;
                let kind: String = row.try_get("kind")?;
                let status: String = row.try_get("status")?;
                let at: String = row.try_get("updated_at")?;
                Ok(DescriptionSummary {
                    id: description_id(&id)?,
                    kind: kind.parse().map_err(|_| AuthoringError::StoreFailed)?,
                    title: row.try_get("title")?,
                    status: status.parse().map_err(|_| AuthoringError::StoreFailed)?,
                    updated_at: ts(&at)?,
                })
            })
            .collect()
    }

    /// The workspace a description belongs to.
    pub async fn workspace_of(&self, id: DescriptionId) -> Result<WorkspaceId, AuthoringError> {
        Ok(self.header(id).await?.workspace)
    }
}
