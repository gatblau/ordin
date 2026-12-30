//! Reading a LeanIX workspace in pages, one request at a time (LXI-3, LXI-4, LXI-7).

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use ordin_leanix::{
    BulkFactSheet, BulkPage, BulkRead, BulkRelation, FactSheetId, GraphqlName, LeanixAdapter,
    LeanixError,
};
use serde_json::Value;
use tokio::time::Instant;

use crate::error::{code, LeanixImportError};
use crate::mapping::TypePlan;

/// Fact Sheets in one page; halved when a page is too large, never below the second number.
const PAGE: u32 = 500;
const PAGE_MIN: u32 = 25;
/// Ids in one question by id.
const IDS: usize = 500;
/// The time between the starts of two requests.
pub(crate) const SPACING: Duration = Duration::from_millis(200);

/// When the last request started. It is held while a request is under way, so there is one at a time,
/// also when a read that was stopped is followed by another.
pub(crate) type Pace = Arc<tokio::sync::Mutex<Option<Instant>>>;

fn name(name: &str) -> GraphqlName {
    GraphqlName(name.to_owned())
}

/// True when LeanIX refused this one question, and not the person, the sign-in or the connection.
pub(crate) fn refused(e: &LeanixImportError) -> bool {
    matches!(
        e.code,
        "LEANIX_GRAPHQL_ERROR"
            | "LEANIX_RESPONSE_INVALID"
            | "LEANIX_ARGUMENT_INVALID"
            | "LEANIX_REQUEST_REFUSED"
            | "LEANIX_ACCESS_DENIED"
            | "LEANIX_NOT_FOUND"
            | "LEANIX_TOO_LARGE"
    )
}

pub(crate) struct Reader<'a> {
    pub adapter: &'a Arc<LeanixAdapter>,
    pub pace: &'a Pace,
    pub rows_max: usize,
    /// Told the type, the number read and the total after each page.
    pub progress: &'a (dyn Fn(&TypePlan, usize, u64) + Sync),
    /// Whether this LeanIX knows the dates of a relation; `None` until the first page with relations.
    pub dates: Option<bool>,
    pub requests: u32,
    pub rows: usize,
}

impl Reader<'_> {
    /// Sends one request, `SPACING` after the start of the one before. It runs to its end in a task of
    /// its own even when the read is stopped, so a pass that is just being renewed is never lost.
    // spec: ordin-desktop/components/LeanixImport#LXI-3
    async fn ask<T, F>(
        &mut self,
        question: impl FnOnce(Arc<LeanixAdapter>) -> F,
    ) -> Result<T, LeanixImportError>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, LeanixError>> + Send + 'static,
    {
        let mut last = Arc::clone(self.pace).lock_owned().await;
        if let Some(last) = *last {
            tokio::time::sleep_until(last + SPACING).await;
        }
        *last = Some(Instant::now());
        self.requests += 1;
        let question = question(Arc::clone(self.adapter));
        let asked = tokio::spawn(async move {
            let answer = question.await;
            drop(last);
            answer
        });
        match asked.await {
            Ok(answer) => Ok(answer?),
            Err(_) => Err(LeanixImportError {
                code: "LEANIX_UNAVAILABLE",
                detail: None,
                retryable: true,
            }),
        }
    }

    pub async fn data_model(&mut self) -> Result<Value, LeanixImportError> {
        self.ask(|a| async move { a.data_model().await }).await
    }

    /// How many Fact Sheets of a type there are.
    pub async fn total(&mut self, leanix: &str) -> Result<u64, LeanixImportError> {
        let req = BulkRead {
            fs_type: name(leanix),
            ids: None,
            fields: Vec::new(),
            relations: Vec::new(),
            lifecycle: false,
            relation_dates: false,
            first: 1,
            after: None,
        };
        let page = self.ask(|a| async move { a.bulk_page(&req).await }).await?;
        Ok(page.total)
    }

    /// Every Fact Sheet of the type, or those of `ids`; one met twice is taken as read last.
    pub async fn sheets(
        &mut self,
        plan: &TypePlan,
        ids: Option<&[FactSheetId]>,
    ) -> Result<Vec<BulkFactSheet>, LeanixImportError> {
        let relations = plan.relations.iter().map(|(relation, described)| {
            let fields = if *described {
                vec![name("description")]
            } else {
                Vec::new()
            };
            BulkRelation {
                name: name(relation),
                fields,
            }
        });
        let fields = ["description"].iter().chain(&plan.fields);
        let mut req = BulkRead {
            fs_type: name(plan.leanix),
            ids: ids.map(<[FactSheetId]>::to_vec),
            fields: fields.map(|f| name(f)).collect(),
            relations: relations.collect(),
            lifecycle: plan.lifecycle,
            relation_dates: false,
            first: PAGE,
            after: None,
        };
        let mut sheets: Vec<BulkFactSheet> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        loop {
            let mut page = self.page(&mut req).await?;
            self.whole_lists(&req, &mut page).await?;
            for sheet in page.items {
                match at.get(&sheet.id.0) {
                    Some(n) => sheets[*n] = sheet,
                    None => {
                        at.insert(sheet.id.0.clone(), sheets.len());
                        sheets.push(sheet);
                    }
                }
            }
            if ids.is_none() {
                (self.progress)(plan, sheets.len(), page.total);
            }
            match page.next {
                None => return Ok(sheets),
                // The same place again would be read for ever.
                next if next == req.after => return Err(invalid()),
                next => req.after = next,
            }
        }
    }

    async fn page(&mut self, req: &mut BulkRead) -> Result<BulkPage, LeanixImportError> {
        loop {
            let related = !req.relations.is_empty();
            req.relation_dates = related && self.dates.unwrap_or(true);
            let asked = req.clone();
            let page = self.ask(|a| async move { a.bulk_page(&asked).await }).await;
            match page {
                Ok(page) => {
                    if related && self.dates.is_none() {
                        self.dates = Some(true);
                    }
                    return Ok(page);
                }
                Err(e) if e.code == "LEANIX_TOO_LARGE" && req.first > PAGE_MIN => {
                    req.first = (req.first / 2).max(PAGE_MIN);
                }
                Err(e) if e.code == "LEANIX_GRAPHQL_ERROR" && related && self.dates.is_none() => {
                    self.dates = Some(false);
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Reads whole each relation list the page cut short, and counts the rows the page gives.
    async fn whole_lists(
        &mut self,
        req: &BulkRead,
        page: &mut BulkPage,
    ) -> Result<(), LeanixImportError> {
        for sheet in &mut page.items {
            self.rows += 1;
            for relation in &req.relations {
                let Some(list) = sheet.relations.get_mut(&relation.name.0) else {
                    continue;
                };
                if list.total > list.ends.len() as u64 {
                    let first = u32::try_from(list.total).unwrap_or(u32::MAX);
                    let (id, fs_type) = (sheet.id.clone(), req.fs_type.clone());
                    let (relation, dates) = (relation.clone(), req.relation_dates);
                    let whole = self
                        .ask(|a| async move {
                            a.bulk_relation(&id, &fs_type, &relation, dates, first)
                                .await
                        })
                        .await?;
                    if whole.total > whole.ends.len() as u64 {
                        return Err(invalid());
                    }
                    *list = whole;
                }
                self.rows += list.ends.len();
            }
            if self.rows > self.rows_max {
                return Err(LeanixImportError::of(code::TOO_LARGE));
            }
        }
        Ok(())
    }

    /// Asks by id for linked Fact Sheets that no page held. `None` when the answer cannot be relied on,
    /// so nothing may be reported as gone.
    // spec: ordin-desktop/components/LeanixImport#LXI-7
    pub async fn still_there(
        &mut self,
        plan: &TypePlan,
        missing: &[FactSheetId],
    ) -> Result<Option<Vec<BulkFactSheet>>, LeanixImportError> {
        let mut found = Vec::new();
        for ids in missing.chunks(IDS) {
            let asked: HashSet<&str> = ids.iter().map(|id| id.0.as_str()).collect();
            match self.sheets(plan, Some(ids)).await {
                Ok(sheets) if sheets.iter().all(|s| asked.contains(s.id.0.as_str())) => {
                    found.extend(sheets);
                }
                Ok(_) => return Ok(None),
                Err(e) if refused(&e) => return Ok(None),
                Err(e) => return Err(e),
            }
        }
        Ok(Some(found))
    }
}

pub(crate) fn invalid() -> LeanixImportError {
    LeanixImportError {
        code: "LEANIX_RESPONSE_INVALID",
        detail: None,
        retryable: false,
    }
}
