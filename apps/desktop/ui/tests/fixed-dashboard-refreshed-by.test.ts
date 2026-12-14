// @vitest-environment happy-dom
// A got dashboard's line and its replaced entry (ScreensModule.md SM-TW-SY-10, SM-TW-SY-11; ADR-141
// revision 0.99.2): the dashboard's screen reads `dashboards.newest_report` and says who refreshed a report
// got from the team; an older backend is read as SM-DB-4 says; a dashboard's replaced entry has its verb.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { startApp } from '../src/lib/app/bootstrap';
import { i18n, stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { DashboardPage } from '../src/lib/views/fixed/dashboard-page.svelte';
import Dashboards from '../src/lib/views/fixed/Dashboards.svelte';
import { activityLine, changeVerb } from '../src/lib/views/fixed/team-workspace.svelte';
import { err, FakeTransport, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { loadWindowCatalogue } from './support/ssr';
import { entry } from './team-workspace-support';

beforeAll(loadWindowCatalogue);

const WS = '0192f0a1-7c3e-7b2a-9d41-5e6f7a8b9c0d';
const D = uid('dash');
const RUN = uid('run');
const REP = uid('rep');
const AT = '2026-12-12T14:05:00.000Z';
const GROUPS = [...R1_GROUPS, 'reports', 'runs'];
const dashboard = { id: D, workspace_id: WS, name: 'Supplier spend', made_by: { kind: 'conversation' }, inputs: [], refresh_runs: [RUN], kept_at: AT };
const parts = [{ heading: 'Spend', sources: [], data: { kind: 'table', columns: [{ name: 'Supplier', column_type: 'text' }], rows: [['Acme']] } }];
const newest = (refreshedBy: string | null) => ok({ report: { title: 'Supplier spend', as_of: AT, parts, refreshed_by: refreshedBy } });

let drawn: { target: HTMLElement; part: ReturnType<typeof mount> } | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn.part);
  drawn?.target.remove();
  drawn = null;
  document.body.innerHTML = '';
});

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

const words = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();

async function screen(setup: (tr: FakeTransport) => void): Promise<{ app: AppContext; transport: FakeTransport; text: string }> {
  const transport = new FakeTransport({ localGroups: GROUPS });
  transport.on('dashboards.list', ok({ items: [dashboard], next_cursor: null }));
  setup(transport);
  const data = new Map<string, string>();
  const storage = { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) };
  const app = await startApp(transport, { document: null, storage, i18n });
  const target = document.createElement('div');
  document.body.appendChild(target);
  const part = mount(Dashboards, { target, props: { backend: app.local, workspaceId: WS, instance: D }, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  drawn = { target, part };
  await flush();
  return { app, transport, text: words(target.textContent) };
}

describe('The dashboard screen reads the newest report (SM-TW-SY-10)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-10
  it('Happy path — a got dashboard says who refreshed it', async () => {
    const { transport, text } = await screen((tr) => tr.on('dashboards.newest_report', newest('alice')));
    expect(text).toContain('Refreshed by alice, as of');
    expect(text).not.toContain('· As of');
    expect(text).toContain('Acme');
    expect(transport.sentOf('dashboards.newest_report').map((e) => e.input)).toEqual([{ dashboard_id: D }]);
    expect(transport.sentOf('reports.list')).toEqual([]);
  });

  it('Happy path — a dashboard refreshed here', async () => {
    const { text } = await screen((tr) => tr.on('dashboards.newest_report', newest(null)));
    expect(text).toContain('As of');
    expect(text).not.toContain('Refreshed by');
  });

  it('Edge case — an older backend is read with reports.list and reports.get', async () => {
    const { transport, text } = await screen((tr) =>
      tr
        .on('dashboards.newest_report', err('SVC_NOT_IN_THIS_VERSION', 'Not in this version.'))
        .on('reports.list', ok({ items: [{ id: REP, run_id: RUN, title: 'Supplier spend', as_of: AT }], next_cursor: null }))
        .on('reports.get', ok({ id: REP, run_id: RUN, title: 'Supplier spend', as_of: AT, workspace_id: WS, parts })),
    );
    expect(transport.sentOf('reports.get').map((e) => e.input)).toEqual([{ report_id: REP }]);
    expect(text).toContain('As of');
    expect(text).toContain('Acme');
  });

  it('no report yet, and a dashboard that is gone', async () => {
    const none = await screen((tr) => tr.on('dashboards.newest_report', ok({ report: null })));
    expect(none.text).toContain(words(rawT('dashboard-none-yet')));
    if (drawn !== null) void unmount(drawn.part);
    drawn = null;
    const gone = await screen((tr) => tr.on('dashboards.newest_report', err('JRNL_NOT_FOUND', 'Gone.')));
    expect(gone.text).toContain(words(rawT('dashboard-gone')));
  });

  it('the page class keeps the report with its login', async () => {
    const transport = new FakeTransport({ localGroups: GROUPS });
    transport.on('dashboards.list', ok({ items: [dashboard], next_cursor: null })).on('dashboards.newest_report', newest('alice'));
    const app = await startApp(transport, { document: null, storage: { getItem: () => null, setItem: () => undefined }, i18n });
    const page = new DashboardPage(app.local.handle, WS, D, true, true);
    await page.load();
    expect(page.report?.refreshed_by).toBe('alice');
    expect(page.report?.parts[0]?.heading).toBe('Spend');
  });
});

describe('A dashboard\'s replaced entry (SM-TW-SY-11)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-11
  it('Happy path — a dashboard\'s replaced entry reads with its verb', () => {
    expect(changeVerb('dashboard_changed')).toBe(rawT('team-ws-change-dashboard-changed'));
    expect(changeVerb('dashboard_removed')).toBe(rawT('team-ws-change-dashboard-removed'));
    expect(stripIsolates(rawT('team-ws-change-dashboard-changed'))).toBe('changed the dashboard');
    const line = stripIsolates(activityLine(entry({ kind: 'replaced', by: 'sam', replaced_by: 'priya', replaced_by_confirmed: true, subject: 'Supplier spend', change: 'dashboard_changed' })));
    expect(line).toContain('Supplier spend');
  });
});

describe('A principles replaced entry (SM-AU-18)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-18
  it('Happy path — the principles change reads with its verb', () => {
    expect(changeVerb('principles_changed')).toBe(rawT('team-ws-change-principles-changed'));
    expect(stripIsolates(rawT('team-ws-change-principles-changed'))).toBe('changed the principles and boundaries');
    const line = stripIsolates(activityLine(entry({ kind: 'replaced', by: 'sam', replaced_by: 'priya', replaced_by_confirmed: true, subject: 'principles and boundaries', change: 'principles_changed' })));
    expect(line).toContain('principles and boundaries');
  });
});
