//! Reports and dashboards (JournalAndArtefactStore.md Internal Logic 12; ADR-067).

use ordin_types::common::InputUsed;
use ordin_types::domain::runs::{Dashboard, DashboardSource, Report};
use ordin_types::{Cursor, DashboardId, Page, ReportId, RunId, WorkspaceId};

use crate::codec;
use crate::db::{self, Arg, Conditions, DbRow, Tx};
use crate::error::JournalError;
use crate::journal::{check_event, Journal};
use crate::records::{add_keyset, page_of, page_probe};
use crate::types::{NewDashboard, ReportSummary, TeamReport};
use crate::validate;

/// A dashboard keeps at most this many refresh runs; the oldest are dropped (Internal Logic 12.3).
const MAX_REFRESH_RUNS: usize = 1_000;

const REPORT_COLUMNS: &str = "{s:id}, {s:workspace_id}, {s:run_id}, title, {t:as_of}, {s:parts}";

fn report_from(row: &DbRow) -> Result<Report, JournalError> {
    Ok(Report {
        id: ReportId(codec::uuid(&row.text(0)?)?),
        workspace_id: WorkspaceId(codec::uuid(&row.text(1)?)?),
        run_id: RunId(codec::uuid(&row.text(2)?)?),
        title: row.text(3)?,
        as_of: codec::ts(&row.text(4)?)?,
        parts: codec::from_json(&row.text(5)?)?,
    })
}

/// The longest dashboard name (`dashboards.name`).
const MAX_DASHBOARD_NAME: usize = 80;

/// JA-TD-2: `name`, or the first of "name (2)", "name (3)" and onwards not in `taken`, each cut to
/// 80 characters.
fn free_name(name: &str, taken: &[String]) -> String {
    let whole = name.to_owned();
    if !taken.contains(&whole) {
        return whole;
    }
    let mut n = 2u32;
    loop {
        let suffix = format!(" ({n})");
        let room = MAX_DASHBOARD_NAME.saturating_sub(suffix.chars().count());
        let candidate: String = name.chars().take(room).collect::<String>() + &suffix;
        if !taken.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

const DASHBOARD_COLUMNS: &str =
    "{s:id}, {s:workspace_id}, name, {s:made_by}, {s:inputs}, {s:refresh_runs}, {t:kept_at}";

fn dashboard_from(row: &DbRow) -> Result<Dashboard, JournalError> {
    Ok(Dashboard {
        id: DashboardId(codec::uuid(&row.text(0)?)?),
        workspace_id: WorkspaceId(codec::uuid(&row.text(1)?)?),
        name: row.text(2)?,
        made_by: codec::from_json(&row.text(3)?)?,
        inputs: codec::from_json(&row.text(4)?)?,
        refresh_runs: codec::from_json(&row.text(5)?)?,
        kept_at: codec::ts(&row.text(6)?)?,
    })
}

impl Journal {
    /// The caller builds the 2C `Report`, including its `ReportId`.
    pub async fn store_report(&self, report: Report) -> Result<(), JournalError> {
        let whole = serde_json::to_string(&report).map_err(|_| JournalError::Unavailable)?;
        validate::report(&report.title, &report.parts, whole.len())?;
        let _writer = self.inner.write_lock.lock().await;
        let stored = db::execute(
            &self.inner.store,
            "INSERT INTO reports (id, workspace_id, run_id, title, as_of, parts, recorded_at) \
             VALUES ($1{uuid}, $2{uuid}, $3{uuid}, $4, $5{ts}, $6{json}, $7{ts})",
            &[
                Arg::Text(report.id.to_string()),
                Arg::Text(report.workspace_id.to_string()),
                Arg::Text(report.run_id.to_string()),
                Arg::Text(report.title.clone()),
                Arg::Text(report.as_of.to_wire()),
                Arg::Text(codec::to_json(&report.parts)?),
                Arg::Text(self.now().to_wire()),
            ],
        )
        .await;
        match stored {
            Ok(_) => Ok(()),
            // `reports.run_id` is unique: a run has one report. A `ReportId` is minted per report,
            // so a reused id does not reach this arm.
            Err(e) if db::is_unique_violation(&e) => Err(JournalError::Invalid {
                code: "REPORT_RUN_HAS_REPORT",
            }),
            Err(e) => Err(e.into()),
        }
    }

    pub async fn report(&self, id: ReportId) -> Result<Report, JournalError> {
        db::fetch_optional(
            &self.inner.store,
            &format!("SELECT {REPORT_COLUMNS} FROM reports WHERE id = $1{{uuid}}"),
            &[Arg::Text(id.to_string())],
        )
        .await?
        .map(|row| report_from(&row))
        .transpose()?
        .ok_or(JournalError::NotFound)
    }

    pub async fn report_for_run(&self, run_id: RunId) -> Result<Option<Report>, JournalError> {
        db::fetch_optional(
            &self.inner.store,
            &format!("SELECT {REPORT_COLUMNS} FROM reports WHERE run_id = $1{{uuid}}"),
            &[Arg::Text(run_id.to_string())],
        )
        .await?
        .map(|row| report_from(&row))
        .transpose()
    }

    /// Newest first by `(as_of DESC, id DESC)`, the order of index `reports_workspace`.
    pub async fn list_reports(
        &self,
        workspace_id: WorkspaceId,
        cursor: Option<Cursor>,
    ) -> Result<Page<ReportSummary>, JournalError> {
        let mut conditions = Conditions::default();
        conditions.add(
            "workspace_id = #1{uuid}",
            vec![Arg::Text(workspace_id.to_string())],
        );
        add_keyset(&mut conditions, cursor.as_ref(), "as_of", "id", "{uuid}")?;
        let sql = format!(
            "SELECT {{s:id}}, {{s:run_id}}, title, {{t:as_of}} FROM reports{} \
             ORDER BY as_of DESC, id DESC LIMIT ${}",
            conditions.sql(),
            conditions.next()
        );
        let mut args = conditions.args;
        args.push(Arg::Int(page_probe()));
        let rows = db::fetch_all(&self.inner.store, &sql, &args).await?;
        let items = rows
            .iter()
            .map(|row| {
                Ok(ReportSummary {
                    id: ReportId(codec::uuid(&row.text(0)?)?),
                    run_id: RunId(codec::uuid(&row.text(1)?)?),
                    title: row.text(2)?,
                    as_of: codec::ts(&row.text(3)?)?,
                })
            })
            .collect::<Result<Vec<_>, JournalError>>()?;
        Ok(page_of(items, |r| (r.as_of, r.id.0)))
    }

    pub async fn keep_dashboard(&self, new: NewDashboard) -> Result<Dashboard, JournalError> {
        ordin_types::text::check_len(&new.name, 1, 80, "REPORT_DASHBOARD_NAME_DUPLICATE")?;
        validate::inputs(&new.inputs)?;
        if self.report_for_run(new.run_id).await?.is_none() {
            return Err(JournalError::NotFound);
        }
        let dashboard = Dashboard {
            id: DashboardId(uuid::Uuid::now_v7()),
            workspace_id: new.workspace_id,
            name: new.name,
            made_by: new.made_by,
            inputs: new.inputs,
            refresh_runs: vec![new.run_id],
            kept_at: self.now(),
        };
        let _writer = self.inner.write_lock.lock().await;
        let kept = db::execute(
            &self.inner.store,
            "INSERT INTO dashboards (id, workspace_id, name, made_by, inputs, refresh_runs, kept_at) \
             VALUES ($1{uuid}, $2{uuid}, $3, $4{json}, $5{json}, $6{json}, $7{ts})",
            &[
                Arg::Text(dashboard.id.to_string()),
                Arg::Text(dashboard.workspace_id.to_string()),
                Arg::Text(dashboard.name.clone()),
                Arg::Text(codec::to_json(&dashboard.made_by)?),
                Arg::Text(codec::to_json(&dashboard.inputs)?),
                Arg::Text(codec::to_json(&dashboard.refresh_runs)?),
                Arg::Text(dashboard.kept_at.to_wire()),
            ],
        )
        .await;
        match kept {
            Ok(_) => Ok(dashboard),
            Err(e) if db::is_unique_violation(&e) => {
                Err(JournalError::invalid("REPORT_DASHBOARD_NAME_DUPLICATE"))
            }
            Err(e) => Err(e.into()),
        }
    }

    pub async fn add_dashboard_refresh(
        &self,
        id: DashboardId,
        run_id: RunId,
    ) -> Result<Dashboard, JournalError> {
        // Internal Logic 12.3 as amended (January 2026): the refresh run was only just submitted, so
        // its report does not exist yet; the dashboard shows the newest refresh run that has one.
        // spec: ordin-desktop/components/JournalAndArtefactStore#JA-DB-1
        let _writer = self.inner.write_lock.lock().await;
        let mut dashboard = self.dashboard(id).await?.ok_or(JournalError::NotFound)?;
        dashboard.refresh_runs.push(run_id);
        if dashboard.refresh_runs.len() > MAX_REFRESH_RUNS {
            let surplus = dashboard.refresh_runs.len() - MAX_REFRESH_RUNS;
            dashboard.refresh_runs.drain(..surplus);
        }
        db::execute(
            &self.inner.store,
            "UPDATE dashboards SET refresh_runs = $1{json} WHERE id = $2{uuid}",
            &[
                Arg::Text(codec::to_json(&dashboard.refresh_runs)?),
                Arg::Text(id.to_string()),
            ],
        )
        .await?;
        Ok(dashboard)
    }

    pub async fn remove_dashboard(&self, id: DashboardId) -> Result<(), JournalError> {
        let _writer = self.inner.write_lock.lock().await;
        let removed = db::execute(
            &self.inner.store,
            "DELETE FROM dashboards WHERE id = $1{uuid}",
            &[Arg::Text(id.to_string())],
        )
        .await?;
        if removed == 0 {
            return Err(JournalError::NotFound);
        }
        Ok(())
    }

    /// Newest first by `(kept_at DESC, id DESC)` *(order chosen here; Pagination.md lists none)*.
    pub async fn list_dashboards(
        &self,
        workspace_id: WorkspaceId,
        cursor: Option<Cursor>,
    ) -> Result<Page<Dashboard>, JournalError> {
        let mut conditions = Conditions::default();
        conditions.add(
            "workspace_id = #1{uuid}",
            vec![Arg::Text(workspace_id.to_string())],
        );
        add_keyset(&mut conditions, cursor.as_ref(), "kept_at", "id", "{uuid}")?;
        let sql = format!(
            "SELECT {DASHBOARD_COLUMNS} FROM dashboards{} ORDER BY kept_at DESC, id DESC LIMIT ${}",
            conditions.sql(),
            conditions.next()
        );
        let mut args = conditions.args;
        args.push(Arg::Int(page_probe()));
        let rows = db::fetch_all(&self.inner.store, &sql, &args).await?;
        let items = rows
            .iter()
            .map(dashboard_from)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(page_of(items, |d: &Dashboard| (d.kept_at, d.id.0)))
    }

    /// Keeps a dashboard got from the team (JA-TD-2): a new one when `dashboard` is `None`, else
    /// its name, `made_by` and `inputs` replaced. A name another dashboard of the workspace holds
    /// gets " (2)", " (3)" and onwards. `report` is upserted as its team report, or that row
    /// deleted when `None`. Appends `dashboard_changed` (JA-TD-1).
    // spec: ordin-desktop/components/JournalAndArtefactStore#JA-TD-2
    pub async fn keep_team_dashboard(
        &self,
        workspace_id: WorkspaceId,
        dashboard: Option<DashboardId>,
        name: String,
        made_by: DashboardSource,
        inputs: Vec<InputUsed>,
        report: Option<TeamReport>,
    ) -> Result<Dashboard, JournalError> {
        ordin_types::text::check_len(
            &name,
            1,
            MAX_DASHBOARD_NAME,
            "REPORT_DASHBOARD_NAME_DUPLICATE",
        )?;
        validate::inputs(&inputs)?;
        if let Some(r) = &report {
            let whole = serde_json::to_string(r).map_err(|_| JournalError::Unavailable)?;
            validate::report(&r.title, &r.parts, whole.len())?;
            let len = r.refreshed_by.chars().count();
            if !(1..=39).contains(&len) {
                return Err(JournalError::invalid("JRNL_ENTRY_INVALID"));
            }
        }
        let _writer = self.inner.write_lock.lock().await;
        let mut tx = Tx::begin(&self.inner.store).await?;
        let existing = match dashboard {
            Some(id) => Some(
                tx.fetch_optional(
                    &format!("SELECT {DASHBOARD_COLUMNS} FROM dashboards WHERE id = $1{{uuid}}"),
                    &[Arg::Text(id.to_string())],
                )
                .await?
                .map(|row| dashboard_from(&row))
                .transpose()?
                .ok_or(JournalError::NotFound)?,
            ),
            None => None,
        };
        let taken: Vec<String> = tx
            .fetch_all(
                "SELECT name FROM dashboards WHERE workspace_id = $1{uuid} AND id <> $2{uuid}",
                &[
                    Arg::Text(workspace_id.to_string()),
                    Arg::Text(
                        existing
                            .as_ref()
                            .map(|d| d.id.to_string())
                            .unwrap_or_else(|| uuid::Uuid::nil().to_string()),
                    ),
                ],
            )
            .await?
            .iter()
            .map(|row| row.text(0))
            .collect::<Result<_, _>>()?;
        let name = free_name(&name, &taken);
        let kept = match existing {
            Some(mut d) => {
                d.name = name;
                d.made_by = made_by;
                d.inputs = inputs;
                tx.execute(
                    "UPDATE dashboards SET name = $1, made_by = $2{json}, inputs = $3{json} \
                     WHERE id = $4{uuid}",
                    &[
                        Arg::Text(d.name.clone()),
                        Arg::Text(codec::to_json(&d.made_by)?),
                        Arg::Text(codec::to_json(&d.inputs)?),
                        Arg::Text(d.id.to_string()),
                    ],
                )
                .await?;
                d
            }
            None => {
                let d = Dashboard {
                    id: DashboardId(uuid::Uuid::now_v7()),
                    workspace_id,
                    name,
                    made_by,
                    inputs,
                    refresh_runs: Vec::new(),
                    kept_at: self.now(),
                };
                tx.execute(
                    "INSERT INTO dashboards (id, workspace_id, name, made_by, inputs, refresh_runs, kept_at) \
                     VALUES ($1{uuid}, $2{uuid}, $3, $4{json}, $5{json}, $6{json}, $7{ts})",
                    &[
                        Arg::Text(d.id.to_string()),
                        Arg::Text(d.workspace_id.to_string()),
                        Arg::Text(d.name.clone()),
                        Arg::Text(codec::to_json(&d.made_by)?),
                        Arg::Text(codec::to_json(&d.inputs)?),
                        Arg::Text(codec::to_json(&d.refresh_runs)?),
                        Arg::Text(d.kept_at.to_wire()),
                    ],
                )
                .await?;
                d
            }
        };
        match report {
            Some(r) => {
                tx.execute(
                    "INSERT INTO team_dashboard_reports (dashboard_id, title, as_of, parts, refreshed_by, got_at) \
                     VALUES ($1{uuid}, $2, $3{ts}, $4{json}, $5, $6{ts}) \
                     ON CONFLICT (dashboard_id) DO UPDATE SET title = excluded.title, \
                     as_of = excluded.as_of, parts = excluded.parts, \
                     refreshed_by = excluded.refreshed_by, got_at = excluded.got_at",
                    &[
                        Arg::Text(kept.id.to_string()),
                        Arg::Text(r.title),
                        Arg::Text(r.as_of.to_wire()),
                        Arg::Text(codec::to_json(&r.parts)?),
                        Arg::Text(r.refreshed_by),
                        Arg::Text(self.now().to_wire()),
                    ],
                )
                .await?;
            }
            None => {
                tx.execute(
                    "DELETE FROM team_dashboard_reports WHERE dashboard_id = $1{uuid}",
                    &[Arg::Text(kept.id.to_string())],
                )
                .await?;
            }
        }
        const KIND: &str = "dashboard_changed";
        let data =
            serde_json::json!({ "workspace_id": kept.workspace_id, "dashboard_id": kept.id });
        let text = check_event(KIND, &data)?;
        let event = match self.append_in_tx(&mut tx, KIND, data, text).await {
            Ok(event) => event,
            Err(error) => return Err(self.append_failed(KIND, error)),
        };
        tx.commit().await?;
        self.published(event).await;
        Ok(kept)
    }

    /// A dashboard's team report, `None` when it has none (JA-TD-2).
    // spec: ordin-desktop/components/JournalAndArtefactStore#JA-TD-2
    pub async fn team_dashboard_report(
        &self,
        id: DashboardId,
    ) -> Result<Option<TeamReport>, JournalError> {
        db::fetch_optional(
            &self.inner.store,
            "SELECT title, {t:as_of}, {s:parts}, refreshed_by FROM team_dashboard_reports \
             WHERE dashboard_id = $1{uuid}",
            &[Arg::Text(id.to_string())],
        )
        .await?
        .map(|row| {
            Ok(TeamReport {
                title: row.text(0)?,
                as_of: codec::ts(&row.text(1)?)?,
                parts: codec::from_json(&row.text(2)?)?,
                refreshed_by: row.text(3)?,
            })
        })
        .transpose()
    }

    /// The report a dashboard shows and exports (JA-TD-3): the newer, by `as_of`, of the report of
    /// the last of its `refresh_runs` that has one and its team report. `Ok(None)` when it has
    /// neither. A report made here comes back with `refreshed_by` empty.
    // spec: ordin-desktop/components/JournalAndArtefactStore#JA-TD-3
    pub async fn newest_dashboard_report(
        &self,
        id: DashboardId,
    ) -> Result<Option<TeamReport>, JournalError> {
        let dashboard = self.dashboard(id).await?.ok_or(JournalError::NotFound)?;
        let mut here = None;
        for run_id in dashboard.refresh_runs.iter().rev() {
            if let Some(report) = self.report_for_run(*run_id).await? {
                here = Some(TeamReport::from_report(report, String::new()));
                break;
            }
        }
        let team = self.team_dashboard_report(id).await?;
        Ok(match (here, team) {
            (Some(h), Some(t)) => Some(if t.as_of > h.as_of { t } else { h }),
            (h, t) => h.or(t),
        })
    }

    /// One dashboard by id; `Ok(None)` when absent (SA-CLOSE-01, K6).
    // spec: ordin-desktop/components/JournalAndArtefactStore#SA-CLOSE-01
    pub async fn dashboard(&self, id: DashboardId) -> Result<Option<Dashboard>, JournalError> {
        db::fetch_optional(
            &self.inner.store,
            &format!("SELECT {DASHBOARD_COLUMNS} FROM dashboards WHERE id = $1{{uuid}}"),
            &[Arg::Text(id.to_string())],
        )
        .await?
        .map(|row| dashboard_from(&row))
        .transpose()
    }

    /// Removes reports, dashboards and minutes of a removed workspace (04 Data Lifecycle).
    pub async fn forget_workspace(&self, workspace_id: WorkspaceId) -> Result<u64, JournalError> {
        let _writer = self.inner.write_lock.lock().await;
        let mut tx = Tx::begin(&self.inner.store).await?;
        let args = [Arg::Text(workspace_id.to_string())];
        let dashboards = tx
            .execute(
                "DELETE FROM dashboards WHERE workspace_id = $1{uuid}",
                &args,
            )
            .await?;
        let reports = tx
            .execute("DELETE FROM reports WHERE workspace_id = $1{uuid}", &args)
            .await?;
        // spec: ordin-desktop/components/JournalAndArtefactStore#JA-MIN-3
        let minutes = tx
            .execute("DELETE FROM minutes WHERE workspace_id = $1{uuid}", &args)
            .await?;
        tx.commit().await?;
        Ok(dashboards + reports + minutes)
    }

    /// The last run of every dashboard's `refresh_runs`: their reports are never pruned
    /// (Internal Logic 14.3.4).
    pub(crate) async fn shown_report_runs(&self) -> Result<Vec<String>, JournalError> {
        let rows = db::fetch_all(
            &self.inner.store,
            "SELECT {s:refresh_runs} FROM dashboards",
            &[],
        )
        .await?;
        let mut runs = Vec::with_capacity(rows.len());
        for row in &rows {
            let refresh: Vec<RunId> = codec::from_json(&row.text(0)?)?;
            if let Some(last) = refresh.last() {
                runs.push(last.to_string());
            }
        }
        runs.sort();
        runs.dedup();
        Ok(runs)
    }

    /// Removes `run_ids` from every dashboard's `refresh_runs` (Internal Logic 14.4).
    pub(crate) async fn drop_refresh_runs(
        &self,
        tx: &mut Tx,
        run_ids: &[RunId],
    ) -> Result<(), JournalError> {
        let rows = tx
            .fetch_all("SELECT {s:id}, {s:refresh_runs} FROM dashboards", &[])
            .await?;
        for row in &rows {
            let refresh: Vec<RunId> = codec::from_json(&row.text(1)?)?;
            let kept: Vec<RunId> = refresh
                .iter()
                .copied()
                .filter(|r| !run_ids.contains(r))
                .collect();
            if kept.len() != refresh.len() {
                tx.execute(
                    "UPDATE dashboards SET refresh_runs = $1{json} WHERE id = $2{uuid}",
                    &[Arg::Text(codec::to_json(&kept)?), Arg::Text(row.text(0)?)],
                )
                .await?;
            }
        }
        Ok(())
    }
}
