//! A workspace's principles, boundaries and autonomy switch (WorkspaceService.md, amendment
//! 2026-02-26, WS-PR-1 to WS-PR-7; ADR-128). The switch is kept in this computer's store only; in a
//! team workspace the two lists are shared by the Team Knowledge Service (WS-PR-8).

use ordin_types::time::Timestamp;
use ordin_types::WorkspaceId;
use sqlx::Row;

use crate::error::WorkspaceError;
use crate::log;
use crate::service::WorkspaceService;
use crate::store;
use crate::types::WorkspacePrinciples;

/// At most this many principles, and as many boundaries (WS-PR-1).
const MAX_ITEMS: usize = 20;
/// Each text is 1–300 characters (Unicode scalar values) after trimming (WS-PR-1).
const MAX_CHARS: usize = 300;

/// The trimmed lists, or `WS_PRINCIPLES_INVALID` when a text is empty or too long or a list too long.
// spec: ordin-desktop/components/WorkspaceService#WS-PR-4
fn checked(list: Vec<String>) -> Result<Vec<String>, WorkspaceError> {
    if list.len() > MAX_ITEMS {
        return Err(WorkspaceError::PrinciplesInvalid);
    }
    list.into_iter()
        .map(|text| {
            let text = text.trim().to_owned();
            let chars = text.chars().count();
            if chars == 0 || chars > MAX_CHARS {
                Err(WorkspaceError::PrinciplesInvalid)
            } else {
                Ok(text)
            }
        })
        .collect()
}

impl WorkspaceService {
    /// Both lists in the person's order and the switch, read in one transaction. Any state may be
    /// read; an unknown workspace is `WS_NOT_FOUND`. No rows read as empty lists and on.
    // spec: ordin-desktop/components/WorkspaceService#WS-PR-3
    // spec: ordin-desktop/components/WorkspaceService#WS-DR-1
    pub async fn principles(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<WorkspacePrinciples, WorkspaceError> {
        self.workspace(workspace_id).await?;
        let mut tx = self.pool.begin().await?;
        let rows = sqlx::query(
            "SELECT kind, text FROM workspace_principles WHERE workspace_id = ?1 \
             ORDER BY kind, position",
        )
        .bind(workspace_id.to_string())
        .fetch_all(&mut *tx)
        .await?;
        let switch = sqlx::query(
            "SELECT autonomy_on, changed_at FROM workspace_autonomy WHERE workspace_id = ?1",
        )
        .bind(workspace_id.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        let mut principles = Vec::new();
        let mut boundaries = Vec::new();
        for row in rows {
            let kind: String = row.try_get("kind")?;
            let text: String = row.try_get("text")?;
            if kind == "principle" {
                principles.push(text);
            } else {
                boundaries.push(text);
            }
        }
        let (autonomy_on, changed_at) = match switch {
            Some(row) => {
                let on: i64 = row.try_get("autonomy_on")?;
                let changed: String = row.try_get("changed_at")?;
                (on == 1, Some(store::parse_ts(&changed)?))
            }
            None => (true, None),
        };
        Ok(WorkspacePrinciples {
            workspace_id,
            principles,
            boundaries,
            autonomy_on,
            changed_at,
        })
    }

    /// Replaces both lists in the order given; the switch is left as it is, even with no principle
    /// left. The workspace must be active. The screens are told, as `rename` does.
    // spec: ordin-desktop/components/WorkspaceService#WS-PR-4
    // spec: ordin-desktop/components/WorkspaceService#WS-DR-2
    pub async fn set_principles(
        &self,
        workspace_id: WorkspaceId,
        principles: Vec<String>,
        boundaries: Vec<String>,
    ) -> Result<WorkspacePrinciples, WorkspaceError> {
        self.store_principles(workspace_id, principles, boundaries, false)
            .await
    }

    /// WS-PR-8: the team's lists replace this computer's, with WS-PR-4's checks; the switch is never
    /// touched. Offered to the Team Knowledge Service only, never to a command.
    // spec: ordin-desktop/components/WorkspaceService#WS-PR-8
    pub async fn set_shared_principles(
        &self,
        workspace_id: WorkspaceId,
        principles: Vec<String>,
        boundaries: Vec<String>,
    ) -> Result<WorkspacePrinciples, WorkspaceError> {
        self.store_principles(workspace_id, principles, boundaries, true)
            .await
    }

    async fn store_principles(
        &self,
        workspace_id: WorkspaceId,
        principles: Vec<String>,
        boundaries: Vec<String>,
        from_team: bool,
    ) -> Result<WorkspacePrinciples, WorkspaceError> {
        let principles = checked(principles)?;
        let boundaries = checked(boundaries)?;
        self.ensure_active(workspace_id).await?;
        let now = Timestamp::now();
        let id = workspace_id.to_string();
        let mut tx = self.pool.begin().await?;
        sqlx::query("DELETE FROM workspace_principles WHERE workspace_id = ?1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        for (kind, list) in [("principle", &principles), ("boundary", &boundaries)] {
            for (i, text) in list.iter().enumerate() {
                sqlx::query(
                    "INSERT INTO workspace_principles (workspace_id, kind, position, text) \
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .bind(&id)
                .bind(kind)
                .bind(i64::try_from(i + 1).unwrap_or(i64::MAX))
                .bind(text)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        if from_team {
            log::principles_taken_from_team(workspace_id, principles.len(), boundaries.len());
        } else {
            log::principles_saved(workspace_id, principles.len(), boundaries.len());
        }
        self.changed(workspace_id).await;
        let mut stored = self.principles(workspace_id).await?;
        // SPEC-GAP-49: WS-PR-4 says `changed_at` is now, but stores it only in `workspace_autonomy`,
        // whose row `set_principles` never writes (WS-DR-2); the value returned carries now, and a
        // later read carries the switch's own time (or `None` when it was never written).
        stored.changed_at = Some(now);
        Ok(stored)
    }

    /// Turns the workspace's switch on or off. On is accepted with no principle stored: Ordin's
    /// guidelines then apply.
    // spec: ordin-desktop/components/WorkspaceService#WS-PR-5
    // spec: ordin-desktop/components/WorkspaceService#WS-DR-2
    pub async fn set_autonomy(
        &self,
        workspace_id: WorkspaceId,
        on: bool,
    ) -> Result<WorkspacePrinciples, WorkspaceError> {
        self.ensure_active(workspace_id).await?;
        sqlx::query(
            "INSERT INTO workspace_autonomy (workspace_id, autonomy_on, changed_at) \
             VALUES (?1, ?2, ?3) \
             ON CONFLICT (workspace_id) DO UPDATE SET autonomy_on = excluded.autonomy_on, \
             changed_at = excluded.changed_at",
        )
        .bind(workspace_id.to_string())
        .bind(i64::from(on))
        .bind(Timestamp::now().to_wire())
        .execute(&self.pool)
        .await?;
        log::autonomy_set(workspace_id, on);
        self.principles(workspace_id).await
    }
}
