//! The `leanix_service` tables (LeanixService.md *Data Model*). Every query is parameterised.

use ordin_types::time::{parse_rfc3339_ms_utc, Timestamp};
use ordin_types::{AgentInstanceId, ApprovalId, ExternalActionKey, RunId, WorkspaceId};
use sqlx::{Row as _, SqlitePool};

use crate::error::{code, LeanixServiceError};
use crate::types::{ChangeState, LeanixAccess, LeanixChangeId, LeanixGrant};

fn store_failed<E>(_: E) -> LeanixServiceError {
    LeanixServiceError::Unavailable {
        code: code::STORE_UNAVAILABLE,
    }
}

pub(crate) fn ts(raw: &str) -> Result<Timestamp, LeanixServiceError> {
    parse_rfc3339_ms_utc(raw)
        .map(Timestamp)
        .map_err(store_failed)
}

fn parse<T: std::str::FromStr>(raw: &str) -> Result<T, LeanixServiceError> {
    raw.parse().map_err(store_failed)
}

/// The change kinds of the `kind` column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangeKind {
    CreateFactSheet,
    ChangeFactSheet,
    CopyReport,
}

impl ChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeKind::CreateFactSheet => "create_fact_sheet",
            ChangeKind::ChangeFactSheet => "change_fact_sheet",
            ChangeKind::CopyReport => "copy_report",
        }
    }
    fn from_str(raw: &str) -> Result<Self, LeanixServiceError> {
        match raw {
            "create_fact_sheet" => Ok(ChangeKind::CreateFactSheet),
            "change_fact_sheet" => Ok(ChangeKind::ChangeFactSheet),
            "copy_report" => Ok(ChangeKind::CopyReport),
            other => Err(store_failed(other)),
        }
    }
}

/// One `leanix_changes` row.
#[derive(Debug, Clone)]
pub(crate) struct ChangeRow {
    pub id: LeanixChangeId,
    pub workspace_id: WorkspaceId,
    pub run_id: RunId,
    pub kind: ChangeKind,
    pub target_id: Option<String>,
    pub target_name: String,
    pub fs_type: Option<String>,
    pub rev: Option<i64>,
    pub body: String,
    pub summary: String,
    pub approval_id: ApprovalId,
    pub state: ChangeState,
    pub action_key: Option<ExternalActionKey>,
    pub result: Option<String>,
    pub reason_code: Option<String>,
    pub reason_detail: Option<String>,
    pub asked_at: Timestamp,
    pub decided_at: Option<Timestamp>,
}

/// The columns of `leanix_changes` every read selects (a macro, so each query stays a literal).
macro_rules! columns {
    () => {
        "id, workspace_id, run_id, kind, target_id, target_name, fs_type, rev, body, summary, \
         approval_id, state, action_key, result, reason_code, reason_detail, asked_at, decided_at"
    };
}

fn row_of(r: &sqlx::sqlite::SqliteRow) -> Result<ChangeRow, LeanixServiceError> {
    let text = |c: &str| r.try_get::<String, _>(c).map_err(store_failed);
    let opt = |c: &str| r.try_get::<Option<String>, _>(c).map_err(store_failed);
    Ok(ChangeRow {
        id: LeanixChangeId(parse(&text("id")?)?),
        workspace_id: parse(&text("workspace_id")?)?,
        run_id: parse(&text("run_id")?)?,
        kind: ChangeKind::from_str(&text("kind")?)?,
        target_id: opt("target_id")?,
        target_name: text("target_name")?,
        fs_type: opt("fs_type")?,
        rev: r.try_get::<Option<i64>, _>("rev").map_err(store_failed)?,
        body: text("body")?,
        summary: text("summary")?,
        approval_id: parse(&text("approval_id")?)?,
        state: ChangeState::from_str(&text("state")?).ok_or_else(|| store_failed(()))?,
        action_key: opt("action_key")?.map(|k| parse(&k)).transpose()?,
        result: opt("result")?,
        reason_code: opt("reason_code")?,
        reason_detail: opt("reason_detail")?,
        asked_at: ts(&text("asked_at")?)?,
        decided_at: opt("decided_at")?.map(|t| ts(&t)).transpose()?,
    })
}

pub(crate) async fn insert_change(
    pool: &SqlitePool,
    row: &ChangeRow,
) -> Result<(), LeanixServiceError> {
    sqlx::query(
        "INSERT INTO leanix_changes (id, workspace_id, run_id, kind, target_id, target_name, fs_type, rev, \
         body, summary, approval_id, state, asked_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(row.id.0.to_string())
    .bind(row.workspace_id.to_string())
    .bind(row.run_id.to_string())
    .bind(row.kind.as_str())
    .bind(&row.target_id)
    .bind(&row.target_name)
    .bind(&row.fs_type)
    .bind(row.rev)
    .bind(&row.body)
    .bind(&row.summary)
    .bind(row.approval_id.to_string())
    .bind(row.state.as_str())
    .bind(row.asked_at.to_wire())
    .execute(pool)
    .await
    .map_err(store_failed)?;
    Ok(())
}

pub(crate) async fn change(
    pool: &SqlitePool,
    id: LeanixChangeId,
) -> Result<Option<ChangeRow>, LeanixServiceError> {
    let found = sqlx::query(concat!(
        "SELECT ",
        columns!(),
        " FROM leanix_changes WHERE id = ?"
    ))
    .bind(id.0.to_string())
    .fetch_optional(pool)
    .await
    .map_err(store_failed)?;
    found.as_ref().map(row_of).transpose()
}

pub(crate) async fn change_by_approval(
    pool: &SqlitePool,
    approval_id: ApprovalId,
) -> Result<Option<ChangeRow>, LeanixServiceError> {
    let found = sqlx::query(concat!(
        "SELECT ",
        columns!(),
        " FROM leanix_changes WHERE approval_id = ?"
    ))
    .bind(approval_id.to_string())
    .fetch_optional(pool)
    .await
    .map_err(store_failed)?;
    found.as_ref().map(row_of).transpose()
}

pub(crate) async fn changes_in_state(
    pool: &SqlitePool,
    state: ChangeState,
) -> Result<Vec<ChangeRow>, LeanixServiceError> {
    let rows = sqlx::query(concat!(
        "SELECT ",
        columns!(),
        " FROM leanix_changes WHERE state = ? ORDER BY asked_at, id"
    ))
    .bind(state.as_str())
    .fetch_all(pool)
    .await
    .map_err(store_failed)?;
    rows.iter().map(row_of).collect()
}

/// Newest first, after the cursor `(asked_at, id)` when given; at most `limit` rows.
pub(crate) async fn changes_page(
    pool: &SqlitePool,
    ws: WorkspaceId,
    after: Option<(String, String)>,
    limit: i64,
) -> Result<Vec<ChangeRow>, LeanixServiceError> {
    let rows = match after {
        None => {
            sqlx::query(concat!(
                "SELECT ",
                columns!(),
                " FROM leanix_changes WHERE workspace_id = ? ORDER BY asked_at DESC, id DESC LIMIT ?"
            ))
            .bind(ws.to_string()).bind(limit).fetch_all(pool).await
        }
        Some((asked_at, id)) => {
            sqlx::query(concat!(
                "SELECT ",
                columns!(),
                " FROM leanix_changes WHERE workspace_id = ? AND (asked_at < ? OR (asked_at = ? AND id < ?)) \
                 ORDER BY asked_at DESC, id DESC LIMIT ?"
            ))
                .bind(ws.to_string())
                .bind(&asked_at)
                .bind(&asked_at)
                .bind(&id)
                .bind(limit)
                .fetch_all(pool)
                .await
        }
    }
    .map_err(store_failed)?;
    rows.iter().map(row_of).collect()
}

/// `waiting_for_you` → `state`, with `decided_at`. True when the row moved.
pub(crate) async fn decide(
    pool: &SqlitePool,
    id: LeanixChangeId,
    state: ChangeState,
) -> Result<bool, LeanixServiceError> {
    let done = sqlx::query(
        "UPDATE leanix_changes SET state = ?, decided_at = ? WHERE id = ? AND state = 'waiting_for_you'",
    )
    .bind(state.as_str())
    .bind(Timestamp::now().to_wire())
    .bind(id.0.to_string())
    .execute(pool)
    .await
    .map_err(store_failed)?;
    Ok(done.rows_affected() == 1)
}

pub(crate) async fn set_action_key(
    pool: &SqlitePool,
    id: LeanixChangeId,
    key: ExternalActionKey,
) -> Result<(), LeanixServiceError> {
    sqlx::query("UPDATE leanix_changes SET action_key = ? WHERE id = ?")
        .bind(key.to_string())
        .bind(id.0.to_string())
        .execute(pool)
        .await
        .map_err(store_failed)?;
    Ok(())
}

/// `applying` → an ended state, with its result or reason.
pub(crate) async fn finish(
    pool: &SqlitePool,
    id: LeanixChangeId,
    state: ChangeState,
    result: Option<&str>,
    reason_code: Option<&str>,
    reason_detail: Option<&str>,
) -> Result<(), LeanixServiceError> {
    sqlx::query(
        "UPDATE leanix_changes SET state = ?, result = ?, reason_code = ?, reason_detail = ? \
         WHERE id = ? AND state = 'applying'",
    )
    .bind(state.as_str())
    .bind(result)
    .bind(reason_code)
    .bind(reason_detail)
    .bind(id.0.to_string())
    .execute(pool)
    .await
    .map_err(store_failed)?;
    Ok(())
}

pub(crate) async fn grant(
    pool: &SqlitePool,
    ws: WorkspaceId,
    agent: AgentInstanceId,
) -> Result<Option<LeanixAccess>, LeanixServiceError> {
    let found: Option<String> = sqlx::query_scalar(
        "SELECT access FROM leanix_grants WHERE workspace_id = ? AND agent_instance_id = ?",
    )
    .bind(ws.to_string())
    .bind(agent.to_string())
    .fetch_optional(pool)
    .await
    .map_err(store_failed)?;
    Ok(found.as_deref().and_then(LeanixAccess::from_str))
}

pub(crate) async fn set_grant(
    pool: &SqlitePool,
    ws: WorkspaceId,
    agent: AgentInstanceId,
    access: Option<LeanixAccess>,
) -> Result<(), LeanixServiceError> {
    match access {
        Some(access) => sqlx::query(
            "INSERT INTO leanix_grants (workspace_id, agent_instance_id, access, granted_at) VALUES (?, ?, ?, ?) \
             ON CONFLICT (workspace_id, agent_instance_id) DO UPDATE SET access = excluded.access, granted_at = excluded.granted_at",
        )
        .bind(ws.to_string())
        .bind(agent.to_string())
        .bind(access.as_str())
        .bind(Timestamp::now().to_wire())
        .execute(pool)
        .await,
        None => sqlx::query("DELETE FROM leanix_grants WHERE workspace_id = ? AND agent_instance_id = ?")
            .bind(ws.to_string())
            .bind(agent.to_string())
            .execute(pool)
            .await,
    }
    .map_err(store_failed)?;
    Ok(())
}

pub(crate) async fn grants(
    pool: &SqlitePool,
    ws: WorkspaceId,
) -> Result<Vec<LeanixGrant>, LeanixServiceError> {
    let rows = sqlx::query(
        "SELECT agent_instance_id, access, granted_at FROM leanix_grants WHERE workspace_id = ? ORDER BY granted_at, agent_instance_id",
    )
    .bind(ws.to_string())
    .fetch_all(pool)
    .await
    .map_err(store_failed)?;
    rows.iter()
        .map(|r| {
            let text = |c: &str| r.try_get::<String, _>(c).map_err(store_failed);
            Ok(LeanixGrant {
                agent_instance_id: parse(&text("agent_instance_id")?)?,
                access: LeanixAccess::from_str(&text("access")?).ok_or_else(|| store_failed(()))?,
                granted_at: ts(&text("granted_at")?)?,
            })
        })
        .collect()
}

/// `workspace_removed`: the workspace's grants and change rows, in one transaction.
pub(crate) async fn remove_workspace(
    pool: &SqlitePool,
    ws: WorkspaceId,
) -> Result<(), LeanixServiceError> {
    let mut tx = pool.begin().await.map_err(store_failed)?;
    for sql in [
        "DELETE FROM leanix_grants WHERE workspace_id = ?",
        "DELETE FROM leanix_changes WHERE workspace_id = ?",
    ] {
        sqlx::query(sql)
            .bind(ws.to_string())
            .execute(&mut *tx)
            .await
            .map_err(store_failed)?;
    }
    tx.commit().await.map_err(store_failed)
}
