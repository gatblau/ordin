//! TW-RG-3 and TW-RG-5: a team workspace names the register its team uses, in a file of its own in the
//! team folder. Only the address travels; what the register holds is the Register Service's.

use ordin_types::domain::register::FolderPlace;
use ordin_types::domain::TeamAccess;
use ordin_types::time::Timestamp;
use ordin_types::WorkspaceId;

use crate::error::TeamError;
use crate::files::{self, REGISTER_FILE};
use crate::model::{TeamKnowledgeStatus, TeamRegister};
use crate::service::{TeamKnowledgeService, Tip};
use crate::store::{self, Binding};
use crate::sync::Plan;

/// TW-SY-30 item 2, for the register: the `subject` of a replaced change.
const SUBJECT: &str = "architecture register";

/// When and with which approval a register is kept in step.
#[derive(Debug, Clone, Copy)]
pub struct RegisterSync {
    pub standing: Option<ordin_types::ApprovalId>,
    /// The person may change the team's folder and has not approved syncing.
    pub waits_for_approval: bool,
    pub timing: crate::team_sync::SyncTiming,
}

/// The row of a workspace: what is chosen here, what the team folder had last, and what was declined.
#[derive(Debug, Default)]
pub(crate) struct RegisterRow {
    pub register: Option<TeamRegister>,
    pub synced: Option<TeamRegister>,
    pub declined: Option<FolderPlace>,
}

fn read<T: serde::de::DeserializeOwned>(raw: Option<String>) -> Option<T> {
    raw.and_then(|raw| serde_json::from_str(&raw).ok())
}

impl TeamKnowledgeService {
    pub(crate) async fn register_row(&self, ws: WorkspaceId) -> Result<RegisterRow, TeamError> {
        type Raw = (Option<String>, Option<String>, Option<String>);
        let row: Option<Raw> = sqlx::query_as(
            "SELECT register, synced, declined_place FROM team_workspace_registers WHERE workspace_id = ?1",
        )
        .bind(ws.to_string())
        .fetch_optional(self.pool()?)
        .await?;
        let (register, synced, declined) = row.unwrap_or_default();
        Ok(RegisterRow {
            register: read(register),
            synced: read(synced),
            declined: read(declined),
        })
    }

    /// The register named here, unless another was named since `before` was read.
    async fn take_register(
        &self,
        ws: WorkspaceId,
        before: Option<&TeamRegister>,
        now: Option<&TeamRegister>,
    ) -> Result<(), TeamError> {
        sqlx::query(
            "INSERT INTO team_workspace_registers (workspace_id, register) VALUES (?1, ?2) \
             ON CONFLICT (workspace_id) DO UPDATE SET register = excluded.register WHERE register IS ?3",
        )
        .bind(ws.to_string())
        .bind(now.map(store::json))
        .bind(before.map(store::json))
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    async fn put_register_synced(
        &self,
        ws: WorkspaceId,
        synced: Option<&TeamRegister>,
    ) -> Result<(), TeamError> {
        sqlx::query(
            "INSERT INTO team_workspace_registers (workspace_id, synced) VALUES (?1, ?2) \
             ON CONFLICT (workspace_id) DO UPDATE SET synced = excluded.synced",
        )
        .bind(ws.to_string())
        .bind(synced.map(store::json))
        .execute(self.pool()?)
        .await?;
        Ok(())
    }

    /// Names the register the team of a workspace uses, or none; the next share sends it.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
    pub async fn set_team_register(
        &self,
        ws: WorkspaceId,
        register: Option<(FolderPlace, String)>,
    ) -> Result<(), TeamError> {
        let pool = self.pool()?;
        let in_team = self.team_row(ws).await?.is_some_and(|r| r.state == "team");
        let binding = store::binding(pool, ws).await?.filter(|_| in_team);
        let binding = binding.ok_or_else(|| TeamError::permanent("TEAM_WS_NOT_TEAM"))?;
        if binding.access != TeamAccess::ReadWrite {
            return Err(TeamError::permanent("TEAM_READ_ONLY"));
        }
        let before = self.register_row(ws).await?.register;
        let same = match (&before, &register) {
            (Some(b), Some((place, name))) => b.place == *place && b.name == *name,
            (None, None) => true,
            _ => false,
        };
        if same {
            return Ok(());
        }
        let named = match register {
            Some((place, name)) => Some(TeamRegister {
                place,
                name,
                changed_by: self.login(&binding.host).await?,
                changed_at: Timestamp::now(),
            }),
            None => None,
        };
        self.take_register(ws, before.as_ref(), named.as_ref())
            .await?;
        tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), "team.register_named");
        self.mark_change(ws).await;
        self.changed(ws).await;
        Ok(())
    }

    /// How the register of a team workspace is kept in step: `None` while syncing is paused. Without an
    /// approval in it, changes are only got.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-8
    pub async fn register_sync(&self, ws: WorkspaceId) -> Result<Option<RegisterSync>, TeamError> {
        let Some(row) = self.synced_team(ws).await?.filter(|row| !row.paused) else {
            return Ok(None);
        };
        let Some(binding) = store::binding(self.pool()?, ws).await? else {
            return Ok(None);
        };
        let writes = binding.access == TeamAccess::ReadWrite;
        Ok(Some(RegisterSync {
            standing: row.approval.filter(|_| writes),
            waits_for_approval: writes && row.approval.is_none(),
            timing: self.timing(),
        }))
    }

    /// The register the workspace names is not offered again; another place is.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-5
    pub async fn decline_register(
        &self,
        ws: WorkspaceId,
    ) -> Result<TeamKnowledgeStatus, TeamError> {
        if self.team_row(ws).await?.is_none() {
            return Err(TeamError::permanent("TEAM_WS_NOT_TEAM"));
        }
        if let Some(register) = self.register_row(ws).await?.register {
            sqlx::query(
                "UPDATE team_workspace_registers SET declined_place = ?2 WHERE workspace_id = ?1",
            )
            .bind(ws.to_string())
            .bind(store::json(&register.place))
            .execute(self.pool()?)
            .await?;
            tracing::info!(target: "ordin::team_knowledge", workspace_id = ws.to_string().as_str(), "team.register_declined");
            self.changed(ws).await;
        }
        self.status(ws).await
    }

    /// The register a team folder names: `Ok(None)` when it names none, `Err` when its file cannot be
    /// read, which is logged and stops nothing.
    pub(crate) async fn register_at(
        &self,
        ws: Option<WorkspaceId>,
        copy: std::path::PathBuf,
        tip: &Tip,
    ) -> Result<Result<Option<TeamRegister>, Option<u8>>, TeamError> {
        let Some(oid) = tip.files.get(REGISTER_FILE) else {
            return Ok(Ok(None));
        };
        let wanted = vec![(
            REGISTER_FILE.to_owned(),
            *oid,
            files::REGISTER_FILE_MAX_BYTES as u64,
        )];
        let bytes = self.read_blobs(copy, wanted).await?.remove(REGISTER_FILE);
        let read = match bytes.flatten() {
            Some(bytes) => files::parse_register(&bytes),
            None => Err(None),
        };
        if read.is_err() {
            let ws = ws.map(|ws| ws.to_string()).unwrap_or_default();
            tracing::warn!(target: "ordin::team_knowledge", workspace_id = ws.as_str(), "team.register_not_read");
        }
        Ok(read.map(Some))
    }

    /// The register's file of a share: written, or removed, when the choice here is not yet the team's.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
    pub(crate) async fn plan_register(
        &self,
        ws: WorkspaceId,
        tip: &Tip,
        plan: &mut Plan,
    ) -> Result<(), TeamError> {
        let row = self.register_row(ws).await?;
        if row.register == row.synced {
            return Ok(());
        }
        let theirs = self.register_at(Some(ws), self.clone_path(ws), tip).await?;
        let write = match &theirs {
            // A colleague's newer choice is taken by a get first.
            Ok(theirs) => *theirs == row.synced && *theirs != row.register,
            // A file nobody can read is replaced; one of a newer Ordin is left as it is.
            Err(newer) => newer.is_none() && row.register.is_some(),
        };
        if write {
            let file = row.register.as_ref().map(files::render_register);
            plan.changes.insert(REGISTER_FILE.to_owned(), file);
            plan.register = true;
        }
        Ok(())
    }

    /// The choice that was sent is the team's now.
    pub(super) async fn register_sent(
        &self,
        ws: WorkspaceId,
        bytes: Option<&[u8]>,
    ) -> Result<(), TeamError> {
        let sent = bytes.and_then(|b| files::parse_register(b).ok());
        self.put_register_synced(ws, sent.as_ref()).await
    }

    /// What the team folder names is taken in. When both sides changed, the choice here is kept and
    /// shared next, and the colleague's is recorded as replaced.
    // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
    pub(super) async fn get_register(
        &self,
        ws: WorkspaceId,
        b: &Binding,
        tip: &Tip,
    ) -> Result<(), TeamError> {
        let theirs = self.register_at(Some(ws), self.clone_path(ws), tip).await?;
        let Ok(theirs) = theirs else { return Ok(()) };
        let row = self.register_row(ws).await?;
        if theirs == row.synced {
            return Ok(());
        }
        let choice =
            |r: &Option<TeamRegister>| r.as_ref().map(|r| (r.place.clone(), r.name.clone()));
        if row.register == row.synced || choice(&row.register) == choice(&theirs) {
            self.take_register(ws, row.register.as_ref(), theirs.as_ref())
                .await?;
        } else if theirs.is_some() {
            self.record_replaced(ws, b, tip, REGISTER_FILE, "register_changed", SUBJECT)
                .await?;
        }
        self.put_register_synced(ws, theirs.as_ref()).await
    }
}
