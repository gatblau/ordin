//! The test rig: the real Journal, Approval Service and Server Connector over SQLite on a temporary
//! file, and the Register Service over them, with a clock the test sets.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::NaiveDate;
use ordin_approval::{ApprovalConfig, ApprovalService};
use ordin_identity::{CredError, DesktopKeyStore};
use ordin_journal::{
    ApplyMode, Datastore, DatastoreConfig, Journal, JournalOptions, MigrationRegistry, SystemClock,
    MIGRATIONS,
};
use ordin_register::{
    ElementInput, ElementOut, PlanningActor, PlanningInput, PlanningOut, RegisterService,
    RelationInput, RelationOut, ReportAnswer, ReportKey, ReportRequest,
};
use ordin_server_connector::{ConnectorConfig, ServerConnector};
use ordin_types::domain::register::{Provenance, Tier};
use ordin_types::time::Timestamp;
use ordin_types::{BackendId, RegisterItemId};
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
    pub service: RegisterService,
    pub store: Datastore,
    pub journal: Journal,
    pub now: Arc<Mutex<Timestamp>>,
    _dir: TempDir,
}

pub fn day(raw: &str) -> NaiveDate {
    raw.parse().expect("a date")
}

pub fn at(raw: &str) -> Timestamp {
    Timestamp(day(raw).and_hms_opt(12, 0, 0).expect("noon").and_utc())
}

impl Rig {
    pub async fn new() -> Rig {
        let dir = TempDir::new();
        let store = Datastore::open(DatastoreConfig::Sqlite {
            path: dir.0.join("journal.db"),
            backup_dir: dir.0.join("backups"),
        })
        .await
        .expect("datastore");
        let mut registry = MigrationRegistry::new();
        registry.register(MIGRATIONS).expect("journal");
        registry
            .register(ApprovalService::migrations())
            .expect("approval");
        registry
            .register(ServerConnector::migrations())
            .expect("connector");
        registry
            .register(RegisterService::migrations())
            .expect("register");
        registry
            .apply(&store, ApplyMode::ApplyPending)
            .await
            .expect("migrations");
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
        let service = RegisterService::new(journal.clone(), approvals, Arc::new(connector))
            .expect("register");
        let now = Arc::new(Mutex::new(at("2027-01-01")));
        let clock = now.clone();
        let tick = Arc::new(Mutex::new(0i64));
        service.set_clock(Arc::new(move || {
            // Each read is one millisecond later, so two writes never share an instant.
            let mut n = tick.lock().unwrap();
            *n += 1;
            let base = *clock.lock().unwrap();
            Timestamp(base.0 + chrono::Duration::milliseconds(*n))
        }));
        service
            .start(tokio_util::sync::CancellationToken::new())
            .await
            .expect("start");
        Rig {
            service,
            store,
            journal,
            now,
            _dir: dir,
        }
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
