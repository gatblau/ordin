//! Whether workflows may commit to their own branch in a workspace's linked repositories
//! (WorkspaceService.md, amendment 2026-12-06, WS-CC-1 to WS-CC-6). One switch per linked repository,
//! off unless stored on, kept in this computer's store only.

use ordin_types::domain::places::{SourceLinkKind, WorkspaceState};
use ordin_types::time::Timestamp;
use ordin_types::{PlaceId, WorkspaceId};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use crate::error::WorkspaceError;
use crate::log;
use crate::service::WorkspaceService;
use crate::store;

/// One linked repository's switch (2C W-CG-6).
// spec: ordin-desktop/components/WorkspaceService#WS-CC-1
// spec: ordin-desktop/phase-2c-shared-types-wire#W-CG-6
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RepositoryCodeSetting {
    pub workspace_id: WorkspaceId,
    /// The `place_id` of a `git_repository_folder` link of the workspace.
    pub place_id: PlaceId,
    /// "Workflows may commit to their own branch in [repository]" (UX-A95).
    pub workflows_may_commit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_at: Option<Timestamp>,
}

/// WS-CC-7 item 1: one linked repository folder named by its remote address, for the team.
// spec: ordin-desktop/components/WorkspaceService#WS-CC-7
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamRepository {
    pub source_link_id: ordin_types::SourceLinkId,
    pub place_id: PlaceId,
    pub host_name: String,
    /// `owner/name`, without `.git`.
    pub repository: String,
    pub branch: String,
    pub display_name: String,
}

impl WorkspaceService {
    /// WS-CC-7 item 1.
    // spec: ordin-desktop/components/WorkspaceService#WS-CC-7
    pub async fn team_repositories(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<Vec<TeamRepository>, WorkspaceError> {
        self.workspace(workspace_id).await?;
        let mut out = Vec::new();
        for link in self.links_of(workspace_id).await? {
            if link.kind != SourceLinkKind::GitRepositoryFolder
                || link.state != ordin_types::domain::places::SourceLinkState::Active
            {
                continue;
            }
            let Some(place_id) = link.place_id else {
                continue;
            };
            let Ok(place) = self.files.place(place_id).await else {
                continue;
            };
            let root = std::path::PathBuf::from(&place.path);
            let found = tokio::task::spawn_blocking(move || crate::repos::team_address(&root))
                .await
                .ok()
                .flatten();
            let Some((host_name, repository, branch)) = found else {
                log::repository_remote_unknown(link.id);
                continue;
            };
            out.push(TeamRepository {
                source_link_id: link.id,
                place_id,
                host_name,
                repository,
                branch,
                display_name: link.display_name.clone(),
            });
        }
        Ok(out)
    }

    /// One entry per `git_repository_folder` link with a place, in the links' order, from the table
    /// or off.
    // spec: ordin-desktop/components/WorkspaceService#WS-CC-3
    pub async fn code_settings(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<Vec<RepositoryCodeSetting>, WorkspaceError> {
        self.workspace(workspace_id).await?;
        let links = self.links_of(workspace_id).await?;
        let mut out = Vec::new();
        for link in links {
            if link.kind != SourceLinkKind::GitRepositoryFolder {
                continue;
            }
            let Some(place_id) = link.place_id else {
                continue;
            };
            let stored = self.stored_setting(workspace_id, place_id).await?;
            out.push(stored.unwrap_or(RepositoryCodeSetting {
                workspace_id,
                place_id,
                workflows_may_commit: false,
                changed_at: None,
            }));
        }
        Ok(out)
    }

    /// True only for an active workspace, a place that is one of its repository links, and a row
    /// that is on; a store error is `WS_DATASTORE_UNAVAILABLE`, every other case `Ok(false)`.
    // spec: ordin-desktop/components/WorkspaceService#WS-CC-3
    pub async fn workflow_commit_allowed(
        &self,
        workspace_id: WorkspaceId,
        place_id: PlaceId,
    ) -> Result<bool, WorkspaceError> {
        let workspace = match self.workspace(workspace_id).await {
            Ok(workspace) => workspace,
            Err(WorkspaceError::DatastoreUnavailable) => {
                return Err(WorkspaceError::DatastoreUnavailable)
            }
            Err(_) => return Ok(false),
        };
        if workspace.state != WorkspaceState::Active {
            return Ok(false);
        }
        let links = self.links_of(workspace_id).await?;
        let linked = links.iter().any(|link| {
            link.kind == SourceLinkKind::GitRepositoryFolder && link.place_id == Some(place_id)
        });
        if !linked {
            return Ok(false);
        }
        Ok(self
            .stored_setting(workspace_id, place_id)
            .await?
            .is_some_and(|setting| setting.workflows_may_commit))
    }

    /// Turns the switch on (only with `confirmed`) or off, and tells the screens.
    // spec: ordin-desktop/components/WorkspaceService#WS-CC-4
    // spec: ordin-desktop/components/WorkspaceService#WS-CC-6
    pub async fn set_workflow_commit(
        &self,
        workspace_id: WorkspaceId,
        place_id: PlaceId,
        on: bool,
        confirmed: bool,
    ) -> Result<RepositoryCodeSetting, WorkspaceError> {
        self.ensure_active(workspace_id).await?;
        let links = self.links_of(workspace_id).await?;
        let link = links
            .iter()
            .find(|link| link.place_id == Some(place_id))
            .ok_or(WorkspaceError::LinkNotFound)?;
        if link.kind != SourceLinkKind::GitRepositoryFolder {
            return Err(WorkspaceError::NotARepository);
        }
        if on && !confirmed {
            return Err(WorkspaceError::CommitNotConfirmed);
        }
        let now = Timestamp::now();
        sqlx::query(
            "INSERT INTO workspace_code_settings (workspace_id, place_id, workflows_may_commit, changed_at) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (workspace_id, place_id) DO UPDATE SET \
             workflows_may_commit = excluded.workflows_may_commit, changed_at = excluded.changed_at",
        )
        .bind(workspace_id.to_string())
        .bind(place_id.to_string())
        .bind(i64::from(on))
        .bind(now.to_wire())
        .execute(&self.pool)
        .await?;
        log::workflow_commit_set(workspace_id, place_id, on);
        self.changed(workspace_id).await;
        Ok(RepositoryCodeSetting {
            workspace_id,
            place_id,
            workflows_may_commit: on,
            changed_at: Some(now),
        })
    }

    async fn stored_setting(
        &self,
        workspace_id: WorkspaceId,
        place_id: PlaceId,
    ) -> Result<Option<RepositoryCodeSetting>, WorkspaceError> {
        let row = sqlx::query(
            "SELECT workflows_may_commit, changed_at FROM workspace_code_settings \
             WHERE workspace_id = ?1 AND place_id = ?2",
        )
        .bind(workspace_id.to_string())
        .bind(place_id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        row.map(|row| {
            let on: i64 = row.try_get("workflows_may_commit")?;
            let changed: String = row.try_get("changed_at")?;
            Ok(RepositoryCodeSetting {
                workspace_id,
                place_id,
                workflows_may_commit: on == 1,
                changed_at: Some(store::parse_ts(&changed)?),
            })
        })
        .transpose()
    }
}
