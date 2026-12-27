//! One register among several (RegisterService.md RGS-NR-2 and RGS-NR-9): the only way to reach one, and
//! giving the register of before its name and its workspaces.

use std::sync::Arc;

use ordin_types::domain::register::RegisterAt;
use ordin_types::time::Timestamp;
use ordin_types::{RegisterId, RegisterItemId, WorkspaceId};
use sqlx::SqliteConnection;
use unicode_normalization::UnicodeNormalization;

use crate::error::RegisterError;
use crate::service::{Inner, RegisterService};
use crate::store;

/// The most characters of a register's name.
const NAME_MAX: usize = 80;

/// What a request does with the register it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// It writes nothing.
    Read,
    /// It changes what the register holds.
    Change,
    /// It reads or changes how the register is set up: its extra fields, its team, its state and its file.
    SetUp,
}

/// One register. Its methods read and change nothing of another one.
// spec: ordin-desktop/components/RegisterService#RGS-NR-2
#[derive(Clone)]
pub struct Register {
    pub(crate) inner: Arc<Inner>,
    pub(crate) id: RegisterId,
    /// The workspace whose main register this is, when it was reached from one.
    workspace: Option<WorkspaceId>,
}

/// A name as it is kept, and the form in which two names are the same.
// spec: ordin-desktop/components/RegisterService#RGS-NR-1
fn name_of(raw: &str) -> Result<(String, String), RegisterError> {
    let name = raw.trim();
    if !(1..=NAME_MAX).contains(&name.chars().count()) {
        return Err(RegisterError::CoreFieldValue { at: "/name".into() });
    }
    let key = name.nfc().collect::<String>().to_lowercase();
    Ok((name.to_owned(), key.nfc().collect()))
}

impl RegisterService {
    pub(crate) fn one(&self, id: RegisterId, workspace: Option<WorkspaceId>) -> Register {
        Register {
            inner: self.inner.clone(),
            id,
            workspace,
        }
    }

    pub(crate) async fn ids(&self) -> Result<Vec<RegisterId>, RegisterError> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM register_registers ORDER BY id")
            .fetch_all(&self.inner.pool)
            .await?;
        ids.iter()
            .map(|id| RegisterId::parse(id).map_err(|_| RegisterError::Store))
            .collect()
    }

    /// The register a request is for, when the request may do with it what it needs.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-2
    pub async fn at(&self, at: RegisterAt, need: Need) -> Result<Register, RegisterError> {
        let (workspace, named) = match at {
            RegisterAt::Main { workspace_id } => (workspace_id, None),
            RegisterAt::Shown {
                workspace_id,
                register,
            } => (workspace_id, Some(register)),
            RegisterAt::Named { register } => {
                if !self.ids().await?.contains(&register) {
                    return Err(RegisterError::RegisterUnknown);
                }
                return match need {
                    Need::Change => Err(RegisterError::OtherRegister { at: None }),
                    Need::Read | Need::SetUp => Ok(self.one(register, None)),
                };
            }
        };
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT register_id, role FROM register_workspaces WHERE workspace_id = ?",
        )
        .bind(workspace.to_string())
        .fetch_all(&self.inner.pool)
        .await?;
        let role = |id: RegisterId| {
            let row = rows
                .iter()
                .find(|(register, _)| *register == id.to_string());
            row.map(|(_, role)| role.as_str())
        };
        match named {
            Some(id) if role(id) == Some("shown") => match need {
                Need::Read => Ok(self.one(id, None)),
                Need::Change | Need::SetUp => Err(RegisterError::OtherRegister { at: None }),
            },
            Some(id) if role(id).is_none() => Err(RegisterError::RegisterUnknown),
            _ => {
                let main = rows.iter().find(|(_, role)| role == "main");
                let (id, _) = main.ok_or(RegisterError::NoRegister)?;
                let id = RegisterId::parse(id).map_err(|_| RegisterError::Store)?;
                Ok(self.one(id, Some(workspace)))
            }
        }
    }

    /// The register of before, until it is given its workspaces. The Service API and the `register` tool
    /// reach it here while their requests do not say which register they are for.
    #[doc(hidden)]
    pub async fn adopted(&self) -> Result<Register, RegisterError> {
        let id: Option<String> =
            sqlx::query_scalar("SELECT id FROM register_registers WHERE adopt = 1")
                .fetch_optional(&self.inner.pool)
                .await?;
        let id = id.ok_or(RegisterError::NoRegister)?;
        let id = RegisterId::parse(&id).map_err(|_| RegisterError::Store)?;
        Ok(self.one(id, None))
    }

    /// Names the register of before and makes it the main one of each of `workspaces` that has none.
    /// Without such a register it does nothing, so it may be called at every start.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-9
    pub async fn adopt(
        &self,
        name: String,
        workspaces: Vec<WorkspaceId>,
    ) -> Result<(), RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let marked: Option<String> =
            sqlx::query_scalar("SELECT id FROM register_registers WHERE adopt = 1")
                .fetch_optional(&mut *tx)
                .await?;
        let Some(id) = marked else { return Ok(()) };
        let (name, key) = name_of(&name)?;
        let taken: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM register_registers WHERE name_key = ? AND id != ?",
        )
        .bind(&key)
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
        if taken > 0 {
            return Err(RegisterError::RegisterName);
        }
        sqlx::query("UPDATE register_registers SET name = ?, name_key = ?, adopt = 0 WHERE id = ?")
            .bind(&name)
            .bind(&key)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        for workspace in workspaces {
            sqlx::query(
                "INSERT INTO register_workspaces (workspace_id, register_id, role) SELECT ?1, ?2, 'main' \
                 WHERE NOT EXISTS (SELECT 1 FROM register_workspaces WHERE workspace_id = ?1 AND role = 'main') \
                 ON CONFLICT(workspace_id, register_id) DO UPDATE SET role = 'main', position = 0",
            )
            .bind(workspace.to_string())
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

impl Register {
    pub fn id(&self) -> RegisterId {
        self.id
    }

    pub(crate) fn now(&self) -> Timestamp {
        self.inner.now()
    }

    pub(crate) fn today(&self) -> chrono::NaiveDate {
        self.now().0.date_naive()
    }

    /// Refuses a change that names an item this register does not hold and one shown beside it does.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-2
    pub(crate) async fn held_elsewhere(
        &self,
        conn: &mut SqliteConnection,
        named: &[(String, RegisterItemId)],
    ) -> Result<(), RegisterError> {
        let (Some(workspace), false) = (self.workspace, named.is_empty()) else {
            return Ok(());
        };
        let ids: Vec<RegisterItemId> = named.iter().map(|(_, id)| *id).collect();
        let found: Option<String> = sqlx::query_scalar(
            "SELECT n.value FROM register_workspaces w, json_each(?1) n WHERE w.workspace_id = ?2 AND w.role = 'shown' \
             AND NOT EXISTS (SELECT 1 FROM register_items i WHERE i.register_id = ?3 AND i.id = n.value AND i.state != 'removed') \
             AND NOT EXISTS (SELECT 1 FROM register_planning p WHERE p.register_id = ?3 AND p.id = n.value AND p.state != 'removed') \
             AND (EXISTS (SELECT 1 FROM register_items i WHERE i.register_id = w.register_id AND i.id = n.value \
                          AND i.state NOT IN ('deleted','removed')) \
               OR EXISTS (SELECT 1 FROM register_planning p WHERE p.register_id = w.register_id AND p.id = n.value \
                          AND p.state NOT IN ('deleted','removed'))) \
             ORDER BY n.key LIMIT 1",
        )
        .bind(serde_json::to_string(&ids)?)
        .bind(workspace.to_string())
        .bind(self.id.to_string())
        .fetch_optional(conn)
        .await?;
        let Some(found) = found else { return Ok(()) };
        let at = named.iter().find(|(_, id)| id.to_string() == found);
        Err(RegisterError::OtherRegister {
            at: at.map(|(at, _)| at.clone()),
        })
    }
}
