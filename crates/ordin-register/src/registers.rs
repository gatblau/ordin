//! The registers of one computer and the ones each workspace uses (RegisterService.md RGS-NR-1 to RGS-NR-4 and
//! RGS-NR-9): making, naming, choosing and deleting them, and the only way to reach one.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ordin_types::domain::register::RegisterAt;
use ordin_types::time::Timestamp;
use ordin_types::{ApprovalId, BackendId, RegisterId, RegisterItemId, TeamId, WorkspaceId};
use serde_json::json;
use sqlx::{AssertSqlSafe, SqliteConnection};
use unicode_normalization::UnicodeNormalization;

use crate::error::RegisterError;
use crate::model::{
    RegisterChoice, RegisterContents, RegisterName, RegisterSummary, WorkspaceRegisters,
};
use crate::service::{lock, Inner, RegisterService};
use crate::shared::take_back;
use crate::store;

/// The most characters of a register's name.
const NAME_MAX: usize = 80;
/// The most registers on one computer.
const REGISTERS_MAX: i64 = 50;
/// The most registers a workspace shows beside its main one.
const SHOWN_MAX: usize = 4;
/// The tables whose rows go with their register, those that name others first. The record of the publish
/// cards stays.
// spec: ordin-desktop/components/RegisterService#RGS-NR-4
const OWNED: [&str; 9] = [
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
    /// The workspace whose main register this is, when it was reached from one.
    workspace: Option<WorkspaceId>,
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

/// The registers of a workspace: the main one, then the shown ones in order.
async fn choice_of(
    conn: &mut SqliteConnection,
    workspace_id: WorkspaceId,
) -> Result<WorkspaceRegisters, RegisterError> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT r.id, r.name, w.role FROM register_workspaces w JOIN register_registers r ON r.id = w.register_id \
         WHERE w.workspace_id = ? ORDER BY w.position, r.id",
    )
    .bind(workspace_id.to_string())
    .fetch_all(conn)
    .await?;
    let mut choice = WorkspaceRegisters {
        main: None,
        shown: Vec::new(),
    };
    for (id, name, role) in rows {
        let id = parsed(&id)?;
        let named = RegisterName { id, name };
        if role == "main" {
            choice.main = Some(named);
        } else {
            choice.shown.push(named);
        }
    }
    Ok(choice)
}

/// Stores what a workspace uses in place of what it used.
async fn store_choice(
    conn: &mut SqliteConnection,
    workspace_id: WorkspaceId,
    main: RegisterId,
    shown: &[RegisterId],
) -> Result<(), RegisterError> {
    sqlx::query("DELETE FROM register_workspaces WHERE workspace_id = ?")
        .bind(workspace_id.to_string())
        .execute(&mut *conn)
        .await?;
    let shown = shown.iter().map(|id| (*id, "shown"));
    for (position, (id, role)) in (0_i64..).zip([(main, "main")].into_iter().chain(shown)) {
        sqlx::query(
            "INSERT INTO register_workspaces (workspace_id, register_id, role, position) VALUES (?,?,?,?)",
        )
        .bind(workspace_id.to_string())
        .bind(id.to_string())
        .bind(role)
        .bind(position)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// The registers by name, or the one of `only`.
async fn summaries(
    conn: &mut SqliteConnection,
    only: Option<RegisterId>,
) -> Result<Vec<RegisterSummary>, RegisterError> {
    type Row = (String, String, Option<String>, Option<String>, u32);
    let only = only.map(|id| id.to_string());
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT r.id, r.name, r.backend_id, r.team_id, (SELECT count(*) FROM register_items i WHERE i.register_id = r.id \
         AND i.item_kind = 'element' AND i.state NOT IN ('deleted','removed')) \
         FROM register_registers r WHERE ?1 IS NULL OR r.id = ?1 ORDER BY r.name_key",
    )
    .bind(&only)
    .fetch_all(&mut *conn)
    .await?;
    let mut uses = uses(conn, only).await?;
    rows.into_iter()
        .map(|(id, name, backend, team, elements)| {
            let (main_of, shown_in) = uses.remove(&id).unwrap_or_default();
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
                shown_in,
            })
        })
        .collect()
}

/// The workspaces whose main register one is, and those that show it.
type Uses = (Vec<WorkspaceId>, Vec<WorkspaceId>);

/// The workspaces of each register, or of the one of `only`.
async fn uses(
    conn: &mut SqliteConnection,
    only: Option<String>,
) -> Result<HashMap<String, Uses>, RegisterError> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT register_id, workspace_id, role FROM register_workspaces WHERE ?1 IS NULL OR register_id = ?1 \
         ORDER BY workspace_id",
    )
    .bind(only)
    .fetch_all(conn)
    .await?;
    let mut uses: HashMap<String, Uses> = HashMap::new();
    for (register, workspace, role) in rows {
        let workspace = WorkspaceId::parse(&workspace).map_err(|_| RegisterError::Store)?;
        let (main_of, shown_in) = uses.entry(register).or_default();
        if role == "main" {
            main_of.push(workspace);
        } else {
            shown_in.push(workspace);
        }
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
    let (main_of, shown_in) = uses.remove(&id).unwrap_or_default();
    Ok(RegisterContents {
        elements,
        relations,
        planning,
        fields,
        unpublished: items + records,
        main_of,
        shown_in,
    })
}

impl RegisterService {
    /// Every register, by name.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-1
    pub async fn list(&self) -> Result<Vec<RegisterSummary>, RegisterError> {
        let mut tx = self.inner.pool.begin().await?;
        summaries(&mut tx, None).await
    }

    async fn summary(&self, register: RegisterId) -> Result<RegisterSummary, RegisterError> {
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
        let mut shown = 0;
        if let Some(workspace_id) = main_of {
            let before = choice_of(&mut tx, workspace_id).await?.shown;
            let before: Vec<RegisterId> = before.iter().map(|r| r.id).collect();
            shown = before.len();
            store_choice(&mut tx, workspace_id, id, &before).await?;
        }
        tx.commit().await?;
        drop(writer);
        let register = self.one(id, None);
        register.refresh_decls().await?;
        register.event("register_created", json!({})).await;
        if let Some(workspace_id) = main_of {
            self.withdraw_cards_of(workspace_id).await?;
            let data = json!({ "workspace_id": workspace_id, "shown": shown });
            register.event("register_workspace_set", data).await;
        }
        self.summary(id).await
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
        let renamed = self.one(register, None);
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
        let id = register.to_string();
        // The team lock first, as a change of team takes the two.
        let team = self.inner.team.lock().await;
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
        drop((writer, team));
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
        self.one(register, None)
            .event("register_deleted", data)
            .await;
        Ok(())
    }

    /// The registers a workspace uses.
    // spec: ordin-desktop/components/RegisterService#RGS-NR-3
    pub async fn workspace(
        &self,
        workspace_id: WorkspaceId,
    ) -> Result<WorkspaceRegisters, RegisterError> {
        let mut conn = self.inner.pool.acquire().await?;
        choice_of(&mut conn, workspace_id).await
    }

    // spec: ordin-desktop/components/RegisterService#RGS-NR-3
    pub async fn set_workspace(
        &self,
        workspace_id: WorkspaceId,
        choice: RegisterChoice,
    ) -> Result<WorkspaceRegisters, RegisterError> {
        let main = choice.main;
        let mut named = HashSet::from([main]);
        let mut shown = choice.shown;
        shown.retain(|id| named.insert(*id));
        if shown.len() > SHOWN_MAX {
            return Err(RegisterError::RegisterLimit);
        }
        let writer = self.inner.write.lock().await;
        let mut tx = store::begin(&self.inner.pool).await?;
        for id in named {
            if !known(&mut tx, id).await? {
                return Err(RegisterError::RegisterUnknown);
            }
        }
        let before = choice_of(&mut tx, workspace_id).await?.main;
        store_choice(&mut tx, workspace_id, main, &shown).await?;
        let stored = choice_of(&mut tx, workspace_id).await?;
        tx.commit().await?;
        drop(writer);
        if before.is_some_and(|before| before.id != main) {
            self.withdraw_cards_of(workspace_id).await?;
        }
        let data = json!({ "workspace_id": workspace_id, "shown": shown.len() });
        let register = self.one(main, None);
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
        ids.iter().map(|id| parsed(id)).collect()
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
                let id = parsed(id)?;
                Ok(self.one(id, Some(workspace)))
            }
        }
    }

    /// The register of before, until it is given its workspaces. The Service API reaches
    /// it here while its requests do not say which register they are for.
    #[doc(hidden)]
    pub async fn adopted(&self) -> Result<Register, RegisterError> {
        let id: Option<String> =
            sqlx::query_scalar("SELECT id FROM register_registers WHERE adopt = 1")
                .fetch_optional(&self.inner.pool)
                .await?;
        let id = id.ok_or(RegisterError::NoRegister)?;
        let id = parsed(&id)?;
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
