// One kept dashboard (SM-DB-4): its newest report — the report of the last of its `refresh_runs` that has
// one — and **Refresh** (`dashboards.refresh`). Read with `dashboards.list`, `reports.list` and
// `reports.get`, again on each `workspace_changed`, so a refresh's report shows once it is made.
//
// When the backend answers `dashboards.newest_report`, the report is read from it instead, with who
// refreshed it when it came from the team (SM-TW-SY-10).
//
// spec: ordin-desktop/components/ScreensModule#SM-DB-4
// spec: ordin-desktop/components/ScreensModule#SM-TW-SY-10
import type { BackendHandle } from '../../backend/backend';
import type { Dashboard, ReportSection, ReportSummary, ServiceError } from '../../service-api/types.gen';

/** The report drawn: `refreshed_by` is a colleague's login for a report got from the team, else null. */
export interface ShownReport {
  title: string;
  as_of: string;
  parts: ReportSection[];
  refreshed_by: string | null;
}

/** The newest report among `reports` made by one of the dashboard's runs; `null` when none is made yet. */
export function newestReportOf(dashboard: Pick<Dashboard, 'refresh_runs'>, reports: readonly ReportSummary[]): ReportSummary | null {
  for (let i = dashboard.refresh_runs.length - 1; i >= 0; i--) {
    const found = reports.find((r) => r.run_id === dashboard.refresh_runs[i]);
    if (found !== undefined) return found;
  }
  return null;
}

export class DashboardPage {
  dashboard = $state.raw<Dashboard | null>(null);
  report = $state.raw<ShownReport | null>(null);
  error = $state.raw<ServiceError | null>(null);
  loaded = $state(false);
  refreshing = $state(false);
  readonly dashboardId: string;
  readonly #handle: Pick<BackendHandle, 'call'>;
  readonly #workspaceId: string;

  /** False when the backend does not answer `reports.*` (SM-UP-1): no report is drawn. */
  readonly #readsReports: boolean;
  /** True when the backend answers `dashboards.newest_report` (SM-TW-SY-10). */
  readonly #readsNewest: boolean;
  #reportId: string | null = null;

  constructor(handle: Pick<BackendHandle, 'call'>, workspaceId: string, dashboardId: string, readsReports = true, readsNewest = false) {
    this.#readsReports = readsReports;
    this.#readsNewest = readsNewest;
    this.#handle = handle;
    this.#workspaceId = workspaceId;
    this.dashboardId = dashboardId;
  }

  async load(): Promise<void> {
    if (this.#readsNewest && (await this.#loadNewest())) return;
    const [list, reports] = await Promise.all([
      this.#handle.call('dashboards.list', { workspace_id: this.#workspaceId }),
      this.#readsReports ? this.#handle.call('reports.list', { workspace_id: this.#workspaceId }) : Promise.resolve(null),
    ]);
    this.loaded = true;
    if (list.kind === 'error') {
      this.error = list.error;
      return;
    }
    this.dashboard = list.result.items.find((d) => d.id === this.dashboardId) ?? null;
    if (this.dashboard === null) {
      this.error = null;
      this.report = null;
      return;
    }
    if (reports === null) return;
    if (reports.kind === 'error') {
      this.error = reports.error;
      return;
    }
    const newest = newestReportOf(this.dashboard, reports.result.items);
    if (newest === null) {
      this.error = null;
      this.report = null;
      return;
    }
    if (this.#reportId === newest.id) return;
    const got = await this.#handle.call('reports.get', { report_id: newest.id });
    if (got.kind === 'error') {
      this.error = got.error;
      return;
    }
    this.error = null;
    this.#reportId = newest.id;
    this.report = { title: got.result.title, as_of: got.result.as_of, parts: got.result.parts, refreshed_by: null };
  }

  /**
   * SM-TW-SY-10: the dashboard from `dashboards.list`, its report from `dashboards.newest_report`. False
   * when the backend turns out not to answer the command, so the page reads as SM-DB-4 says.
   */
  async #loadNewest(): Promise<boolean> {
    const [list, newest] = await Promise.all([
      this.#handle.call('dashboards.list', { workspace_id: this.#workspaceId }),
      this.#handle.call('dashboards.newest_report', { dashboard_id: this.dashboardId }),
    ]);
    if (newest.kind === 'error' && newest.error.code === 'SVC_NOT_IN_THIS_VERSION') return false;
    this.loaded = true;
    if (list.kind === 'error') {
      this.error = list.error;
      return true;
    }
    this.dashboard = list.result.items.find((d) => d.id === this.dashboardId) ?? null;
    if (this.dashboard === null || (newest.kind === 'error' && newest.error.code === 'JRNL_NOT_FOUND')) {
      // The dashboard is gone: dashboard-gone is drawn.
      this.dashboard = null;
      this.error = null;
      this.report = null;
      return true;
    }
    if (newest.kind === 'error') {
      this.error = newest.error;
      return true;
    }
    this.error = null;
    const report = newest.result.report ?? null;
    this.report = report === null ? null : { title: report.title, as_of: report.as_of, parts: report.parts, refreshed_by: report.refreshed_by ?? null };
    return true;
  }

  /** `dashboards.refresh`; true once the refresh has started. */
  async refresh(): Promise<boolean> {
    if (this.refreshing) return false;
    this.refreshing = true;
    const out = await this.#handle.call('dashboards.refresh', { workspace_id: this.#workspaceId, dashboard_id: this.dashboardId });
    this.refreshing = false;
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    this.error = null;
    return true;
  }
}
