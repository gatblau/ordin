//! Two computers that share a register through one repository.
#![allow(dead_code)]

use std::sync::Arc;

use ordin_register::{PublishAsker, PublishOutcome, PublishRequest, Register, RegisterError};
use ordin_types::domain::register::{CoreType, DraftState, ExtraFieldDecl, SharedRevision, Tier};
use ordin_types::RegisterItemId;
use serde_json::{json, Value};

use super::folders::{Files, Folders, Site, ADDRESS};
use super::Rig;

pub struct Computer {
    pub rig: Rig,
    pub folders: Arc<Folders>,
}

/// The code of what must fail.
pub fn code<T: std::fmt::Debug>(got: Result<T, RegisterError>) -> &'static str {
    got.expect_err("refused").code()
}

pub fn published(revision: i64, items: u32) -> PublishOutcome {
    PublishOutcome::Published {
        revision: SharedRevision(revision),
        items,
    }
}

/// The ids, and the code of each problem, of a refused publish.
pub fn refusal(got: PublishOutcome) -> (Vec<RegisterItemId>, Vec<(RegisterItemId, String)>) {
    match got {
        PublishOutcome::Refused {
            conflicts,
            problems,
        } => (
            conflicts,
            problems.into_iter().map(|p| (p.id, p.code)).collect(),
        ),
        other => panic!("not refused: {other:?}"),
    }
}

impl Computer {
    pub async fn new(site: &Site, author: &str) -> Computer {
        let folders = site.computer(author);
        let rig = Rig::sharing(folders.clone()).await;
        Computer { rig, folders }
    }

    pub async fn connected(site: &Site, author: &str) -> Computer {
        let computer = Computer::new(site, author).await;
        computer.register().connect_folder(ADDRESS).await.unwrap();
        computer
    }

    pub fn register(&self) -> &Register {
        &self.rig.service
    }

    pub async fn try_publish(
        &self,
        items: Option<Vec<RegisterItemId>>,
    ) -> Result<PublishOutcome, RegisterError> {
        let request = PublishRequest {
            items,
            message: String::new(),
        };
        self.register().publish(request, PublishAsker::Person).await
    }

    pub async fn publish(&self) -> PublishOutcome {
        self.try_publish(None).await.unwrap()
    }

    pub async fn rename(&self, id: RegisterItemId, name: &str) {
        let fields = json!({ "core_type": "application", "name": name });
        self.rig.edit(id, fields).await.unwrap();
    }

    /// The name, the state and the state number of an element here; `None` when it is not here.
    pub async fn now(&self, id: RegisterItemId) -> Option<(String, DraftState, Option<i64>)> {
        let found = self.register().get(Tier::Local, id).await.ok()?.element;
        let meta = found.meta.expect("a local item");
        let base = meta.base_revision.map(|r| r.0);
        Some((found.element.name, meta.state, base))
    }

    /// Every item that is not removed: its content without where it came from, and its state.
    pub async fn items(&self) -> Vec<(Value, String)> {
        let sql = "SELECT json_array(json_remove(body, '$.provenance'), state) FROM ( \
             SELECT CASE item_kind WHEN 'field_decl' THEN '' ELSE id END AS id, body, state FROM register_items WHERE state != 'removed' \
             UNION ALL SELECT id, body, state FROM register_planning WHERE state != 'removed') ORDER BY id, body";
        let rows: Vec<String> = sqlx::query_scalar(sql)
            .fetch_all(self.rig.store.sqlite().unwrap())
            .await
            .unwrap();
        rows.iter()
            .map(|row| serde_json::from_str(row).unwrap())
            .collect()
    }

    pub async fn states(&self) -> Vec<String> {
        let mut found: Vec<String> = self.items().await.into_iter().map(|(_, s)| s).collect();
        found.sort();
        found.dedup();
        found
    }

    /// Every row of every table of the register.
    pub async fn whole(&self) -> Vec<String> {
        let pool = self.rig.store.sqlite().unwrap();
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'register\\_%' ESCAPE '\\' ORDER BY name",
        )
        .fetch_all(pool)
        .await
        .unwrap();
        let mut rows = Vec::new();
        for table in tables {
            let names: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                "SELECT 'quote(' || name || ')' FROM pragma_table_info('{table}')"
            )))
            .fetch_all(pool)
            .await
            .unwrap();
            let sql = format!(
                "SELECT json_array('{table}', {}) AS line FROM {table} ORDER BY line",
                names.join(", ")
            );
            let found: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
                .fetch_all(pool)
                .await
                .unwrap();
            rows.extend(found);
        }
        rows
    }
}

/// An element of each of the 12 types, one below another, relations, an extra field and a planning record
/// of each kind.
pub async fn everything(rig: &Rig) {
    let decl = json!({ "core_type": "application", "key": "hosting", "kind": "enum", "label": "Hosting", "enum_values": ["cloud", "own"] });
    let decl: ExtraFieldDecl = serde_json::from_value(decl).unwrap();
    rig.service.declare_field(decl).await.unwrap();
    let mut of_type = std::collections::HashMap::new();
    for t in CoreType::ALL {
        of_type.insert(
            t.as_str(),
            rig.el(t.as_str(), &format!("A {}", t.as_str())).await,
        );
    }
    let below = json!({ "core_type": "business_capability", "name": "Leads", "parent": of_type["business_capability"], "maturity_current": "L2" });
    rig.element(below).await.unwrap();
    let app = json!({ "core_type": "application", "name": "Zürich — CRM", "description": "Line one\nline \"two\"",
        "tags": ["b", "a"], "lifecycle": [{ "phase": "active", "start": "2026-01-01" }],
        "extra": { "hosting": { "kind": "enum", "value": "cloud" } } });
    let app = rig.element(app).await.unwrap().element.id;
    let uses = rig.relate("uses", app, of_type["it_component"]).await;
    let uses = uses.unwrap().relation.id;
    let pattern = json!({ "kind": "pattern", "name": "Web application", "application_place": { "column": 0, "row": 1 } });
    let pattern = rig.planned(pattern).await;
    let role = json!({ "kind": "pattern_role", "pattern": pattern, "name": "Database", "required": true, "expects": "it_component" });
    let role = rig.planned(role).await;
    rig.planned(
        json!({ "kind": "pattern_link", "pattern": pattern, "to": role, "link": "stores_in" }),
    )
    .await;
    let following = rig
        .planned(json!({ "kind": "pattern_following", "pattern": pattern, "application": app }))
        .await;
    rig.planned(json!({ "kind": "pattern_exception", "following": following, "role": role, "reason": "r", "ends_on": "2027-12-31" })).await;
    let target = rig.target("Stage", "2028-12-31").await;
    let line = json!({ "kind": "target_line", "target": target, "outcome": "keep", "item": uses });
    rig.planned(line).await;
    let agreed = json!({ "kind": "target", "id": target, "name": "Stage", "date": "2028-12-31", "state": "agreed" });
    rig.planned(agreed).await;
    rig.principle(app).await;
}

/// The path of an element's file.
pub fn path(id: RegisterItemId) -> String {
    let id = id.to_string();
    format!("elements/{}/{id}.json", &id[id.len() - 2..])
}

/// The file of an item with its item changed.
pub fn changed(files: &Files, path: &str, key: &str, value: Value) -> Vec<u8> {
    let mut file: Value = serde_json::from_slice(&files[path]).unwrap();
    file["item"][key] = value;
    serde_json::to_vec(&file).unwrap()
}
