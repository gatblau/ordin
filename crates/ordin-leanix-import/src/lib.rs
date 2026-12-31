//! LeanIX Import: fills a workspace's architecture register from the LeanIX workspace the person is
//! signed in to (LeanixImport.md; ADR-154).
//!
//! It reads whole types of Fact Sheets in pages, turns them into rows of the register and hands the
//! rows to the Register Service, which works out a preview. It writes nothing, in LeanIX or in the
//! register, and it logs no name, id or value of the workspace.
#![forbid(unsafe_code)]

mod error;
mod mapping;
mod reader;

pub use error::{LeanixImportError, ALL_CODES};

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ordin_leanix::{FactSheetId, LeanixAdapter, LeanixWorkspace};
use ordin_register::{ConnectorBatch, ConnectorPreview, Covers, Need, Register, RegisterService};
use ordin_types::domain::register::{ConnectorName, CoreType, RegisterAt};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Notify;

use crate::error::code;
use crate::mapping::{plan, relations_without_place, Counted, Rows, TypePlan, TYPES};
use crate::reader::{invalid, refused, Pace, Reader};

/// Rows in one import.
const ROWS_MAX: usize = 100_000;
/// One read takes at most this long.
const READ_LIMIT: Duration = Duration::from_secs(10 * 60);
/// Types without a place in the register that are counted.
const COUNTED_TYPES: usize = 40;
/// The types that are chosen before anything was imported.
const DEFAULT_TYPES: [CoreType; 4] = [
    CoreType::Application,
    CoreType::BusinessCapability,
    CoreType::ItComponent,
    CoreType::Interface,
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LeanixChoices {
    /// The LeanIX workspace's name; `None` when LeanIX is not connected.
    pub workspace: Option<String>,
    pub needs_sign_in: bool,
    pub types: Vec<TypeChoice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TypeChoice {
    pub core_type: CoreType,
    pub chosen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LeanixProgress {
    pub core_type: CoreType,
    pub read: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LeanixPreview {
    pub preview: ConnectorPreview,
    /// At most 100.
    pub not_brought: Vec<NotBrought>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NotBrought {
    pub why: NotBroughtWhy,
    /// 1–64 characters: a type, a relation or a field as LeanIX names it.
    pub name: String,
    /// 0 means that it was not counted.
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotBroughtWhy {
    TypeNotInLeanix,
    TypeHasNoPlace,
    RelationHasNoPlace,
    ParentHasNoPlace,
    OtherEndNotHere,
    ValueUnknown,
    Shortened,
}

/// The read under way.
struct UnderWay {
    progress: LeanixProgress,
    stop: Arc<Notify>,
}

pub struct LeanixImport {
    adapter: Arc<LeanixAdapter>,
    register: Arc<RegisterService>,
    under_way: Mutex<Option<UnderWay>>,
    pace: Pace,
    rows_max: usize,
    read_limit: Duration,
}

/// Ends the read when it is dropped, however the read ended.
struct Ending<'a>(&'a LeanixImport);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        *self.0.under_way() = None;
    }
}

/// What a read did, for the log.
#[derive(Default)]
struct Tally {
    requests: u32,
    rows: usize,
}

fn scope_of(workspace: &LeanixWorkspace) -> String {
    format!("{}/{}", workspace.host, workspace.workspace)
}

fn connector() -> ConnectorName {
    ConnectorName("leanix".to_owned())
}

impl LeanixImport {
    // spec: ordin-desktop/components/OrdinDesktop#DSK-CI-1
    pub fn new(adapter: Arc<LeanixAdapter>, register: Arc<RegisterService>) -> LeanixImport {
        LeanixImport {
            adapter,
            register,
            under_way: Mutex::new(None),
            pace: Pace::default(),
            rows_max: ROWS_MAX,
            read_limit: READ_LIMIT,
        }
    }

    #[cfg(feature = "test-support")]
    pub fn with_limits_for_tests(mut self, rows_max: usize, read_limit: Duration) -> LeanixImport {
        (self.rows_max, self.read_limit) = (rows_max, read_limit);
        self
    }

    fn under_way(&self) -> MutexGuard<'_, Option<UnderWay>> {
        let state = self.under_way.lock();
        state.unwrap_or_else(PoisonError::into_inner)
    }

    /// The types that can be brought in, and those that are chosen at first. No network call.
    // spec: ordin-desktop/components/LeanixImport#LXI-1
    pub async fn choices(&self, at: RegisterAt) -> Result<LeanixChoices, LeanixImportError> {
        let register = self.register.at(at, Need::Read).await?;
        let workspace = self.adapter.workspace().await?;
        let linked: HashSet<CoreType> = match &workspace {
            Some(w) => {
                let linked = register.linked_elements(&connector(), &scope_of(w)).await?;
                linked.into_iter().map(|(t, _)| t).collect()
            }
            None => HashSet::new(),
        };
        let chosen = |t: &CoreType| match linked.is_empty() {
            true => DEFAULT_TYPES.contains(t),
            false => linked.contains(t),
        };
        Ok(LeanixChoices {
            workspace: workspace.map(|w| w.workspace),
            needs_sign_in: self.adapter.needs_sign_in().await?,
            types: TYPES
                .iter()
                .map(|(core_type, _)| TypeChoice {
                    core_type: *core_type,
                    chosen: chosen(core_type),
                })
                .collect(),
        })
    }

    /// Reads the chosen types and answers what importing them would change. Writes nothing in the
    /// register's items.
    // spec: ordin-desktop/components/LeanixImport#LXI-2
    // spec: ordin-desktop/components/LeanixImport#LXI-3
    pub async fn read(
        &self,
        at: RegisterAt,
        types: Vec<CoreType>,
    ) -> Result<LeanixPreview, LeanixImportError> {
        let Some(first) = types.first().copied() else {
            return Err(LeanixImportError::of(code::NOTHING_CHOSEN));
        };
        let stop = Arc::new(Notify::new());
        {
            let mut under_way = self.under_way();
            if under_way.is_some() {
                return Err(LeanixImportError::of(code::BUSY));
            }
            *under_way = Some(UnderWay {
                progress: LeanixProgress {
                    core_type: first,
                    read: 0,
                    total: 0,
                },
                stop: Arc::clone(&stop),
            });
        }
        let _ending = Ending(self);
        let started = Instant::now();
        let mut tally = Tally::default();
        let read = tokio::select! {
            biased;
            () = stop.notified() => Err(LeanixImportError::of(code::STOPPED)),
            () = tokio::time::sleep(self.read_limit) => Err(LeanixImportError::of(code::TIMED_OUT)),
            read = self.read_all(at, &types, &mut tally) => read,
        };
        match &read {
            Ok(preview) => tracing::info!(
                requests = tally.requests,
                rows = tally.rows,
                not_brought = preview.not_brought.len(),
                duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
                "leanix_import.read"
            ),
            Err(e) => tracing::info!(code = e.code, "leanix_import.failed"),
        }
        read
    }

    /// What is being read; `None` when nothing is.
    pub fn progress(&self) -> Option<LeanixProgress> {
        self.under_way().as_ref().map(|u| u.progress)
    }

    /// Ends the read under way. Does nothing when nothing is being read.
    pub fn stop(&self) {
        if let Some(under_way) = self.under_way().as_ref() {
            under_way.stop.notify_one();
        }
    }

    async fn read_all(
        &self,
        at: RegisterAt,
        types: &[CoreType],
        tally: &mut Tally,
    ) -> Result<LeanixPreview, LeanixImportError> {
        let register = self.register.at(at, Need::Change).await?;
        let workspace = self.adapter.workspace().await?;
        let scope = scope_of(&workspace.ok_or(LeanixImportError {
            code: "LEANIX_NOT_CONNECTED",
            detail: None,
            retryable: false,
        })?);
        let progress = |plan: &TypePlan, read: usize, total: u64| {
            if let Some(under_way) = self.under_way().as_mut() {
                under_way.progress = LeanixProgress {
                    core_type: plan.core_type,
                    read: u32::try_from(read).unwrap_or(u32::MAX),
                    total: u32::try_from(total).unwrap_or(u32::MAX),
                };
            }
        };
        let mut reader = Reader {
            adapter: &self.adapter,
            pace: &self.pace,
            rows_max: self.rows_max,
            progress: &progress,
            dates: None,
            requests: 0,
            rows: 0,
        };
        let read = read_batch(&mut reader, &register, types, scope).await;
        tally.requests = reader.requests;
        let (batch, not_brought) = read?;
        tally.rows = batch.rows.len();
        let preview = register.read_change_set(batch).await?;
        Ok(LeanixPreview {
            preview,
            not_brought: not_brought.list(),
        })
    }
}

/// Everything of the chosen types as rows, and what is not brought in.
async fn read_batch(
    reader: &mut Reader<'_>,
    register: &Register,
    types: &[CoreType],
    scope: String,
) -> Result<(ConnectorBatch, Counted), LeanixImportError> {
    let model = reader.data_model().await?;
    let part = |key: &str| {
        let part = model.get("data").and_then(|d| d.get(key));
        part.and_then(Value::as_object).ok_or_else(invalid)
    };
    let (fact_sheets, relations) = (part("factSheets")?, part("relations")?);

    let mut rows = Rows::default();
    let mut plans = Vec::new();
    for (core_type, leanix) in TYPES.iter().filter(|(t, _)| types.contains(t)) {
        match plan(fact_sheets, relations, *core_type) {
            Some(plan) => plans.push(plan),
            None => rows.counted.add(NotBroughtWhy::TypeNotInLeanix, leanix, 0),
        }
    }
    if plans.is_empty() {
        return Err(LeanixImportError::of(code::NOTHING_CHOSEN));
    }

    let linked = register.linked_elements(&connector(), &scope).await?;
    let mut covers = Some(Covers::default());
    for plan in &plans {
        let mut sheets = reader.sheets(plan, None).await?;
        let held: HashSet<&str> = sheets.iter().map(|s| s.id.0.as_str()).collect();
        let missing: Vec<FactSheetId> = linked
            .iter()
            .filter(|(t, id)| *t == plan.core_type && !held.contains(id.as_str()))
            .map(|(_, id)| FactSheetId(id.clone()))
            .collect();
        match reader.still_there(plan, &missing).await? {
            Some(moved) => sheets.extend(moved),
            None => covers = None,
        }
        if let Some(covers) = &mut covers {
            covers.elements.push(plan.core_type);
            covers.relations.extend(plan.covers());
        }
        rows.add(plan, &sheets, reader.dates.unwrap_or(false));
    }

    let has_place = |name: &str| TYPES.iter().any(|(_, leanix)| *leanix == name);
    let others = fact_sheets.keys().filter(|name| !has_place(name));
    for name in others.take(COUNTED_TYPES) {
        match reader.total(name).await {
            Ok(0) => {}
            Ok(total) => {
                let total = usize::try_from(total).unwrap_or(usize::MAX);
                rows.counted.add(NotBroughtWhy::TypeHasNoPlace, name, total);
            }
            Err(e) if refused(&e) => {}
            Err(e) => return Err(e),
        }
    }
    for name in relations_without_place(relations, &plans) {
        let why = NotBroughtWhy::RelationHasNoPlace;
        rows.counted.add(why, name, 0);
    }
    rows.count_missing_ends(&linked.into_iter().map(|(_, id)| id).collect());
    let batch = ConnectorBatch {
        connector: connector(),
        scope,
        rows: rows.rows,
        covers: covers.unwrap_or_default(),
    };
    Ok((batch, rows.counted))
}
