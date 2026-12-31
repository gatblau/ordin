//! The shared tier of a register that is shared through a repository, read from the shared copy on this
//! computer (RegisterService.md RGS-GS-14).
//!
//! The copy is put in a database in memory with the tables of the local tier, so the functions that answer
//! the local tier answer this one too, with no network. It is made again only when the copy changed.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::pin::Pin;
use std::str::FromStr;

use ordin_types::domain::register::planning::PlanningKind;
use ordin_types::domain::register::reports::{ItemDifference, ReportPlan, REPORT_ROWS};
use ordin_types::domain::register::{ItemMeta, SharedRevision, Tier};
use ordin_types::paging::Page;
use ordin_types::time::Timestamp;
use ordin_types::{RegisterId, RegisterItemId};
use serde_json::Value;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{AssertSqlSafe, ConnectOptions, SqliteConnection, SqlitePool};

use crate::connector::Content;
use crate::error::RegisterError;
use crate::file::Item;
use crate::folder::FolderFile;
use crate::folder_items::{is_item, item_of, read_item, text_of, BYTES_MAX};
use crate::folder_sync::Folder;
use crate::model::{
    end_of, ElementOut, HistoryAnswer, HistoryVersion, PlanningOut, RegisterRead,
    RegisterReadAnswer, RegisterReadOf, RelationOut, ReportAnswer, ReportRequest,
};
use crate::planning;
use crate::registers::Register;
use crate::service::{columns, relation_columns, Inner, MIGRATIONS};
use crate::store::{self, Columns, Stored, Write};

/// The most versions of an item that are read.
const VERSIONS_MAX: u32 = 50;

/// The shared copy of one register at one state.
pub(crate) struct Readable {
    of: RegisterId,
    number: i64,
    connected_at: String,
    register: Register,
    /// The database is there as long as one connection to it is.
    _open: SqliteConnection,
}

type Answer<'a> =
    Pin<Box<dyn Future<Output = Result<RegisterReadAnswer, RegisterError>> + Send + 'a>>;

async fn memory() -> Result<(SqlitePool, SqliteConnection), RegisterError> {
    let options = SqliteConnectOptions::from_str("sqlite::memory:")?;
    let mut open = options.connect().await?;
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(options)
        .await?;
    for (_, _, sql) in MIGRATIONS {
        sqlx::raw_sql(AssertSqlSafe(*sql))
            .execute(&mut open)
            .await?;
    }
    Ok((pool, open))
}

/// The state in which a shared item last changed.
fn revision_of(meta: Option<ItemMeta>) -> Option<SharedRevision> {
    meta.and_then(|meta| meta.base_revision)
}

fn element_out(mut out: ElementOut) -> ElementOut {
    out.revision = revision_of(out.meta.take());
    out.tier = Tier::Shared;
    out
}

fn relation_out(mut out: RelationOut) -> RelationOut {
    out.revision = revision_of(out.meta.take());
    out.tier = Tier::Shared;
    out
}

fn planning_out(mut out: PlanningOut) -> PlanningOut {
    out.revision = revision_of(out.meta.take());
    out.tier = Tier::Shared;
    out
}

impl Register {
    /// The shared copy changed: the next read makes it anew.
    pub(crate) async fn after_change(&self) {
        *self.inner.readable.lock().await = None;
    }

    /// The shared copy as a register of its own, and its state number.
    async fn readable(&self) -> Result<(Register, i64), RegisterError> {
        let mut kept = self.inner.readable.lock().await;
        let mut tx = self.inner.pool.begin().await?;
        let (number, connected_at): (i64, String) = sqlx::query_as(
            "SELECT r.last_pull_revision, f.connected_at FROM register_registers r \
             JOIN register_folders f ON f.register_id = r.id WHERE r.id = ?",
        )
        .bind(self.id.to_string())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(RegisterError::NotConnected)?;
        if let Some(kept) = kept
            .as_ref()
            .filter(|k| k.of == self.id && k.number == number && k.connected_at == connected_at)
        {
            return Ok((kept.register.clone(), number));
        }
        let rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT item_kind, body, number FROM register_shared WHERE register_id = ? ORDER BY id",
        )
        .bind(self.id.to_string())
        .fetch_all(&mut *tx)
        .await?;
        let states: Vec<(i64, String)> = sqlx::query_as(
            "SELECT number, taken_at FROM register_shared_states WHERE register_id = ?",
        )
        .bind(self.id.to_string())
        .fetch_all(&mut *tx)
        .await?;
        drop(tx);
        let mut taken_at: HashMap<i64, Timestamp> = HashMap::new();
        for (number, at) in states {
            taken_at.insert(number, serde_json::from_value(Value::String(at))?);
        }
        let mut items: Vec<(Item, i64)> = Vec::with_capacity(rows.len());
        for (kind, body, number) in rows {
            let item = item_of(&kind, serde_json::from_str(&body)?).ok_or(RegisterError::Store)?;
            items.push((item, number));
        }
        // An element before the relations that name it.
        items.sort_by_key(|(item, _)| item.place());

        let (pool, open) = memory().await?;
        let register = Register {
            inner: std::sync::Arc::new(Inner::over(pool, &self.inner)),
            id: self.id,
        };
        let mut tx = store::begin(&register.inner.pool).await?;
        sqlx::query(
            "INSERT INTO register_registers (id, name, name_key, created_at) VALUES (?1, 'shared', 'shared', ?2)",
        )
        .bind(self.id.to_string())
        .bind(&connected_at)
        .execute(&mut *tx)
        .await?;
        let clean = Stored::Draft(ordin_types::domain::register::DraftState::Clean);
        for (item, number) in &items {
            let at = taken_at.get(number).copied().unwrap_or_else(|| self.now());
            let (columns, item_kind) = match item {
                Item::Planning(record) => {
                    planning::write(&mut tx, self.id, None, record, clean, Some(*number), at)
                        .await?;
                    continue;
                }
                Item::Register(Content::Element(e)) => (columns(e), "element"),
                Item::Register(Content::Relation(r)) => (relation_columns(r), "relation"),
                Item::Register(Content::Declaration(..)) => (Columns::default(), "field_decl"),
            };
            let write = Write {
                register: self.id,
                id: item.id(),
                item_kind,
                columns,
                body: &text_of(item)?,
                state: clean,
                base_revision: Some(*number),
                provenance: "shared",
            };
            store::write(&mut tx, None, write, at).await?;
        }
        tx.commit().await?;
        *kept = Some(Readable {
            of: self.id,
            number,
            connected_at,
            register: register.clone(),
            _open: open,
        });
        Ok((register, number))
    }

    /// One read of the shared tier. It is boxed, because it asks the functions that ask for it.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-14
    pub(crate) fn read_folder(&self, folder: Folder, request: RegisterRead) -> Answer<'_> {
        Box::pin(async move {
            let (copy, number) = self.readable().await?;
            let revision = SharedRevision(number);
            let answer = match request {
                RegisterRead::Search(mut req) => {
                    req.tier = Tier::Local;
                    // A shared item has no draft state, so none is in the states asked for.
                    let none = !req.states.is_empty();
                    let mut page = copy.search(req).await?;
                    if none {
                        page = Page {
                            items: Vec::new(),
                            next_cursor: None,
                        };
                    }
                    page.items = page.items.into_iter().map(element_out).collect();
                    RegisterReadOf::Search(page)
                }
                RegisterRead::Get { id } => {
                    let mut detail = copy.get(Tier::Local, id).await?;
                    detail.element = element_out(detail.element);
                    detail.relations = detail.relations.into_iter().map(relation_out).collect();
                    RegisterReadOf::Get(Box::new(detail))
                }
                RegisterRead::Neighbours(mut req) => {
                    req.tier = Tier::Local;
                    let mut found = copy.neighbours(req).await?;
                    found.tier = Tier::Shared;
                    found.revision = Some(revision);
                    found.relations = found.relations.into_iter().map(relation_out).collect();
                    found.elements = found.elements.into_iter().map(element_out).collect();
                    RegisterReadOf::Neighbours(found)
                }
                RegisterRead::History { id, from, to } => {
                    RegisterReadOf::History(self.shared_history(&folder, id, from, to).await?)
                }
                RegisterRead::Report(req) => {
                    RegisterReadOf::Report(self.shared_report(&copy, &folder, req, revision).await?)
                }
                RegisterRead::ListPlanning(mut req) => {
                    req.tier = Tier::Local;
                    let none = !req.states.is_empty();
                    let mut page = copy.list_planning(req).await?;
                    if none {
                        page = Page {
                            items: Vec::new(),
                            next_cursor: None,
                        };
                    }
                    page.items = page.items.into_iter().map(planning_out).collect();
                    RegisterReadOf::ListPlanning(page)
                }
                RegisterRead::GetPlanning { id } => {
                    let mut detail = copy.get_planning(Tier::Local, id).await?;
                    detail.record = planning_out(detail.record);
                    detail.children = detail.children.into_iter().map(planning_out).collect();
                    RegisterReadOf::GetPlanning(Box::new(detail))
                }
            };
            Ok(RegisterReadAnswer {
                tier: Tier::Shared,
                revision,
                answer,
            })
        })
    }

    /// The versions of an item's file in the copy of the repository, numbered from the oldest read.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-14
    async fn shared_history(
        &self,
        folder: &Folder,
        id: RegisterItemId,
        from: Option<chrono::NaiveDate>,
        to: Option<chrono::NaiveDate>,
    ) -> Result<HistoryAnswer, RegisterError> {
        let path: Option<String> =
            sqlx::query_scalar("SELECT path FROM register_shared WHERE register_id = ? AND id = ?")
                .bind(self.id.to_string())
                .bind(id.to_string())
                .fetch_optional(&self.inner.pool)
                .await?;
        let path = path.ok_or(RegisterError::NotFound)?;
        let folders = self.service().folders()?;
        let mut found = folders.history(&folder.place, &path, VERSIONS_MAX).await?;
        found.reverse();
        let ids: Vec<String> = found.iter().filter_map(|v| v.file_id.clone()).collect();
        let mut bodies = self.bodies(folder, &path, &ids).await?;
        let mut versions: Vec<HistoryVersion> = Vec::with_capacity(found.len());
        let mut number = 0;
        for (n, version) in found.iter().enumerate() {
            // A version that was deleted, or that cannot be read, has nothing to show.
            let body = version.file_id.as_ref().and_then(|id| bodies.remove(id));
            let Some(body) = body else { continue };
            number += 1;
            versions.push(HistoryVersion {
                version: number,
                body,
                recorded_at: version.at,
                recorded_to: found.get(n + 1).map(|next| next.at),
            });
        }
        let from = from.map(|d| d.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc());
        let to = to.map(end_of);
        versions.retain(|v| {
            from.is_none_or(|from| v.recorded_to.is_none_or(|end| end.0 > from))
                && to.is_none_or(|to| v.recorded_at.0 <= to)
        });
        Ok(HistoryAnswer {
            tier: Tier::Shared,
            id,
            versions,
        })
    }

    /// The items in versions of one file, by file id; one that cannot be read is not there.
    async fn bodies(
        &self,
        folder: &Folder,
        path: &str,
        ids: &[String],
    ) -> Result<HashMap<String, Value>, RegisterError> {
        let folders = self.service().folders()?;
        let mut bodies = HashMap::new();
        for id in ids {
            // One at a time: a version that is too large does not hide the others.
            let read = folders.read(&folder.place, std::slice::from_ref(id), BYTES_MAX);
            let Some(bytes) = read.await.ok().and_then(|mut read| read.pop()) else {
                continue;
            };
            if let Ok(item) = read_item(path, &bytes) {
                bodies.insert(id.clone(), serde_json::from_str(&text_of(&item)?)?);
            }
        }
        Ok(bodies)
    }

    async fn shared_report(
        &self,
        copy: &Register,
        folder: &Folder,
        req: ReportRequest,
        revision: SharedRevision,
    ) -> Result<ReportAnswer, RegisterError> {
        let req = ReportRequest {
            tier: Tier::Shared,
            ..req
        };
        let plan = ReportPlan::parse(&req, self.today())?;
        let mut inputs = copy.report_inputs(&plan).await?;
        inputs.tier = Tier::Shared;
        if let Some((from, to)) = plan.changes_between() {
            inputs.differences = self.differences(folder, from, to).await?;
        }
        let (figures, truncated) = plan.run(&inputs)?;
        Ok(ReportAnswer {
            tier: Tier::Shared,
            revision: Some(revision),
            figures,
            truncated,
        })
    }

    /// The item files of a recorded state; one that is not recorded, or no longer in the copy of the
    /// repository, is refused at `at`.
    async fn files_at(
        &self,
        folder: &Folder,
        state: SharedRevision,
        at: &str,
    ) -> Result<BTreeMap<String, FolderFile>, RegisterError> {
        let refused = || RegisterError::ReportParam { at: at.to_owned() };
        let commit: Option<String> = sqlx::query_scalar(
            "SELECT commit_id FROM register_shared_states WHERE register_id = ? AND number = ?",
        )
        .bind(self.id.to_string())
        .bind(state.0)
        .fetch_optional(&self.inner.pool)
        .await?;
        let commit = commit.ok_or_else(refused)?;
        let folders = self.service().folders()?;
        let files = folders.list(&folder.place, &commit).await;
        let files = files.map_err(|_| refused())?;
        Ok(files
            .into_iter()
            .filter(|f| is_item(&f.path) && f.regular && f.size <= BYTES_MAX)
            .map(|f| (f.path.clone(), f))
            .collect())
    }

    /// The items that differ between two states, as each was at both.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-14
    async fn differences(
        &self,
        folder: &Folder,
        from: SharedRevision,
        to: SharedRevision,
    ) -> Result<Vec<ItemDifference>, RegisterError> {
        let before = self.files_at(folder, from, "from").await?;
        let after = self.files_at(folder, to, "to").await?;
        let id_of = |files: &BTreeMap<String, FolderFile>, path: &str| {
            files.get(path).map(|file| file.file_id.clone())
        };
        let mut paths: Vec<&String> = before.keys().chain(after.keys()).collect();
        paths.sort();
        paths.dedup();
        paths.retain(|path| {
            !path.starts_with("fields/") && id_of(&before, path) != id_of(&after, path)
        });
        let mut found = Vec::new();
        for path in paths {
            let ids = [id_of(&before, path), id_of(&after, path)];
            let wanted: Vec<String> = ids.iter().flatten().cloned().collect();
            let bodies = self.bodies(folder, path, &wanted).await?;
            let [before, after] = ids.map(|id| id.and_then(|id| bodies.get(&id)).cloned());
            // Another form of the same content, or a file that was never taken in.
            let Some(id) = crate::folder_items::id_in(path).filter(|_| before != after) else {
                continue;
            };
            let mut parts = path.split('/');
            let item_kind = match (parts.next(), parts.next()) {
                (Some("elements"), _) => "element",
                (Some("relations"), _) => "relation",
                (_, kind) => match kind.and_then(PlanningKind::parse) {
                    Some(kind) => kind.as_str(),
                    None => continue,
                },
            };
            found.push(ItemDifference {
                id,
                item_kind: item_kind.to_owned(),
                before,
                after,
            });
        }
        found.sort_by_key(|difference| difference.id);
        found.truncate(REPORT_ROWS + 1);
        Ok(found)
    }
}
