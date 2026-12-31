//! The test rig: the real Journal, Approval Service and Server Connector over SQLite on a temporary
//! file, and the Register Service over them, with a clock the test sets.
#![allow(dead_code)]

pub mod folders;
pub mod pair;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::NaiveDate;
use ordin_approval::{ApprovalConfig, ApprovalService};
use ordin_identity::{CredError, DesktopKeyStore};
use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, Journal, JournalError, JournalOptions,
    MigrationRegistry, ModuleMigrations, SystemClock, MIGRATIONS,
};
use ordin_register::{
    ElementInput, ElementOut, PlanningActor, PlanningInput, PlanningOut, Register, RegisterService,
    RelationInput, RelationOut, ReportAnswer, ReportKey, ReportRequest, SharedFolders,
};
use ordin_server_connector::{ConnectorConfig, ServerConnector};
use ordin_types::domain::register::{Provenance, Tier};
use ordin_types::time::Timestamp;
use ordin_types::{BackendId, RegisterItemId, WorkspaceId};
use serde_json::{json, Map, Value};

pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        let dir = std::env::temp_dir().join(format!("ordin-register-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct NoKeys;

#[async_trait::async_trait]
impl DesktopKeyStore for NoKeys {
    async fn put_desktop_key(&self, _: &str, _: &[u8; 32]) -> Result<(), CredError> {
        Ok(())
    }
    async fn get_desktop_key(
        &self,
        _: &str,
    ) -> Result<Option<zeroize::Zeroizing<[u8; 32]>>, CredError> {
        Ok(None)
    }
    async fn delete_desktop_key(&self, _: &str) -> Result<(), CredError> {
        Ok(())
    }
    async fn client_certificate(
        &self,
        _: &str,
    ) -> Result<Option<Arc<rustls::sign::CertifiedKey>>, CredError> {
        Ok(None)
    }
}

pub struct Rig {
    /// Every register, and what belongs to none.
    pub registers: RegisterService,
    /// The one register the rig starts with.
    pub service: Register,
    pub store: Datastore,
    pub journal: Journal,
    pub approvals: Arc<ApprovalService>,
    connector: Arc<ServerConnector>,
    pub now: Arc<Mutex<Timestamp>>,
    tick: Arc<Mutex<i64>>,
    _dir: TempDir,
}

/// The register migration 4 makes of the one before it.
pub const FIRST: &str = "00000000-0000-7000-8000-000000000001";

/// Makes that register as the migration does, for a store that starts empty.
pub async fn seed(store: &Datastore) {
    sqlx::query(
        "INSERT INTO register_registers (id, name, name_key, adopt, created_at) \
         VALUES (?, 'My architecture', 'my architecture', 1, '2026-12-01T00:00:00Z')",
    )
    .bind(FIRST)
    .execute(store.sqlite().expect("sqlite"))
    .await
    .expect("a register");
}

/// The tables whose rows belong to a register, those that name others first.
pub const TABLES: [&str; 9] = [
    "register_planning_conflicts",
    "register_planning_versions",
    "register_planning",
    "register_proposed_deletions",
    "register_publish_requests",
    "register_conflicts",
    "register_links",
    "register_versions",
    "register_items",
];

async fn columns(store: &Datastore, table: &str) -> Vec<String> {
    let sql = format!("SELECT name FROM pragma_table_info('{table}') WHERE name != 'row'");
    let pool = store.sqlite().expect("sqlite");
    let names = sqlx::query_scalar(sqlx::AssertSqlSafe(sql));
    names.fetch_all(pool).await.expect("columns")
}

/// Every row of one register, its own included.
pub async fn rows_of(store: &Datastore, register: &str) -> Vec<String> {
    let mut rows = Vec::new();
    for (table, key) in [("register_registers", "id")]
        .into_iter()
        .chain(TABLES.map(|t| (t, "register_id")))
    {
        let names = columns(store, table).await.join(", ");
        let sql = format!(
            "SELECT json_array('{table}', {names}) AS line FROM {table} WHERE {key} = ? ORDER BY line"
        );
        let found: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .bind(register)
            .fetch_all(store.sqlite().expect("sqlite"))
            .await
            .expect("rows");
        rows.extend(found);
    }
    rows
}

/// Four more registers with everything the first one holds, under the same ids.
pub async fn four_more(store: &Datastore) {
    let pool = store.sqlite().expect("sqlite");
    let mut tx = pool.begin().await.expect("begin");
    for n in 2..=5 {
        let id = format!("00000000-0000-7000-8000-00000000000{n}");
        sqlx::query("INSERT INTO register_registers (id, name, name_key, created_at) VALUES (?1, ?1, ?1, '2026-12-01T00:00:00Z')")
            .bind(&id)
            .execute(&mut *tx)
            .await
            .expect("a register");
        for (table, order) in [
            ("register_items", "ORDER BY item_kind = 'relation'"),
            ("register_versions", ""),
            ("register_planning", ""),
            ("register_planning_versions", ""),
        ] {
            let mut names = columns(store, table).await;
            names.retain(|name| name != "register_id");
            let names = names.join(", ");
            let sql = format!(
                "INSERT INTO {table} (register_id, {names}) SELECT ?, {names} FROM {table} WHERE register_id = ? {order}"
            );
            sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(&id)
                .bind(FIRST)
                .execute(&mut *tx)
                .await
                .expect("copied");
        }
    }
    tx.commit().await.expect("commit");
}

pub fn day(raw: &str) -> NaiveDate {
    raw.parse().expect("a date")
}

pub fn at(raw: &str) -> Timestamp {
    Timestamp(day(raw).and_hms_opt(12, 0, 0).expect("noon").and_utc())
}

/// Runs the pending steps of the register and of the modules it stands on.
pub async fn migrate(store: &Datastore, register: ModuleMigrations) -> Result<(), JournalError> {
    let mut registry = MigrationRegistry::new();
    for module in [
        MIGRATIONS,
        ApprovalService::migrations(),
        ServerConnector::migrations(),
        register,
    ] {
        registry.register(module)?;
    }
    let applied = registry.apply(store, ApplyMode::ApplyPending).await;
    applied.map(drop)
}

/// The register's own steps up to `steps`.
pub fn up_to(steps: usize) -> ModuleMigrations {
    let all = RegisterService::migrations();
    ModuleMigrations {
        sqlite: &all.sqlite[..steps],
        ..all
    }
}

/// A Register Service that has started.
async fn started(
    journal: &Journal,
    approvals: &Arc<ApprovalService>,
    connector: &Arc<ServerConnector>,
    (now, tick): (&Arc<Mutex<Timestamp>>, &Arc<Mutex<i64>>),
    folders: Option<Arc<dyn SharedFolders>>,
) -> RegisterService {
    let registers = RegisterService::new(journal.clone(), approvals.clone(), connector.clone())
        .expect("register");
    let (clock, tick) = (now.clone(), tick.clone());
    registers.set_clock(Arc::new(move || {
        // Each read is one millisecond later, so two writes never share an instant.
        let mut n = tick.lock().unwrap();
        *n += 1;
        let base = *clock.lock().unwrap();
        Timestamp(base.0 + chrono::Duration::milliseconds(*n))
    }));
    if let Some(folders) = folders {
        registers.set_shared_folders(folders);
    }
    registers
        .start(tokio_util::sync::CancellationToken::new())
        .await
        .expect("start");
    registers
}

impl Rig {
    pub async fn new() -> Rig {
        Rig::at_step(RegisterService::migrations().sqlite.len()).await
    }

    /// The rig of a program that can share through a repository.
    pub async fn sharing(folders: Arc<dyn SharedFolders>) -> Rig {
        let steps = RegisterService::migrations().sqlite.len();
        Rig::made(steps, Some(folders)).await
    }

    /// The rig over a register whose tables are as step `steps` leaves them.
    pub async fn at_step(steps: usize) -> Rig {
        Rig::made(steps, None).await
    }

    async fn made(steps: usize, folders: Option<Arc<dyn SharedFolders>>) -> Rig {
        let register = up_to(steps);
        let dir = TempDir::new();
        let store = Datastore::open(DatastoreConfig::Sqlite {
            path: dir.0.join("journal.db"),
            backup_dir: dir.0.join("backups"),
        })
        .await
        .expect("datastore");
        migrate(&store, register).await.expect("migrations");
        seed(&store).await;
        let journal = Journal::start(
            store.clone(),
            JournalOptions {
                automatic_pruning: false,
                prune_interval: Duration::from_secs(86_400),
                clock: Arc::new(SystemClock),
            },
        )
        .await
        .expect("journal");
        let approvals = ApprovalService::new(
            store.clone(),
            Arc::new(journal.clone()),
            ApprovalConfig {
                backend: BackendId::new(),
                local_computer_name: "Test laptop".into(),
                approvers: None,
            },
        )
        .await
        .expect("approvals");
        let connector = ServerConnector::new(
            ConnectorConfig {
                computer_name: "test".into(),
                client_certificate: None,
                read_cache_bytes: 1 << 20,
            },
            journal.clone(),
            Arc::new(NoKeys),
        )
        .expect("connector");
        let connector = Arc::new(connector);
        let now = Arc::new(Mutex::new(at("2027-01-01")));
        let tick = Arc::new(Mutex::new(0i64));
        let clock = (&now, &tick);
        let registers = started(&journal, &approvals, &connector, clock, folders).await;
        let service = registers.adopted().await.expect("the register");
        Rig {
            registers,
            service,
            store,
            journal,
            approvals,
            connector,
            now,
            tick,
            _dir: dir,
        }
    }

    /// The program started again on the same data.
    pub async fn again(&self, folders: Arc<dyn SharedFolders>) -> Register {
        let clock = (&self.now, &self.tick);
        let folders = Some(folders);
        let registers = started(
            &self.journal,
            &self.approvals,
            &self.connector,
            clock,
            folders,
        );
        registers.await.adopted().await.expect("the register")
    }

    /// A new workspace that uses the rig's register.
    pub async fn workspace(&self) -> WorkspaceId {
        let workspace = WorkspaceId::new();
        let main = self.service.id();
        let set = self.registers.set_workspace(workspace, main).await;
        set.expect("the workspace's register");
        // As in a workspace where Architecture is shown.
        let on = self.registers.set_enabled_in(workspace, true).await;
        on.expect("enabled");
        workspace
    }

    pub fn set_today(&self, raw: &str) {
        *self.now.lock().unwrap() = at(raw);
    }

    pub async fn element(
        &self,
        fields: Value,
    ) -> Result<ElementOut, ordin_register::RegisterError> {
        let Value::Object(fields) = fields else {
            panic!("an object")
        };
        self.service
            .upsert_element(ElementInput { id: None, fields }, None, Provenance::Local)
            .await
    }

    pub async fn el(&self, core_type: &str, name: &str) -> RegisterItemId {
        self.element(json!({ "core_type": core_type, "name": name }))
            .await
            .expect("element")
            .element
            .id
    }

    pub async fn edit(
        &self,
        id: RegisterItemId,
        fields: Value,
    ) -> Result<ElementOut, ordin_register::RegisterError> {
        let Value::Object(fields) = fields else {
            panic!("an object")
        };
        self.service
            .upsert_element(
                ElementInput {
                    id: Some(id),
                    fields,
                },
                None,
                Provenance::Local,
            )
            .await
    }

    pub async fn relate(
        &self,
        kind: &str,
        from: RegisterItemId,
        to: RegisterItemId,
    ) -> Result<RelationOut, ordin_register::RegisterError> {
        let mut fields = Map::new();
        fields.insert("kind".into(), json!(kind));
        fields.insert("from".into(), json!(from));
        fields.insert("to".into(), json!(to));
        self.service
            .upsert_relation(RelationInput { id: None, fields }, None, Provenance::Local)
            .await
    }

    pub async fn report(
        &self,
        key: ReportKey,
        params: Value,
    ) -> Result<ReportAnswer, ordin_register::RegisterError> {
        let Value::Object(params) = params else {
            panic!("an object")
        };
        self.service
            .report(ReportRequest {
                tier: Tier::Local,
                key,
                params,
            })
            .await
    }

    /// Writes a planning record as `by`; `fields` holds the id when the record exists.
    pub async fn plan_as(
        &self,
        by: PlanningActor,
        fields: Value,
    ) -> Result<PlanningOut, ordin_register::RegisterError> {
        let input: PlanningInput = serde_json::from_value(fields).expect("planning input");
        self.service.upsert_planning(input, None, by).await
    }

    pub async fn plan(&self, fields: Value) -> Result<PlanningOut, ordin_register::RegisterError> {
        self.plan_as(PlanningActor::Person, fields).await
    }

    /// A planning record's id, for one that must be accepted.
    pub async fn planned(&self, fields: Value) -> RegisterItemId {
        let shown = fields.to_string();
        match self.plan(fields).await {
            Ok(out) => out.record.id(),
            Err(e) => panic!("{shown}: {e:?}"),
        }
    }

    pub async fn target(&self, name: &str, date: &str) -> RegisterItemId {
        self.planned(json!({ "kind": "target", "name": name, "date": date }))
            .await
    }

    /// A principle with an assessment of the element and an exception for it.
    pub async fn principle(&self, element: RegisterItemId) -> [RegisterItemId; 3] {
        let principle = self
            .planned(json!({ "kind": "principle", "name": "Buy before build", "statement": "We buy.", "applies_to": { "types": ["application"] } }))
            .await;
        let assessment = json!({ "kind": "principle_assessment", "principle": principle, "element": element, "element_name": "CRM",
            "result": "departs", "note": "n", "made_at": "2027-01-01T10:00:00.000Z", "made_by": "person" });
        let exception = json!({ "kind": "principle_exception", "principle": principle, "element": element, "element_name": "CRM",
            "reason": "r", "ends_on": "2027-12-31" });
        [
            principle,
            self.planned(assessment).await,
            self.planned(exception).await,
        ]
    }

    pub async fn count(&self, sql: &str) -> i64 {
        let pool = self.store.sqlite().expect("sqlite");
        let (n,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
            .fetch_one(pool)
            .await
            .expect("count");
        n
    }
}

pub fn figure<'a>(answer: &'a ReportAnswer, key: &str) -> &'a Value {
    &answer
        .figures
        .iter()
        .find(|f| f.key == key)
        .unwrap_or_else(|| panic!("figure {key}"))
        .value
}
