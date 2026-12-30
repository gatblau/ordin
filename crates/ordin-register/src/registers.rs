//! The registers of one computer and the one each workspace uses (RegisterService.md RGS-NR-1, RGS-NR-4,
//! RGS-NR-9 and RGS-OR-1 to RGS-OR-3): making, naming, choosing and deleting them, and the only way to reach one.

use std::collections::HashMap;
use std::sync::Arc;

use ordin_types::domain::register::RegisterAt;
use ordin_types::time::Timestamp;
use ordin_types::{ApprovalId, BackendId, RegisterId, TeamId, WorkspaceId};
use serde_json::json;
use sqlx::{AssertSqlSafe, SqliteConnection};
use unicode_normalization::UnicodeNormalization;

use crate::error::RegisterError;
use crate::folder::label;
use crate::model::{RegisterContents, RegisterName, RegisterSummary, WorkspaceRegisters};
use crate::service::{lock, Inner, RegisterService};
use crate::shared::take_back;
use crate::store;

/// The most characters of a register's name.
pub(crate) const NAME_MAX: usize = 80;
/// The most registers on one computer.
const REGISTERS_MAX: i64 = 50;
/// The tables whose rows go with their register, those that name others first. The record of the publish
/// cards stays.
// spec: ordin-desktop/components/RegisterService#RGS-NR-4
const OWNED: [&str; 14] = [
    "register_sends",
    "register_left_out",
    "register_shared_states",
    "register_shared",
    "register_folders",
    "register_planning_conflicts",
    "register_planning_versions",
    "register_planning",
    "register_proposed_deletions",
    "register_conflicts",
    "register_links",
    "register_versions",
    "register_items",
    "register_workspaces",
];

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
}

/// What the first register of a workspace is called. The program answers it, since this crate knows
/// neither workspaces nor teams.
#[async_trait::async_trait]
pub trait FirstRegisterName: Send + Sync {
    /// `None` when none is to be made: the workspace is not known, or its team offers a register.
    async fn first_register_name(&self, workspace_id: WorkspaceId) -> Option<String>;
}

/// A name as it is kept, and the form in which two names are the same.
// spec: ordin-desktop/components/RegisterService#RGS-NR-1
pub(crate) fn name_of(raw: &str) -> Result<(String, String), RegisterError> {
    let name = raw.trim();
    if !(1..=NAME_MAX).contains(&name.chars().count()) {
        return Err(RegisterError::CoreFieldValue { at: "/name".into() });
    }
    let key = name.nfc().collect::<String>().to_lowercase();
    Ok((name.to_owned(), key.nfc().collect()))
}

fn parsed(id: &str) -> Result<RegisterId, RegisterError> {
    RegisterId::parse(id).map_err(|_| RegisterError::Store)
}

async fn known(conn: &mut SqliteConnection, id: RegisterId) -> Result<bool, RegisterError> {
    let found: Option<i64> = sqlx::query_scalar("SELECT 1 FROM register_registers WHERE id = ?")
        .bind(id.to_string())
        .fetch_optional(conn)
        .await?;
    Ok(found.is_some())
}

async fn name_taken(
    conn: &mut SqliteConnection,
    key: &str,
    except: Option<RegisterId>,
) -> Result<bool, RegisterError> {
    let found: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM register_registers WHERE name_key = ? AND id IS NOT ?")
            .bind(key)
            .bind(except.map(|id| id.to_string()))
            .fetch_optional(conn)
            .await?;
    Ok(found.is_some())
}

/// The register of a workspace.
async fn choice_of(
    conn: &mut SqliteConnection,
    workspace_id: WorkspaceId,
) -> Result<WorkspaceRegisters, RegisterError> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT r.id, r.name FROM register_workspaces w JOIN register_registers r ON r.id = w.register_id \
         WHERE w.workspace_id = ? AND w.role = 'main'",
    )
    .bind(workspace_id.to_string())
    .fetch_optional(conn)
    .await?;
    let main = row.map(|(id, name)| parsed(&id).map(|id| RegisterName { id, name }));
    Ok(WorkspaceRegisters {
        main: main.transpose()?,
    })
}

/// Stores the register a workspace uses in place of the one it used.
async fn store_choice(
    conn: &mut SqliteConnection,
    workspace_id: WorkspaceId,
    main: RegisterId,
) -> Result<(), RegisterError> {
    sqlx::query("DELETE FROM register_workspaces WHERE workspace_id = ?")
        .bind(workspace_id.to_string())
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO register_workspaces (workspace_id, register_id, role) VALUES (?,?,'main')",
    )
    .bind(workspace_id.to_string())
    .bind(main.to_string())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The registers by name, or the one of `only`.
async fn summaries(
    conn: &mut SqliteConnection,
    only: Option<RegisterId>,
) -> Result<Vec<RegisterSummary>, RegisterError> {
    type Row = (
        String,
        String,
        Option<String>,
        Option<String>,
        u32,
        Option<String>,
        Option<String>,
    );
    let only = only.map(|id| id.to_string());
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT r.id, r.name, r.backend_id, r.team_id, (SELECT count(*) FROM register_items i WHERE i.register_id = r.id \
         AND i.item_kind = 'element' AND i.state NOT IN ('deleted','removed')), f.repository, f.folder \
         FROM register_registers r LEFT JOIN register_folders f ON f.register_id = r.id WHERE ?1 IS NULL OR r.id = ?1 ORDER BY r.name_key",
    )
    .bind(&only)
    .fetch_all(&mut *conn)
    .await?;
    let mut uses = uses(conn, only).await?;
    rows.into_iter()
        .map(|(id, name, backend, team, elements, repository, folder)| {
            let main_of = uses.remove(&id).unwrap_or_default();
            let team = match (backend, team) {
                (Some(backend), Some(team)) => Some((
                    BackendId::parse(&backend).map_err(|_| RegisterError::Store)?,
                    TeamId::parse(&team).map_err(|_| RegisterError::Store)?,
                )),
                _ => None,
            };
            Ok(RegisterSummary {
                id: parsed(&id)?,
                name,
                elements,
                team,
                main_of,
                shared: repository
                    .zip(folder)
                    .map(|(repository, folder)| label(&repository, &folder)),
            })
        })
        .collect()
}

/// The workspaces that use each register, or the one of `only`.
async fn uses(
    conn: &mut SqliteConnection,
    only: Option<String>,
) -> Result<HashMap<String, Vec<WorkspaceId>>, RegisterError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT register_id, workspace_id FROM register_workspaces WHERE role = 'main' AND (?1 IS NULL OR register_id = ?1) \
         ORDER BY workspace_id",
    )
    .bind(only)
    .fetch_all(conn)
    .await?;
    let mut uses: HashMap<String, Vec<WorkspaceId>> = HashMap::new();
    for (register, workspace) in rows {
        let workspace = WorkspaceId::parse(&workspace).map_err(|_| RegisterError::Store)?;
        uses.entry(register).or_default().push(workspace);
    }
    Ok(uses)
}

async fn contents_of(
    conn: &mut SqliteConnection,
    register: RegisterId,
) -> Result<RegisterContents, RegisterError> {
    if !known(&mut *conn, register).await? {
        return Err(RegisterError::RegisterUnknown);
    }
    let id = register.to_string();
    let (elements, relations, fields, items): (u32, u32, u32, u32) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE item_kind = 'element' AND state NOT IN ('deleted','removed')), \
         count(*) FILTER (WHERE item_kind = 'relation' AND state NOT IN ('deleted','removed')), \
         count(*) FILTER (WHERE item_kind = 'field_decl' AND state NOT IN ('deleted','removed')), \
         count(*) FILTER (WHERE state IN ('new','edited','deleted','conflicting')) FROM register_items WHERE register_id = ?",
    )
    .bind(&id)
    .fetch_one(&mut *conn)
    .await?;
    let (planning, records): (u32, u32) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE state NOT IN ('deleted','removed')), \
         count(*) FILTER (WHERE state IN ('new','edited','deleted','conflicting')) FROM register_planning WHERE register_id = ?",
    )
    .bind(&id)
    .fetch_one(&mut *conn)
    .await?;
    let mut uses = uses(conn, Some(id.clone())).await?;
    let main_of = uses.remove(&id).unwrap_or_default();
    Ok(RegisterContents {
        elements,
        relations,
        planning,
        fields,
        unpublished: items + records,
        main_of,
    })
}

impl RegisterService {
    /// Every register, by name.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-1
    pub async fn list(&self) -> Result<Vec<RegisterSummary>, RegisterError> {
        let mut tx = self.inner.pool.begin().await?;
        summaries(&mut tx, None).await
    }

    pub(crate) async fn summary(
        &self,
        register: RegisterId,
    ) -> Result<RegisterSummary, RegisterError> {
        let mut tx = self.inner.pool.begin().await?;
        let mut found = summaries(&mut tx, Some(register)).await?;
        found.pop().ok_or(RegisterError::RegisterUnknown)
    }

    /// Makes an empty register, and the main one of `main_of` when a workspace is named.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-1
    pub async fn create(
        &self,
        name: String,
        main_of: Option<WorkspaceId>,
    ) -> Result<RegisterSummary, RegisterError> {
        let (name, key) = name_of(&name)?;
        let id = RegisterId::new();
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        if name_taken(&mut tx, &key, None).await? {
            return Err(RegisterError::RegisterName);
        }
        let held: i64 = sqlx::query_scalar("SELECT count(*) FROM register_registers")
            .fetch_one(&mut *tx)
            .await?;
        if held >= REGISTERS_MAX {
            return Err(RegisterError::RegisterLimit);
        }
        sqlx::query(
            "INSERT INTO register_registers (id, name, name_key, created_at) VALUES (?,?,?,?)",
        )
        .bind(id.to_string())
        .bind(&name)
        .bind(&key)
        .bind(self.inner.now().to_wire())
        .execute(&mut *tx)
        .await?;
        if let Some(workspace_id) = main_of {
            store_choice(&mut tx, workspace_id, id).await?;
        }
        tx.commit().await?;
        drop(writer);
        let register = self.one(id);
        register.refresh_decls().await?;
        register.event("register_created", json!({})).await;
        if let Some(workspace_id) = main_of {
            self.withdraw_cards_of(workspace_id).await?;
            let data = json!({ "workspace_id": workspace_id });
            register.event("register_workspace_set", data).await;
        }
        self.summary(id).await
    }

    pub fn set_first_names(&self, names: Arc<dyn FirstRegisterName>) {
        let _ = self.inner.first_names.set(names);
    }

    /// Makes the register of a workspace that uses none, empty and named after the workspace; a number
    /// follows a name that is taken. True when one was made, `NoRegister` when none is to be made.
    // spec: ordin-desktop/components/RegisterService#RGS-FR-1
    pub async fn make_first(&self, workspace_id: WorkspaceId) -> Result<bool, RegisterError> {
        let _one = self.inner.first.lock().await;
        if self.workspace(workspace_id).await?.main.is_some() {
            return Ok(false);
        }
        let name = match self.inner.first_names.get() {
            Some(names) => names.first_register_name(workspace_id).await,
            None => None,
        };
        let name = name.ok_or(RegisterError::NoRegister)?;
        let name: String = name.trim().chars().take(NAME_MAX - 3).collect();
        // At most `REGISTERS_MAX` names are taken, so one of these is free or the limit answers.
        for n in 1..=REGISTERS_MAX + 1 {
            let numbered = match n {
                1 => name.clone(),
                n => format!("{name} {n}"),
            };
            match self.create(numbered, Some(workspace_id)).await {
                Err(RegisterError::RegisterName) => {}
                made => return made.map(|_| true),
            }
        }
        Err(RegisterError::RegisterLimit)
    }

    // spec: ordin-desktop/components/RegisterService#RGS-NR-1
    pub async fn rename(
        &self,
        register: RegisterId,
        name: String,
    ) -> Result<RegisterSummary, RegisterError> {
        let (name, key) = name_of(&name)?;
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        if !known(&mut tx, register).await? {
            return Err(RegisterError::RegisterUnknown);
        }
        if name_taken(&mut tx, &key, Some(register)).await? {
            return Err(RegisterError::RegisterName);
        }
        sqlx::query("UPDATE register_registers SET name = ?, name_key = ? WHERE id = ?")
            .bind(&name)
            .bind(&key)
            .bind(register.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        drop(writer);
        let renamed = self.one(register);
        renamed.event("register_renamed", json!({})).await;
        self.summary(register).await
    }

    /// What [`RegisterService::delete_register`] would delete, for the person to confirm.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-4
    pub async fn contents(&self, register: RegisterId) -> Result<RegisterContents, RegisterError> {
        let mut tx = self.inner.pool.begin().await?;
        contents_of(&mut tx, register).await
    }

    /// Deletes a register with all it holds, when that is still what the person confirmed.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-4
    pub async fn delete_register(
        &self,
        register: RegisterId,
        expect: RegisterContents,
    ) -> Result<(), RegisterError> {
        // The team lock first, as a change of team takes the two.
        let _team = self.inner.team.lock().await;
        self.delete_held(register, expect).await
    }

    /// Deletes a register that was only just made.
    pub(crate) async fn discard(&self, register: RegisterId) -> Result<(), RegisterError> {
        let contents = self.contents(register).await?;
        self.delete_held(register, contents).await
    }

    /// The deletion itself; the caller holds the team lock.
    async fn delete_held(
        &self,
        register: RegisterId,
        expect: RegisterContents,
    ) -> Result<(), RegisterError> {
        let id = register.to_string();
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        let contents = contents_of(&mut tx, register).await?;
        if contents != expect {
            return Err(RegisterError::VersionStale);
        }
        let cards: Vec<String> = sqlx::query_scalar(
            "UPDATE register_publish_requests SET state = 'withdrawn' WHERE register_id = ? AND state = 'pending' \
             RETURNING approval_id",
        )
        .bind(&id)
        .fetch_all(&mut *tx)
        .await?;
        for table in OWNED {
            let sql = format!("DELETE FROM {table} WHERE register_id = ?");
            sqlx::query(AssertSqlSafe(sql))
                .bind(&id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("DELETE FROM register_registers WHERE id = ?")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        lock(&self.inner.decls).remove(&register);
        lock(&self.inner.newest).remove(&register);
        lock(&self.inner.previews).remove(&register);
        drop(writer);
        self.one(register).after_change().await;
        for card in cards {
            let card = ApprovalId::parse(&card).map_err(|_| RegisterError::Store)?;
            take_back(&self.inner, card).await;
        }
        let data = json!({
            "elements": contents.elements,
            "relations": contents.relations,
            "planning": contents.planning,
            "fields": contents.fields,
        });
        self.one(register).event("register_deleted", data).await;
        self.tell_places().await;
        Ok(())
    }

    /// The register a workspace uses, when it has one.
    // spec: ordin-desktop/components/RegisterService#RGS-OR-2
    pub async fn workspace(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<WorkspaceRegisters, RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        choice_of(&mut conn, workspace_id).await
    }

    // spec: ordin-desktop/components/RegisterService#RGS-OR-2
    pub async fn set_workspace(
        &self,
        workspace_id: WorkspaceId,
        main: RegisterId,
    ) -> Result<WorkspaceRegisters, RegisterError> {
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        if !known(&mut tx, main).await? {
            return Err(RegisterError::RegisterUnknown);
        }
        let before = choice_of(&mut tx, workspace_id).await?.main;
        store_choice(&mut tx, workspace_id, main).await?;
        let stored = choice_of(&mut tx, workspace_id).await?;
        tx.commit().await?;
        drop(writer);
        if before.is_some_and(|before| before.id != main) {
            self.withdraw_cards_of(workspace_id).await?;
        }
        let data = json!({ "workspace_id": workspace_id });
        let register = self.one(main);
        register.event("register_workspace_set", data).await;
        Ok(stored)
    }

    /// A workspace is gone for good: its choice and its agents' levels go, and no register does.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-8
    pub async fn workspace_removed(&self, workspace_id: WorkspaceId) -> Result<(), RegisterError> {
        let _writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        for sql in [
            "DELETE FROM register_workspaces WHERE workspace_id = ?",
            "DELETE FROM register_access WHERE workspace_id = ?",
        ] {
            sqlx::query(sql)
                .bind(workspace_id.to_string())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Deletes what workspaces were set to show beside their register, before there was one for each.
    // spec: ordin-desktop/components/RegisterService#RGS-OR-3
    pub(crate) async fn drop_shown(&self) -> Result<(), RegisterError> {
        let _writer = self.inner.write.lock().await;
        sqlx::query("DELETE FROM register_workspaces WHERE role = 'shown'")
            .execute(&self.inner.pool)
            .await?;
        Ok(())
    }

    pub(crate) fn one(&self, id: RegisterId) -> Register {
        Register {
            inner: self.inner.clone(),
            id,
        }
    }

    pub(crate) async fn ids(&self) -> Result<Vec<RegisterId>, RegisterError> {
        let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM register_registers ORDER BY id")
            .fetch_all(&self.inner.pool)
            .await?;
        ids.iter().map(|id| parsed(id)).collect()
    }

    /// The register a request is for, when the request may do with it what it needs.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-2
    // spec: ordin-desktop/components/RegisterService#RGS-OR-1
    // spec: ordin-desktop/components/RegisterService#RGS_OTHER_REGISTER
    pub async fn at(&self, at: RegisterAt, need: Need) -> Result<Register, RegisterError> {
        match at {
            RegisterAt::Main { workspace_id } => {
                let main = self.workspace(workspace_id).await?.main;
                Ok(self.one(main.ok_or(RegisterError::NoRegister)?.id))
            }
            RegisterAt::Named { register } => {
                if !self.ids().await?.contains(&register) {
                    return Err(RegisterError::RegisterUnknown);
                }
                match need {
                    Need::Change => Err(RegisterError::OtherRegister),
                    Need::Read | Need::SetUp => Ok(self.one(register)),
                }
            }
        }
    }

    /// The register of before, until it is given its workspaces. Only tests reach a register this way.
    #[doc(hidden)]
    pub async fn adopted(&self) -> Result<Register, RegisterError> {
        let id: Option<String> =
            sqlx::query_scalar("SELECT id FROM register_registers WHERE adopt = 1")
                .fetch_optional(&self.inner.pool)
                .await?;
        let id = id.ok_or(RegisterError::NoRegister)?;
        let id = parsed(&id)?;
        Ok(self.one(id))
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
        if name_taken(&mut tx, &key, Some(parsed(&id)?)).await? {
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

    /// The name the person gave it.
    pub(crate) async fn name(&self, conn: &mut SqliteConnection) -> Result<String, RegisterError> {
        let name: Option<String> =
            sqlx::query_scalar("SELECT name FROM register_registers WHERE id = ?")
                .bind(self.id.to_string())
                .fetch_optional(conn)
                .await?;
        name.ok_or(RegisterError::RegisterUnknown)
    }

    pub(crate) fn now(&self) -> Timestamp {
        self.inner.now()
    }

    pub(crate) fn today(&self) -> chrono::NaiveDate {
        self.now().0.date_naive()
    }
}
