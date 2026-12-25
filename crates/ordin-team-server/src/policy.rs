//! The per-function conflict policies (TeamServer.md *Approach*) and the built-in *later share wins*
//! of the workspace and memory functions (Internal Logic 6).

use chrono::{DateTime, Utc};
use ordin_types::domain::register::{TeamChangeSet, TeamFunction, TeamRevision};
use ordin_types::{TeamId, TeamItemId};

/// A refusal that rolls back the whole change set.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyRefusal {
    pub code: &'static str,
    pub items: Vec<TeamItemId>,
    /// Why each item is refused, for a policy whose Error Table names a reason per item
    /// (RegisterRuntime.md `RRT_INVALID`); empty otherwise.
    // The reasons are carried beside the items.
    // spec: ordin-desktop/components/TeamServer#TS-WR-12
    pub reasons: Vec<(TeamItemId, &'static str)>,
}

impl PolicyRefusal {
    pub fn of(code: &'static str, items: Vec<TeamItemId>) -> PolicyRefusal {
        PolicyRefusal {
            code,
            items,
            reasons: Vec::new(),
        }
    }
}

// spec: ordin-desktop/components/TeamServer#ConflictPolicy
#[async_trait::async_trait]
pub trait ConflictPolicy: Send + Sync {
    fn function(&self) -> TeamFunction;
    /// Inside the apply transaction; returns the items replaced, or a refusal that rolls back the
    /// whole change set.
    async fn apply(
        &self,
        tx: &mut sqlx::PgConnection,
        team: TeamId,
        cs: &TeamChangeSet,
        revision: TeamRevision,
    ) -> Result<Vec<TeamItemId>, PolicyRefusal>;

    /// The daily retention's share of a function that keeps replaced rows in its own tables: deletes
    /// those replaced before `cutoff` and returns how many (RegisterRuntime.md *Internal Logic* 7).
    async fn retain(
        &self,
        _conn: &mut sqlx::PgConnection,
        _cutoff: DateTime<Utc>,
    ) -> Result<u64, PolicyRefusal> {
        Ok(0)
    }
}

fn store_refusal(_: sqlx::Error) -> PolicyRefusal {
    PolicyRefusal::of("TSRV_STORE", Vec::new())
}

/// The two tables a later-share-wins function keeps (Data Model).
#[derive(Clone, Copy)]
enum Tables {
    Workspace,
    Memory,
}

/// *Later share wins*: the current row is copied into the versions table, the new content written
/// with the change set's revision; `base` is recorded and never compared; a removal keeps a
/// tombstone so pulls deliver it.
// spec: ordin-desktop/components/TeamServer#LaterShareWins
pub struct LaterShareWins {
    function: TeamFunction,
    tables: Tables,
}

impl LaterShareWins {
    /// The workspace function (`team-workspace`).
    pub fn workspace() -> LaterShareWins {
        LaterShareWins {
            function: TeamFunction::Workspace,
            tables: Tables::Workspace,
        }
    }

    /// The memory function (`team-memory`).
    pub fn memory() -> LaterShareWins {
        LaterShareWins {
            function: TeamFunction::Memory,
            tables: Tables::Memory,
        }
    }
}

#[async_trait::async_trait]
impl ConflictPolicy for LaterShareWins {
    fn function(&self) -> TeamFunction {
        self.function
    }

    async fn apply(
        &self,
        tx: &mut sqlx::PgConnection,
        team: TeamId,
        cs: &TeamChangeSet,
        revision: TeamRevision,
    ) -> Result<Vec<TeamItemId>, PolicyRefusal> {
        let Some(workspace) = cs.workspace_id else {
            // Checked before the policy runs (`apply_change_set`); kept so the policy never writes a
            // row without its workspace.
            return Err(PolicyRefusal::of("SVC_INPUT_INVALID", Vec::new()));
        };
        let now: DateTime<Utc> = Utc::now();
        let mut replaced = Vec::new();
        for change in &cs.changes {
            let existing = match self.tables {
                Tables::Workspace => {
                    sqlx::query(
                        "INSERT INTO team_workspace.item_versions (team_id, item_id, revision, content, file_sha256, author, replaced_at) \
                         SELECT team_id, item_id, revision, content, file_sha256, author, $3 FROM team_workspace.items \
                         WHERE team_id = $1 AND item_id = $2 \
                         ON CONFLICT DO NOTHING",
                    )
                    .bind(team.0)
                    .bind(change.item_id.0)
                    .bind(now)
                    .execute(&mut *tx)
                    .await
                    .map_err(store_refusal)?
                    .rows_affected()
                }
                Tables::Memory => {
                    sqlx::query(
                        "INSERT INTO team_memory.fact_versions (team_id, item_id, revision, content, author, replaced_at) \
                         SELECT team_id, item_id, revision, content, author, $3 FROM team_memory.facts \
                         WHERE team_id = $1 AND item_id = $2 \
                         ON CONFLICT DO NOTHING",
                    )
                    .bind(team.0)
                    .bind(change.item_id.0)
                    .bind(now)
                    .execute(&mut *tx)
                    .await
                    .map_err(store_refusal)?
                    .rows_affected()
                }
            };
            if existing > 0 {
                replaced.push(change.item_id);
            }
            match self.tables {
                Tables::Workspace => {
                    sqlx::query(
                        "INSERT INTO team_workspace.items (team_id, item_id, workspace_id, item_kind, content, file_sha256, revision, author, at) \
                         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
                         ON CONFLICT (team_id, item_id) DO UPDATE SET workspace_id = $3, item_kind = $4, content = $5, \
                         file_sha256 = $6, revision = $7, author = $8, at = $9",
                    )
                    .bind(team.0)
                    .bind(change.item_id.0)
                    .bind(workspace.0)
                    .bind(&change.item_kind)
                    .bind(&change.content)
                    .bind(change.file.as_ref().map(|f| f.sha256.0.clone()))
                    .bind(revision.0)
                    .bind(&cs.author)
                    .bind(now)
                    .execute(&mut *tx)
                    .await
                    .map_err(store_refusal)?;
                }
                Tables::Memory => {
                    sqlx::query(
                        "INSERT INTO team_memory.facts (team_id, item_id, workspace_id, content, search, revision, author, at) \
                         VALUES ($1, $2, $3, $4, CASE WHEN $4::jsonb IS NULL THEN NULL ELSE jsonb_to_tsvector('simple', $4::jsonb, '[\"string\"]') END, $5, $6, $7) \
                         ON CONFLICT (team_id, item_id) DO UPDATE SET workspace_id = $3, content = $4, search = EXCLUDED.search, \
                         revision = $5, author = $6, at = $7",
                    )
                    .bind(team.0)
                    .bind(change.item_id.0)
                    .bind(workspace.0)
                    .bind(&change.content)
                    .bind(revision.0)
                    .bind(&cs.author)
                    .bind(now)
                    .execute(&mut *tx)
                    .await
                    .map_err(store_refusal)?;
                }
            }
        }
        Ok(replaced)
    }
}
