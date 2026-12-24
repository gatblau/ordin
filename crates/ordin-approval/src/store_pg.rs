//! The PostgreSQL implementation of the Approval Service's store (ApprovalService.md AS-PG-1,
//! AS-PG-2). Times are kept to the millisecond, as SQLite's text times are, so a page cursor made on
//! either engine names a row exactly.

use async_trait::async_trait;
use ordin_types::domain::runs::ApprovalState;
use ordin_types::time::Timestamp;
use ordin_types::wire::approval::ApprovalCard;
use ordin_types::wire::rules::ActionProposal;
use ordin_types::{ApprovalId, Cursor, RunId, WorkspaceId};
use sqlx::postgres::PgRow;
use sqlx::types::chrono::{DateTime, Utc};
use sqlx::types::Uuid;
use sqlx::{PgPool, Row};

use crate::error::ApprovalError;
use crate::model::{ApprovalRecord, ApprovalRequest, ApprovedFor, Ids};
use crate::store::{
    affected_json, asker_columns, card_json, parse_affected, parse_approved_for, parse_card,
    parse_state, state_text, ApprovalStore, Asker, Button, ButtonLookup, StateRow, PAGE_SIZE,
};

/// The columns of one `ApprovalRecord`, then `created_at` (the paging key), then the caller's tail.
macro_rules! select_record {
    ($tail:literal) => {
        concat!(
            "SELECT id, workspace_id, action, destination, affected_records::text AS affected_records, \
             consequence, card::text AS card, state, decided_by, decided_on, decided_at, created_at, \
             approved_for FROM approvals ",
            $tail
        )
    };
}

/// A time cut to the millisecond.
// spec: ordin-desktop/components/ApprovalService#AS-PG-2
fn millis(at: Timestamp) -> Result<Timestamp, ApprovalError> {
    Timestamp::from_unix_millis(at.unix_millis())
        .map_err(|_| ApprovalError::corrupt("approval timestamp"))
}

fn ids(approval: Uuid, workspace: Uuid) -> Ids {
    Ids {
        approval: ApprovalId(approval),
        workspace: WorkspaceId(workspace),
    }
}

fn record_from_row(row: &PgRow) -> Result<ApprovalRecord, ApprovalError> {
    Ok(ApprovalRecord {
        card: parse_card(&row.try_get::<String, _>("card")?)?,
        proposal: ActionProposal {
            action: row.try_get("action")?,
            destination: row.try_get("destination")?,
            affects: parse_affected(&row.try_get::<String, _>("affected_records")?)?,
            consequence: row.try_get("consequence")?,
        },
        state: parse_state(&row.try_get::<String, _>("state")?)?,
        decided_by: row.try_get("decided_by")?,
        decided_on: row.try_get("decided_on")?,
        decided_at: row
            .try_get::<Option<DateTime<Utc>>, _>("decided_at")?
            .map(Timestamp),
        approved_for: parse_approved_for(&row.try_get::<String, _>("approved_for")?)?,
    })
}

/// The store on a team server's PostgreSQL database.
// spec: ordin-desktop/components/ApprovalService#AS-PG-1
pub(crate) struct PostgresApprovalStore(pub PgPool);

#[async_trait]
impl ApprovalStore for PostgresApprovalStore {
    async fn insert(
        &self,
        card: &ApprovalCard,
        req: &ApprovalRequest,
        refs: &[(Button, String)],
    ) -> Result<(), ApprovalError> {
        let (kind, run_id, crew_run_id, round) = asker_columns(&card.asked_by);
        let round = round
            .map(i32::try_from)
            .transpose()
            .map_err(|_| ApprovalError::corrupt("crew round"))?;
        let mut tx = self.0.begin().await?;
        sqlx::query(
            "INSERT INTO approvals (id, workspace_id, asked_by_kind, asked_by_run_id, \
             asked_by_crew_run_id, asked_by_round, action, destination, affected_records, \
             consequence, card, asker, leaves_company, state, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::text::jsonb, $10, $11::text::jsonb, $12, \
             $13, 'pending', $14)",
        )
        .bind(card.approval_id.0)
        .bind(card.workspace_id.0)
        .bind(kind)
        .bind(run_id.map(|id| id.0))
        .bind(crew_run_id.map(|id| id.0))
        .bind(round)
        .bind(&req.proposal.action)
        .bind(&req.proposal.destination)
        .bind(affected_json(req)?)
        .bind(&req.proposal.consequence)
        .bind(card_json(card)?)
        .bind(req.asker.as_deref())
        .bind(req.leaves_company)
        .bind(millis(card.created_at)?.0)
        .execute(&mut *tx)
        .await?;
        for (button, card_ref) in refs {
            sqlx::query(
                "INSERT INTO approval_buttons (card_ref, approval_id, button, state) \
                 VALUES ($1, $2, $3, 'open')",
            )
            .bind(card_ref)
            .bind(card.approval_id.0)
            .bind(button.text())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn pending_ids(&self) -> Result<Vec<ApprovalId>, ApprovalError> {
        let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM approvals WHERE state = 'pending'")
            .fetch_all(&self.0)
            .await?;
        Ok(ids.into_iter().map(ApprovalId).collect())
    }

    async fn button_lookup(&self, card_ref: &str) -> Result<Option<ButtonLookup>, ApprovalError> {
        let row = sqlx::query(
            "SELECT b.approval_id, b.button, b.state AS button_state, a.workspace_id, \
             a.state AS approval_state, a.decided_on, a.asker, a.leaves_company, \
             COALESCE((a.card ->> 'for_task')::boolean, false) AS for_task \
             FROM approval_buttons b JOIN approvals a ON a.id = b.approval_id WHERE b.card_ref = $1",
        )
        .bind(card_ref)
        .fetch_optional(&self.0)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(ButtonLookup {
            ids: ids(row.try_get("approval_id")?, row.try_get("workspace_id")?),
            button: Button::parse(&row.try_get::<String, _>("button")?)?,
            button_open: row.try_get::<String, _>("button_state")? == "open",
            state: parse_state(&row.try_get::<String, _>("approval_state")?)?,
            decided_on: row.try_get("decided_on")?,
            asker: row.try_get("asker")?,
            leaves_company: row.try_get("leaves_company")?,
            for_task: row.try_get("for_task")?,
        }))
    }

    async fn state_row(&self, id: ApprovalId) -> Result<Option<StateRow>, ApprovalError> {
        let row =
            sqlx::query("SELECT workspace_id, state, decided_on FROM approvals WHERE id = $1")
                .bind(id.0)
                .fetch_optional(&self.0)
                .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(StateRow {
            ids: ids(id.0, row.try_get("workspace_id")?),
            state: parse_state(&row.try_get::<String, _>("state")?)?,
            decided_on: row.try_get("decided_on")?,
        }))
    }

    async fn decide(
        &self,
        id: ApprovalId,
        state: ApprovalState,
        decided_by: &str,
        decided_on: &str,
        button: Button,
        approved_for: ApprovedFor,
    ) -> Result<bool, ApprovalError> {
        let now = millis(Timestamp::now())?;
        let mut tx = self.0.begin().await?;
        let won = sqlx::query(
            "UPDATE approvals SET state = $1, decided_by = $2, decided_on = $3, decided_at = $4, \
             approved_for = $5 WHERE id = $6 AND state = 'pending'",
        )
        .bind(state_text(state))
        .bind(decided_by)
        .bind(decided_on)
        .bind(now.0)
        .bind(approved_for.text())
        .bind(id.0)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if won == 0 {
            return Ok(false);
        }
        sqlx::query(
            "UPDATE approval_buttons SET state = 'used', used_at = $1 \
             WHERE approval_id = $2 AND button = $3",
        )
        .bind(now.0)
        .bind(id.0)
        .bind(button.text())
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE approval_buttons SET state = 'closed' WHERE approval_id = $1 AND button <> $2",
        )
        .bind(id.0)
        .bind(button.text())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn withdraw(&self, id: ApprovalId) -> Result<bool, ApprovalError> {
        let mut tx = self.0.begin().await?;
        let changed = sqlx::query(
            "UPDATE approvals SET state = 'expired', decided_at = $1 \
             WHERE id = $2 AND state = 'pending'",
        )
        .bind(millis(Timestamp::now())?.0)
        .bind(id.0)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if changed == 0 {
            return Ok(false);
        }
        sqlx::query("UPDATE approval_buttons SET state = 'closed' WHERE approval_id = $1")
            .bind(id.0)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    async fn expire(&self, asker: Asker) -> Result<Vec<Ids>, ApprovalError> {
        let (sql, asker_id) = match asker {
            Asker::Run(run_id) => (
                "UPDATE approvals SET state = 'expired', decided_at = $1 \
                 WHERE state = 'pending' AND asked_by_run_id = $2 RETURNING id, workspace_id",
                run_id.0,
            ),
            Asker::CrewRun(crew_run_id) => (
                "UPDATE approvals SET state = 'expired', decided_at = $1 \
                 WHERE state = 'pending' AND asked_by_crew_run_id = $2 RETURNING id, workspace_id",
                crew_run_id.0,
            ),
        };
        let mut tx = self.0.begin().await?;
        let rows = sqlx::query(sql)
            .bind(millis(Timestamp::now())?.0)
            .bind(asker_id)
            .fetch_all(&mut *tx)
            .await?;
        let mut expired = Vec::with_capacity(rows.len());
        for row in &rows {
            let ids = ids(row.try_get("id")?, row.try_get("workspace_id")?);
            sqlx::query("UPDATE approval_buttons SET state = 'closed' WHERE approval_id = $1")
                .bind(ids.approval.0)
                .execute(&mut *tx)
                .await?;
            expired.push(ids);
        }
        tx.commit().await?;
        Ok(expired)
    }

    async fn get(&self, id: ApprovalId) -> Result<Option<ApprovalRecord>, ApprovalError> {
        let row = sqlx::query(select_record!("WHERE id = $1"))
            .bind(id.0)
            .fetch_optional(&self.0)
            .await?;
        row.as_ref().map(record_from_row).transpose()
    }

    async fn list_pending(
        &self,
        workspace: Option<WorkspaceId>,
        cursor: Option<Cursor>,
    ) -> Result<ordin_types::Page<ApprovalRecord>, ApprovalError> {
        let after = match cursor {
            Some(cursor) => Some(
                cursor
                    .decode::<(Timestamp, ApprovalId)>()
                    .map_err(|_| ApprovalError::BadCursor)?,
            ),
            None => None,
        };
        // One fixed statement: a filter that is not given is a null parameter.
        let rows = sqlx::query(select_record!(
            "WHERE state = 'pending' AND ($1::uuid IS NULL OR workspace_id = $1) \
             AND ($2::timestamptz IS NULL OR (created_at, id) > ($2, $3::uuid)) \
             ORDER BY created_at ASC, id ASC LIMIT $4"
        ))
        .bind(workspace.map(|w| w.0))
        .bind(after.as_ref().map(|(at, _)| at.0))
        .bind(after.as_ref().map(|(_, id)| id.0))
        .bind((PAGE_SIZE + 1) as i64)
        .fetch_all(&self.0)
        .await?;
        let mut items = Vec::with_capacity(rows.len().min(PAGE_SIZE));
        let mut last_key: Option<(Timestamp, ApprovalId)> = None;
        for row in rows.iter().take(PAGE_SIZE) {
            last_key = Some((
                Timestamp(row.try_get("created_at")?),
                ApprovalId(row.try_get("id")?),
            ));
            items.push(record_from_row(row)?);
        }
        let next_cursor = if rows.len() > PAGE_SIZE {
            last_key.as_ref().map(Cursor::encode)
        } else {
            None
        };
        Ok(ordin_types::Page { items, next_cursor })
    }

    async fn prune(
        &self,
        cutoff: Timestamp,
        runs_in_progress: &[RunId],
    ) -> Result<u64, sqlx::Error> {
        let runs: Vec<Uuid> = runs_in_progress.iter().map(|run| run.0).collect();
        let result = sqlx::query(
            "DELETE FROM approvals WHERE state <> 'pending' AND decided_at < $1 \
             AND (asked_by_run_id IS NULL OR asked_by_run_id <> ALL($2))",
        )
        .bind(cutoff.0)
        .bind(runs)
        .execute(&self.0)
        .await?;
        Ok(result.rows_affected())
    }
}
