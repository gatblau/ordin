//! Which optional functions a workspace shows (WorkspaceService.md WS-FN-1 to WS-FN-4). The choice is
//! the person's and stays in this computer's store; it gives no access.

use ordin_types::time::Timestamp;
use ordin_types::WorkspaceId;
use serde::{Deserialize, Serialize};

use crate::error::WorkspaceError;
use crate::log;
use crate::service::WorkspaceService;
use crate::store;

/// A function a person shows or hides for each workspace, in the order they are listed.
// spec: ordin-desktop/components/WorkspaceService#WS-FN-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceFunction {
    Agents,
    Architecture,
    Dashboards,
    Minutes,
    Email,
    Telegram,
    Slack,
    Knowledge,
}

impl WorkspaceFunction {
    pub const ALL: [WorkspaceFunction; 8] = [
        WorkspaceFunction::Agents,
        WorkspaceFunction::Architecture,
        WorkspaceFunction::Dashboards,
        WorkspaceFunction::Minutes,
        WorkspaceFunction::Email,
        WorkspaceFunction::Telegram,
        WorkspaceFunction::Slack,
        WorkspaceFunction::Knowledge,
    ];

    /// The word stored and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            WorkspaceFunction::Agents => "agents",
            WorkspaceFunction::Architecture => "architecture",
            WorkspaceFunction::Dashboards => "dashboards",
            WorkspaceFunction::Minutes => "minutes",
            WorkspaceFunction::Email => "email",
            WorkspaceFunction::Telegram => "telegram",
            WorkspaceFunction::Slack => "slack",
            WorkspaceFunction::Knowledge => "knowledge",
        }
    }

    /// Whether a workspace shows it until the person hides it.
    // spec: ordin-desktop/components/WorkspaceService#WS-FN-5
    pub fn starts_shown(self) -> bool {
        matches!(
            self,
            WorkspaceFunction::Agents
                | WorkspaceFunction::Dashboards
                | WorkspaceFunction::Knowledge
        )
    }
}

const SET: &str = "INSERT INTO workspace_functions (workspace_id, function, shown, changed_at) \
     VALUES (?1, ?2, ?3, ?4) \
     ON CONFLICT (workspace_id, function) DO UPDATE SET shown = excluded.shown, \
     changed_at = excluded.changed_at";

const FIRST: &str =
    "INSERT OR IGNORE INTO workspace_functions (workspace_id, function, shown, changed_at) \
     VALUES (?1, ?2, ?3, ?4)";

impl WorkspaceService {
    /// The functions the workspace shows. No row is off, so a new workspace shows only those that start shown;
    /// one that still waits for its first value shows all but those the person has switched off.
    // spec: ordin-desktop/components/WorkspaceService#WS-FN-2
    // spec: ordin-desktop/components/WorkspaceService#WS-FN-3
    // spec: ordin-desktop/components/OrdinDesktop#DSK-FN-1
    pub async fn functions(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<Vec<WorkspaceFunction>, WorkspaceError> {
        self.workspace(workspace_id).await?;
        let id = workspace_id.to_string();
        let mut tx = self.pool.begin().await?;
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT function, shown FROM workspace_functions WHERE workspace_id = ?1",
        )
        .bind(&id)
        .fetch_all(&mut *tx)
        .await?;
        let undecided: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM workspace_functions_undecided WHERE workspace_id = ?1)",
        )
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(WorkspaceFunction::ALL
            .into_iter()
            .filter(|f| {
                rows.iter()
                    .find(|(name, _)| name == f.as_str())
                    .map_or(undecided || f.starts_shown(), |(_, shown)| *shown == 1)
            })
            .collect())
    }

    /// Shows or hides one function. The value it already has is not written and not told.
    // spec: ordin-desktop/components/WorkspaceService#WS-FN-2
    pub async fn set_function(
        &self,
        workspace_id: WorkspaceId,
        function: WorkspaceFunction,
        on: bool,
    ) -> Result<(), WorkspaceError> {
        self.ensure_active(workspace_id).await?;
        if self.functions(workspace_id).await?.contains(&function) == on {
            return Ok(());
        }
        sqlx::query(SET)
            .bind(workspace_id.to_string())
            .bind(function.as_str())
            .bind(i64::from(on))
            .bind(Timestamp::now().to_wire())
            .execute(&self.pool)
            .await?;
        log::function_set(workspace_id, function.as_str(), on);
        self.changed(workspace_id).await;
        Ok(())
    }

    /// The workspaces that existed before a function could be hidden and have no first value yet.
    // spec: ordin-desktop/components/WorkspaceService#WS-FN-4
    pub async fn undecided_functions(&self) -> Result<Vec<WorkspaceId>, WorkspaceError> {
        let rows = sqlx::query(
            "SELECT workspace_id FROM workspace_functions_undecided ORDER BY workspace_id",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| store::id_of(r, "workspace_id"))
            .collect()
    }

    /// Stores the first value of every function that does not start shown and takes the workspace off the undecided list, in one
    /// transaction. What the person chose meanwhile stays, and so does a workspace that is not on the list.
    // spec: ordin-desktop/components/WorkspaceService#WS-FN-4
    pub async fn decide_functions(
        &self,
        workspace_id: WorkspaceId,
        shown: &[WorkspaceFunction],
    ) -> Result<(), WorkspaceError> {
        let id = workspace_id.to_string();
        let now = Timestamp::now().to_wire();
        let mut tx = self.pool.begin().await?;
        let listed =
            sqlx::query("DELETE FROM workspace_functions_undecided WHERE workspace_id = ?1")
                .bind(&id)
                .execute(&mut *tx)
                .await?
                .rows_affected();
        if listed == 0 {
            return Ok(());
        }
        for function in WorkspaceFunction::ALL
            .into_iter()
            .filter(|f| !f.starts_shown())
        {
            sqlx::query(FIRST)
                .bind(&id)
                .bind(function.as_str())
                .bind(i64::from(shown.contains(&function)))
                .bind(&now)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
