// @vitest-environment happy-dom
// The architecture register on the screens (ScreensModule.md SM-RG-1 to SM-RG-15): the pure rules, then
// each of the fourteen widgets over a fixture register of 40 elements served by the fake backend, and the
// Register screen's main action and refusal.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi, onTestFinished } from 'vitest';

import { startApp } from '../src/lib/app/bootstrap';
import { i18n } from '../src/lib/i18n/fluent';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import ApplicationPortfolio from '../src/lib/views/register/ApplicationPortfolio.svelte';
import ArchitecturePrinciples from '../src/lib/views/register/ArchitecturePrinciples.svelte';
import ChangeSetReview from '../src/lib/views/register/ChangeSetReview.svelte';
import ArchitectureRegister from '../src/lib/views/Settings/ArchitectureRegister.svelte';
import DependencyMap from '../src/lib/views/register/DependencyMap.svelte';
import OverlapMap from '../src/lib/views/register/OverlapMap.svelte';
import ElementCard from '../src/lib/views/register/ElementCard.svelte';
import ElementForm from '../src/lib/views/register/ElementForm.svelte';
import ElementList from '../src/lib/views/register/ElementList.svelte';
import LandscapeMap from '../src/lib/views/register/LandscapeMap.svelte';
import LifecycleTimeline from '../src/lib/views/register/LifecycleTimeline.svelte';
import MaturityAssessment from '../src/lib/views/register/MaturityAssessment.svelte';
import RegisterAccess from '../src/lib/views/register/RegisterAccess.svelte';
import RegisterMatrix from '../src/lib/views/register/RegisterMatrix.svelte';
import ReferencePatterns from '../src/lib/views/register/ReferencePatterns.svelte';
import RegisterScreen from '../src/lib/views/register/RegisterScreen.svelte';
import RelationGraph from '../src/lib/views/register/RelationGraph.svelte';
import ReportFigure from '../src/lib/views/register/ReportFigure.svelte';
import RoadmapWidget from '../src/lib/views/register/RoadmapWidget.svelte';
import TargetArchitectures from '../src/lib/views/register/TargetArchitectures.svelte';
import TechnologyRadar from '../src/lib/views/register/TechnologyRadar.svelte';
import { registersChanged } from '../src/lib/views/register/registers.svelte';
import { cellPoint, classes, classOf, models, months, radarPoint, REGISTER_VIEWS, registerAt, RELATIONS, treeOrder, wholeClasses, within, yearsFrom } from '../src/lib/views/register/register-model';
import { err, FakeTransport, hello, ok, R1_GROUPS, settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const GROUPS = [...R1_GROUPS, 'register'];
const SERVER = '01940c2e-7a51-7c3a-9a0e-00000000beef';
const id = (n: number): string => `01940c2e-7a51-7c3a-9a0e-${n.toString(16).padStart(12, '0')}`;
const WORKSPACE = id(50);
/** Every screen sends for its workspace's main register, and Settings for one it names. */
const AT = { in: 'main', workspace_id: WORKSPACE };
const NAMED = { in: 'named', register: id(60) };
const MINE = { id: id(60), name: 'Mine', elements: 40, team: null, main_of: [WORKSPACE] };
const TYPES = ['application', 'it_component', 'business_capability', 'process', 'organisation', 'data_object',
  'interface', 'provider', 'technical_stack', 'initiative', 'objective', 'platform'] as const;

/** 40 elements across the twelve core types, each with a lifecycle. */
const FIXTURE = Array.from({ length: 40 }, (_, n) => ({
  element: {
    id: id(n + 1), core_type: TYPES[n % TYPES.length], name: `Item ${n + 1}`, status: 'active', criticality: 'none',
    lifecycle: [{ phase: 'active', start: '2026-01-01' }, { phase: 'phase_out', start: '2027-06-01' }],
    tags: [], extra: {}, external_links: [], provenance: { source: 'local' },
  },
  meta: { state: 'new', base_revision: null, version: 1 },
  tier: 'local',
  revision: null,
}));
const page = (items: unknown[] = FIXTURE) => ok({ items, next_cursor: null });
const figureFor = (key: string, value: unknown, label = key) => ({ key, label, value, drill_down: { tier: 'local', types: ['application'], filters: [], states: [], limit: 0 } });
const report = (figures: unknown[], truncated = false) => ok({ tier: 'local', revision: null, figures, truncated });

const RADAR = report([
  figureFor('tools.adopt', [{ id: id(2), name: 'Kafka', core_type: 'it_component', movement: 'moved_in' }]),
  figureFor('platforms.hold', [{ id: id(14), name: 'Mainframe', core_type: 'it_component', movement: 'moved_out' }]),
  figureFor('ring_none', 3),
]);
const ROADMAP = report([
  figureFor(id(11), { objective: id(11), initiatives: [{
    id: id(10), name: 'Move to cloud', start: '2027-02-01', end: '2027-09-30',
    elements: [
      { id: id(1), name: 'OLD', core_type: 'application', lifecycle: [{ phase: 'phase_out', start: '2027-06-01' }] },
      { id: id(13), name: 'NEW', core_type: 'application', lifecycle: [{ phase: 'phase_in', start: '2027-03-01' }] },
    ],
    replaces: [{ relation: id(99), new: id(13), old: id(1), old_phase_out: '2027-06-01', new_phase_in: '2027-03-01' }],
  }] }, 'O'),
  figureFor('undated', [{ id: id(22), name: 'Someday', core_type: 'initiative' }]),
]);
const MATURITY = report([
  figureFor(id(3), { maturity_current: 'L2', maturity_target: 'L4', gap: 2, maturity_assessed_on: '2027-03-10', level: 0,
    trend: [{ date: '2027-01-10', maturity: 'L1' }, { date: '2027-03-10', maturity: 'L2' }] }, 'Payments'),
  figureFor('levels', [{ level: 0, average_current: 2, average_gap: 2 }]),
  figureFor('not_assessed', [{ id: id(15), name: 'Never scored', core_type: 'business_capability' }]),
]);
const IMPACT = report([
  figureFor('start', { id: id(1), name: 'Payments', core_type: 'application', criticality: 'high', single_point_of_failure: false }),
  figureFor('links', { count: 2, links: [{ from: id(1), to: id(2), kind: 'depends_on' }, { from: id(2), to: id(26), kind: 'uses' }] }),
  figureFor('downstream', { count: 2, rows: [
    { id: id(2), name: 'Orders', core_type: 'application', distance: 1, direction: 'downstream', criticality: 'high', single_point_of_failure: false },
    { id: id(26), name: 'Database', core_type: 'it_component', distance: 2, direction: 'downstream', criticality: 'mission_critical', single_point_of_failure: true },
  ] }),
  figureFor('upstream', { count: 0, rows: [] }),
  figureFor('single_points_of_failure', { count: 1, rows: [{ id: id(26), name: 'Database', via: id(1) }] }),
]);
const application = (n: number, name: string, business_fit: string | null, technical_fit: string | null, criticality = 'none') =>
  ({ id: id(n), name, core_type: 'application', business_fit, technical_fit, criticality, fit_assessed_on: null, capabilities: 1 });
const listed = (key: string, ...rows: unknown[]) => figureFor(key, { count: rows.length, rows });
const PORTFOLIO = report([
  listed('invest', application(1, 'A1', 'excellent', 'adequate')),
  listed('migrate', application(13, 'Ledger', 'adequate', 'poor', 'mission_critical'), application(25, 'Payroll', 'adequate', 'poor')),
  listed('tolerate'),
  listed('eliminate'),
  listed('not_assessed', application(37, 'A2', 'adequate', null)),
]);
const PORTFOLIO_BEFORE = report([listed('invest'), listed('migrate', application(1, 'A1', 'excellent', 'poor')), listed('tolerate'), listed('eliminate'), listed('not_assessed')]);
const named = (n: number, name: string) => ({ id: id(n), name, core_type: 'application' });
const matrix = (value?: unknown, truncated = false, cellsTruncated = false) => report([
  figureFor('rows', { count: 2, elements: [named(1, 'A'), named(13, 'B')] }),
  figureFor('columns', { count: 1, elements: [named(2, 'T')], extra_fields: [{ key: 'region', label: 'Region' }] }),
  figureFor('cells', { count: 1, kinds: ['supports', 'uses'], truncated: cellsTruncated, cells: [{ row: id(1), column: id(2), kinds: ['supports'], relations: [id(90)], ...(value === undefined ? {} : { value }) }] }),
], truncated);
const LANDSCAPE = (value: number | null) => report([figureFor(id(3), { parent: null, level: 0, applications: [], value }, 'K')]);

const OVERLAP = report([
  figureFor('rows', { count: 2, elements: [{ ...named(3, 'Invoicing'), parent: null }, { ...named(15, 'Insight'), parent: null }] }),
  figureFor('columns', { count: 2, elements: [named(9, 'Data'), named(21, 'Web')], no_family: true }),
  figureFor('cells', { count: 2, cells: [
    { row: id(3), column: id(9), count: 2, components: [named(2, 'DB1'), named(14, 'DB2')] },
    { row: id(3), column: null, count: 1, components: [named(26, 'Loose')] },
  ] }),
]);

function transport(extra: (tr: FakeTransport) => void = () => undefined, groups = GROUPS): FakeTransport {
  const tr = new FakeTransport({ localGroups: groups });
  tr.on('register.status', ok({ changes: 0, conflicts: 0, team: null, shared_revision: null, last_pull: null }));
  tr.on('register.search', page());
  tr.on('register.get', ok({ element: FIXTURE[0], relations: [] }));
  tr.on('register.neighbours', ok({ tier: 'local', revision: null, relations: [{ relation: { id: id(90), kind: 'uses', from: id(1), to: id(2), description: '', extra: {}, provenance: { source: 'local' } }, meta: null, tier: 'local', revision: null }], elements: [FIXTURE[1]], truncated: false }));
  tr.on('register.report', (input) => {
    const key = (input as { key: string; params: Record<string, unknown> }).key;
    const params = (input as { params: Record<string, unknown> }).params;
    if (key === 'radar') return RADAR;
    if (key === 'roadmap') return ROADMAP;
    if (key === 'maturity_gap') return MATURITY;
    if (key === 'dependency_impact') return IMPACT;
    if (key === 'technology_overlap') return OVERLAP;
    if (key === 'portfolio') return String(params.as_of) < '2026-06-01' ? PORTFOLIO_BEFORE : PORTFOLIO;
    if (key === 'matrix') return params.cell === 'relation' ? matrix() : matrix(params.cell === 'field:radar_ring' ? 'hold' : null);
    if (key === 'landscape') return params.colour_by === 'it_component_count' ? LANDSCAPE(3) : LANDSCAPE(2);
    return report([figureFor('application.active', 4, 'Applications')]);
  });
  tr.on('register.list_planning', page([]));
  tr.on('register.list', ok([MINE]));
  tr.on('register.workspace', ok({ main: { id: MINE.id, name: MINE.name } }));
  extra(tr);
  return tr;
}

let drawn: { target: HTMLElement; part: ReturnType<typeof mount> }[] = [];
afterEach(() => {
  for (const d of drawn) {
    void unmount(d.part);
    d.target.remove();
  }
  drawn = [];
  document.body.innerHTML = '';
});

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

async function appOn(tr: FakeTransport): Promise<AppContext> {
  const data = new Map<string, string>();
  const storage = { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) };
  return startApp(tr, { document: null, storage, i18n });
}

async function draw(component: Component<never>, props: Record<string, unknown>, tr = transport()) {
  const app = await appOn(tr);
  const target = document.createElement('div');
  document.body.appendChild(target);
  const part = mount(component, { target, props: { handle: component === (RegisterAccess as Component<never>) ? app.local.handle : registerAt(app.local.handle, { in: 'main', workspace_id: WORKSPACE }), backend: app.local, tier: 'local', ...props } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  drawn.push({ target, part });
  await flush();
  return { app, tr, target };
}

const words = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const buttonNamed = (name: string, root: ParentNode = document): HTMLButtonElement | undefined =>
  Array.from(root.querySelectorAll('button')).find((b) => (words(b.textContent) || words(b.getAttribute('aria-label'))) === name);

describe('the register rules', () => {
  it('cuts a measure into five equal classes from 0 to the highest value', () => {
    const c = classes(10);
    expect(c.map((x) => [x.from, x.to])).toEqual([[0, 2], [2, 4], [4, 6], [6, 8], [8, 10]]);
    expect(classOf(5, c)?.index).toBe(2);
    expect(classOf(null, c)).toBeNull();
    expect(classOf(0, classes(0))?.index).toBe(0);
  });
});

describe('the fourteen widgets', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  it('each renders the fixture register and names its tier', async () => {
    const widgets: [Component<never>, Record<string, unknown>][] = [
      [ElementList as Component<never>, {}],
      [ElementCard as Component<never>, { id: id(1) }],
      [RelationGraph as Component<never>, { id: id(1), name: 'Item 1' }],
      [LandscapeMap as Component<never>, {}],
      [LifecycleTimeline as Component<never>, {}],
      [RegisterMatrix as Component<never>, {}],
      [ReportFigure as Component<never>, {}],
      [ChangeSetReview as Component<never>, {}],
      [TechnologyRadar as Component<never>, {}],
      [RoadmapWidget as Component<never>, { today: new Date('2027-05-01T00:00:00Z') }],
      [MaturityAssessment as Component<never>, {}],
      [ApplicationPortfolio as Component<never>, {}],
      [DependencyMap as Component<never>, { id: id(1), name: 'Item 1' }],
      [OverlapMap as Component<never>, {}],
    ];
    for (const [widget, props] of widgets) {
      const { target } = await draw(widget, props);
      const tier = target.querySelector('[data-testid="widget-tier"]');
      expect(words(tier?.textContent), String(target.querySelector('[data-widget]')?.getAttribute('data-widget'))).toBe('Your draft');
    }
    expect(drawn).toHaveLength(14);
    const list = drawn[0]?.target;
    expect(list?.querySelectorAll('tbody tr')).toHaveLength(40);
    expect(words(list?.querySelector('.badge')?.textContent)).toBe('New');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-64
  it('a shared tier names no state number', async () => {
    const tr = transport((t) => t.on('register.search', page(FIXTURE.map((f) => ({ ...f, tier: 'shared', meta: null, revision: 7 })))));
    const { target } = await draw(ElementList as Component<never>, { tier: 'shared' }, tr);
    expect(words(target.querySelector('[data-testid="widget-tier"]')?.textContent)).toBe('Shared, not published yet');
  });
});

describe('drill down from a report figure', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  it('opens an element list filtered to the figure', async () => {
    const { tr, target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: 'inventory' });
    expect(target.querySelector('[data-widget="element-list"]')).toBeNull();
    tr.sent.length = 0;
    (target.querySelector('[data-widget="report-figure"] button.figure') as HTMLButtonElement).click();
    await flush();
    const searches = tr.sentOf('register.search').map((e) => e.input as { types: string[] });
    expect(searches.some((s) => s.types.length === 1 && s.types[0] === 'application')).toBe(true);
    expect(words(target.querySelector('button.figure .label')?.textContent)).toBe('Application');
    // The list opens under the figure it explains, and takes the focus.
    expect(target.querySelector('[data-widget="report-figure"]')).not.toBeNull();
    expect(document.activeElement?.querySelector('[data-widget="element-list"]')).not.toBeNull();
  });
});

describe('the planning widgets', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  it('the radar places components and marks movement', async () => {
    const { target } = await draw(TechnologyRadar as Component<never>, { asOf: '2027-06-01', compareWith: '2027-01-01' });
    const kafka = target.querySelector(`li[data-id="${id(2)}"]`);
    expect(kafka?.getAttribute('data-quadrant')).toBe('tools');
    expect(kafka?.getAttribute('data-ring')).toBe('adopt');
    expect(words(kafka?.querySelector('.movement')?.textContent)).toBe('Moved in');
    expect(target.querySelectorAll('svg g.mark')).toHaveLength(2);
    expect(words(target.querySelector('[data-testid="radar-none"]')?.textContent)).toBe('3 components have no ring');
  });

  it('a component with a ring and no quadrant is named in the legend and not drawn', async () => {
    const tr = transport((t) => t.on('register.report', () => report([figureFor('none.adopt', [{ id: id(2), name: 'Kafka' }], 'none')])));
    const { target } = await draw(TechnologyRadar as Component<never>, {}, tr);
    expect(words(target.querySelector(`li[data-id="${id(2)}"]`)?.textContent)).toBe('1. Kafka · Adopt');
    expect(words(target.querySelector('.legend h4')?.textContent)).toBe('No quadrant');
    expect(target.querySelectorAll('svg g.mark')).toHaveLength(0);
  });

  it('the roadmap draws the bar, the phases and the replacement arrow', async () => {
    const { target } = await draw(RoadmapWidget as Component<never>, { today: new Date('2027-05-01T00:00:00Z') });
    const lane = target.querySelector(`[data-lane="${id(11)}"]`);
    expect(words(lane?.querySelector('h4')?.textContent)).toBe('O');
    const bar = lane?.querySelector('.bar') as HTMLElement;
    expect(bar.getAttribute('aria-label')).toBe('Move to cloud: 2027-02-01 – 2027-09-30');
    expect(lane?.querySelectorAll('.element')).toHaveLength(2);
    expect(words(lane?.querySelector(`.element[data-id="${id(1)}"] .phase`)?.textContent)).toBe('Phase out');
    const arrow = lane?.querySelector('svg.arrow');
    expect(arrow?.getAttribute('data-from')).toBe('2027-06-01');
    expect(arrow?.getAttribute('data-to')).toBe('2027-03-01');
    expect(words(arrow?.getAttribute('aria-label'))).toBe('NEW replaces OLD');
    expect(words(target.querySelector('.undated')?.textContent)).toBe('Someday');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-26
  it('the maturity assessment shows score, target, gap, date and where the score stood before', async () => {
    const { target } = await draw(MaturityAssessment as Component<never>, {});
    const row = target.querySelector(`li[data-id="${id(3)}"]`);
    expect(words(row?.querySelector('.score')?.textContent)).toBe('L2 Repeatable');
    expect(words(row?.querySelector('.target-words')?.textContent)).toBe('Target L4 Managed');
    expect(words(row?.querySelector('.gap')?.textContent)).toBe('Gap 2');
    expect(words(row?.querySelector('.assessed')?.textContent)).toBe('Assessed 2027-03-10');
    expect(row?.querySelector('.earlier')?.getAttribute('data-level')).toBe('L1');
    expect(words(row?.querySelector('.history')?.textContent)).toBe('Up from L1 Initial since 10 March 2027');
    expect(words(row?.querySelector('.track')?.getAttribute('aria-label'))).toBe('Payments: L2 Repeatable. Earlier: L1 Initial (10 January 2027)');
    expect(words(target.querySelector('.keys')?.textContent)).toBe('Target Earlier score');
    expect(row?.querySelector('polyline')).toBeNull();
    expect(words(target.querySelector(`.unassessed li[data-id="${id(15)}"]`)?.textContent)).toBe('Never scored');
  });

  it('the dependency map marks a single point of failure in words', async () => {
    const { target } = await draw(DependencyMap as Component<never>, { id: id(1), name: 'Payments' });
    const db = target.querySelector(`[data-side="downstream"] li[data-id="${id(26)}"]`);
    expect(words(db?.textContent)).toContain('Single point of failure');
    expect(words(db?.textContent)).toContain('Mission critical');
    expect(target.querySelector(`[data-side="downstream"] [data-distance="2"]`)).not.toBeNull();
    expect(target.querySelector('.truncated')).toBeNull();
  });

  it('the landscape map prints the measure and names its classes by whole numbers', async () => {
    const { target } = await draw(LandscapeMap as Component<never>, {});
    const select = target.querySelector('select[name="colour"]') as HTMLSelectElement;
    expect(select.value).toBe('application_count');
    const box = target.querySelector(`.box[data-key="${id(3)}"]`);
    expect(words(box?.querySelector('.value')?.textContent)).toBe('2 applications');
    expect(Array.from(target.querySelectorAll('.legend li')).map((l) => words(l.textContent))).toEqual(['0', '1', '2']);
    select.value = 'it_component_count';
    select.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    expect(words(target.querySelector(`.box[data-key="${id(3)}"] .value`)?.textContent)).toBe('3 components');
  });
});

const pick = async (select: HTMLSelectElement, value: string): Promise<void> => {
  select.value = value;
  select.dispatchEvent(new Event('change', { bubbles: true }));
  await flush();
};

describe('the application portfolio', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-8
  it('places applications in quadrants and lists the unassessed', async () => {
    const opened: string[] = [];
    const { target } = await draw(ApplicationPortfolio as Component<never>, { onopen: (n: string) => opened.push(n) });
    const mark = target.querySelector(`svg g.mark[data-id="${id(1)}"]`);
    expect(mark?.getAttribute('data-quadrant')).toBe('invest');
    expect(words(mark?.textContent)).toBe('1');
    const entry = target.querySelector(`.legend li[data-id="${id(1)}"] button`) as HTMLButtonElement;
    expect(words(entry.textContent)).toBe('1. A1 · Invest · No criticality');
    const waiting = target.querySelector(`.unassessed li[data-id="${id(37)}"] button`) as HTMLButtonElement;
    expect(words(waiting.textContent)).toBe('A2 · Business fit: Adequate');
    entry.click();
    waiting.click();
    mark?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    mark?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    expect(opened).toEqual([id(1), id(37), id(1), id(1)]);
  });

  it('shows criticality in words, and names every shape', async () => {
    const { target } = await draw(ApplicationPortfolio as Component<never>, {});
    expect(words(target.querySelector(`.legend li[data-id="${id(13)}"]`)?.textContent)).toBe('2. Ledger · Migrate · Mission critical');
    expect(words(target.querySelector(`g.mark[data-id="${id(13)}"]`)?.getAttribute('aria-label'))).toContain('Mission critical');
    expect(Array.from(target.querySelectorAll('.shapes li')).map((l) => words(l.textContent))).toEqual(['No criticality', 'Low', 'Medium', 'High', 'Mission critical']);
  });

  it('as of an earlier date reads the report for that date', async () => {
    const { target, tr } = await draw(ApplicationPortfolio as Component<never>, { today: new Date('2026-12-25T00:00:00Z') });
    const date = target.querySelector('input[type="date"]') as HTMLInputElement;
    expect(date.value).toBe('2026-12-25');
    date.value = '2026-03-01';
    date.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    expect(tr.sentOf('register.report').at(-1)?.input).toEqual({ at: AT, tier: 'local', key: 'portfolio', params: { as_of: '2026-03-01' } });
    expect(target.querySelector(`g.mark[data-id="${id(1)}"]`)?.getAttribute('data-quadrant')).toBe('migrate');
  });

  it('lays the marks of one cell side by side', () => {
    for (const count of [1, 2, 5, 30, 400]) {
      const all = Array.from({ length: count }, (_, n) => cellPoint(n, count, 100));
      for (const [i, a] of all.entries()) {
        expect(a.x - a.r >= 0 && a.x + a.r <= 100 && a.y - a.r >= 0 && a.y + a.r <= 100).toBe(true);
        for (const b of all.slice(i + 1)) expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThan(a.r + b.r);
      }
    }
  });
});

describe('the element card', () => {
  const link = { relation: { id: id(90), kind: 'uses', from: id(1), to: id(2), description: '', extra: {}, provenance: { source: 'local' } }, meta: null, tier: 'local', revision: null };
  const card = (tr: FakeTransport): void => { tr.on('register.get', ok({ element: FIXTURE[0], relations: [link] })); };
  const relation = (target: HTMLElement): string => words(target.querySelector('[data-widget="element-card"] ul')?.textContent ?? '');
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  it('names the other element of each relation', async () => {
    const { target } = await draw(ElementCard as Component<never>, { id: id(1) }, transport(card));
    expect(relation(target)).toBe('Uses · Item 2');
  });

  it('still shows a relation whose other element was not returned', async () => {
    const { target } = await draw(ElementCard as Component<never>, { id: id(1) }, transport((tr) => {
      card(tr);
      tr.on('register.neighbours', ok({ tier: 'local', revision: null, relations: [], elements: [], truncated: true }));
    }));
    expect(relation(target)).toBe(`Uses · ${id(2)}`);
  });
});

describe('the matrix', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-9
  it('reads one report and asks for no neighbours', async () => {
    const opened: unknown[] = [];
    const { target, tr } = await draw(RegisterMatrix as Component<never>, { onopen: (...a: unknown[]) => opened.push(a) });
    expect(tr.sentOf('register.report').map((e) => e.input)).toEqual([
      { at: AT, tier: 'local', key: 'matrix', params: { rows: 'application', columns: 'business_capability', cell: 'relation' } },
    ]);
    expect(tr.sentOf('register.neighbours')).toHaveLength(0);
    expect(tr.sentOf('register.search')).toHaveLength(0);
    const joined = target.querySelector(`td[data-row="${id(1)}"]`) as HTMLElement;
    expect(words(joined.textContent)).toBe('Supports');
    (joined.querySelector('button') as HTMLButtonElement).click();
    expect(opened).toEqual([[id(1), { id: id(2), name: 'T' }]]);
    const kind = target.querySelector('input[name="relations"][value="supports"]') as HTMLInputElement;
    kind.checked = true;
    kind.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    expect((tr.sentOf('register.report').at(-1)?.input as { params: unknown }).params).toMatchObject({ kinds: ['supports'] });
  });

  it('a cell shows a field of the column element', async () => {
    const { target } = await draw(RegisterMatrix as Component<never>, {});
    await pick(target.querySelector('select[name="columns"]') as HTMLSelectElement, 'it_component');
    const shows = target.querySelector('select[name="cell"]') as HTMLSelectElement;
    expect(Array.from(shows.options).map((o) => words(o.textContent))).toContain('Region');
    await pick(shows, 'field:radar_ring');
    expect(words(target.querySelector(`td[data-row="${id(1)}"]`)?.textContent)).toBe('Hold');
    const blank = target.querySelector(`td[data-row="${id(13)}"]`);
    expect(words(blank?.textContent)).toBe('');
    expect(words(blank?.getAttribute('aria-label'))).toBe('Not related');
    await pick(shows, 'field:subtype');
    expect(words(target.querySelector(`td[data-row="${id(1)}"]`)?.textContent)).toBe('No value');
  });

  it('says when it stopped at a limit', async () => {
    for (const [cells, said] of [[false, 'Showing the first 200 rows and 200 columns'], [true, 'Showing the first 2,000 cells']] as const) {
      const tr = transport((t) => t.on('register.report', matrix(undefined, true, cells)));
      const { target } = await draw(RegisterMatrix as Component<never>, {}, tr);
      expect(words(target.querySelector('.widget-header .truncated')?.textContent)).toBe(said);
    }
  });
});

describe('the Register screen', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-10
  it('has no main action beside the portfolio and the matrix, whose headers hold fields only, and no plus', async () => {
    const link = { relation: { id: id(90), kind: 'supports', from: id(1), to: id(2), description: '', extra: {}, provenance: { source: 'local' } }, meta: null, tier: 'local', revision: null };
    const tr = transport((t) => {
      t.on('register.status', ok({ changes: 2, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null }));
      t.on('register.get', ok({ element: { ...FIXTURE[0], element: { ...FIXTURE[0]?.element, business_fit: 'adequate', technical_fit: 'poor', fit_assessed_on: '2026-12-01', fit_note: 'Ageing' } }, relations: [link] }));
    });
    let target!: HTMLElement;
    for (const [view, widget] of [['portfolio', 'application-portfolio'], ['matrix', 'matrix']] as const) {
      ({ target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: view }, tr));
      expect(target.querySelectorAll('[data-default="true"]')).toHaveLength(0);
      expect(target.querySelector('.screen-header button[aria-label^="Add "]')).toBeNull();
      const header = target.querySelector(`[data-widget="${widget}"] .widget-header`);
      expect(header?.querySelectorAll('input, select').length, widget).toBeGreaterThan(0);
      expect(header?.querySelectorAll('button'), widget).toHaveLength(0);
    }
    // A cell opens the row's card at its relation to the column's element, with the fits in words.
    (target.querySelector(`[data-widget="matrix"] td[data-row="${id(1)}"] button`) as HTMLButtonElement).click();
    await flush();
    const card = target.querySelector('[data-widget="element-card"]');
    expect(words(card?.querySelector('li.related')?.textContent)).toBe('Supports · T');
    expect(document.activeElement).toBe(card?.querySelector('li.related'));
    const details = Array.from(card?.querySelectorAll('dl > *') ?? []).map((d) => words(d.textContent));
    expect(details.slice(details.indexOf('Business fit'))).toEqual(['Business fit', 'Adequate', 'Technical fit', 'Poor', 'Fit assessed on', '2026-12-01', 'Fit note', 'Ageing']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  it('brings the card into view, drawn, when an element is chosen in the list', async () => {
    const seen: string[] = [];
    const before = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = function (this: Element): void { seen.push(words(this.querySelector('[data-widget="element-card"] h3')?.textContent)); };
    try {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null });
      const name = target.querySelector('[data-widget="element-list"] td button.link') as HTMLButtonElement;
      name.click();
      await flush();
      const pane = target.querySelector('aside.pane');
      expect(pane?.querySelector('[data-widget="element-card"] dl')).not.toBeNull();
      expect(document.activeElement).toBe(pane);
      expect(seen).toHaveLength(1);
      expect(seen[0]).not.toBe('');
      // Chosen again, the card is already drawn, so the focus alone brings it into view.
      name.click();
      await flush();
      expect(document.activeElement).toBe(pane);
      expect(seen).toHaveLength(1);
    } finally {
      Element.prototype.scrollIntoView = before;
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-11
  it('draws one planning view per screen, and the element list without one', async () => {
    const widgets: Record<string, string> = { inventory: 'report-figure', landscape: 'landscape-map', dependencies: 'dependency-map', overlap: 'overlap-map', portfolio: 'application-portfolio', matrix: 'matrix', radar: 'technology-radar', roadmap: 'roadmap', maturity: 'maturity-assessment', targets: 'target-architectures', patterns: 'reference-patterns', principles: 'architecture-principles' };
    expect(REGISTER_VIEWS.map((v) => v.view).sort()).toEqual(Object.keys(widgets).sort());
    const drawn = (target: HTMLElement): (string | null)[] => Array.from(target.querySelectorAll('[data-widget]')).map((w) => w.getAttribute('data-widget'));
    for (const { view } of REGISTER_VIEWS) {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: view });
      expect(drawn(target), view).toEqual([widgets[view]]);
    }
    for (const instance of [null, 'no-such-view']) {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance });
      expect(drawn(target)).toEqual(['element-list']);
      expect(words(target.textContent)).toContain('Mine');
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-1
  it('shows no Publish button when no team is connected', async () => {
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null });
    expect(buttonNamed('Publish', target)).toBeUndefined();
    expect(target.querySelectorAll('[data-default="true"]')).toHaveLength(0);
  });

  it('shows Publish when a team is connected and there are changes', async () => {
    const tr = transport((t) => t.on('register.status', ok({ changes: 2, conflicts: 0, team: ['backend', id(77)], shared_revision: 4, last_pull: null })));
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null }, tr);
    expect(buttonNamed('Publish', target)).toBeDefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-3
  it('a refused publish lists the two items and offers to get the team’s changes', async () => {
    const changed = FIXTURE.slice(0, 2).map((f) => ({ ...f, meta: { state: 'edited', base_revision: 3, version: 2 } }));
    const tr = transport((t) => {
      t.on('register.search', page(changed));
      t.on('register.publish', ok({ outcome: 'refused', conflicts: [id(1), id(2)] }));
    });
    const { target } = await draw(ChangeSetReview as Component<never>, {}, tr);
    const message = target.querySelector('.message input') as HTMLInputElement;
    message.value = 'New links';
    message.dispatchEvent(new Event('input'));
    await flush();
    buttonNamed('Publish 2 changes', target)?.click();
    await flush();
    const alert = target.querySelector('.refused');
    expect(words(alert?.querySelector('p')?.textContent)).toBe('2 items were changed by your team since you last got them. Nothing was published.');
    expect(alert?.querySelectorAll('li')).toHaveLength(2);
    expect(buttonNamed('Get your team\'s changes', alert as ParentNode)).toBeDefined();
  });

  const changedAs = (n: number, state: string) => ({ ...FIXTURE[n - 1], meta: { state, base_revision: 3, version: 2 } });
  const statusWith = (more: Record<string, unknown>) => ok({ changes: 0, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null, ...more });
  const type = async (input: HTMLInputElement, value: string): Promise<void> => {
    input.value = value;
    input.dispatchEvent(new Event('input'));
    await flush();
  };

  // spec: ordin-desktop/components/ScreensModule#SM-RG-3
  it('publishes everything with no list, and a narrowed choice with its links', async () => {
    const link = { relation: { id: id(90), kind: 'uses', from: id(1), to: id(2), description: '', extra: {}, provenance: { source: 'local' } }, meta: { state: 'new', base_revision: null, version: 1 }, tier: 'local', revision: null };
    const tr = transport((t) => {
      t.on('register.search', (input) => ((input as { states: string[] }).states.length === 1 ? page([]) : page([changedAs(1, 'edited'), changedAs(2, 'edited')])));
      t.on('register.get', ok({ element: changedAs(1, 'edited'), relations: [link] }));
      t.on('register.publish', ok({ outcome: 'published', revision: 5, items: 2 }));
    });
    const { target } = await draw(ChangeSetReview as Component<never>, {}, tr);
    await type(target.querySelector('.message input') as HTMLInputElement, 'New links');
    buttonNamed('Publish 2 changes', target)?.click();
    await flush();
    expect(tr.sentOf('register.publish')[0]?.input).toEqual({ at: AT, message: 'New links' });
    (target.querySelectorAll('input[type="checkbox"]')[1] as HTMLInputElement).click();
    await flush();
    buttonNamed('Publish 1 change', target)?.click();
    await flush();
    expect(tr.sentOf('register.publish')[1]?.input).toEqual({ at: AT, items: [id(1), id(90)], message: 'New links' });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  it('sends the choices of a conflicting item together once every field has one', async () => {
    let resolved = false;
    const tr = transport((t) => {
      t.on('register.search', () => (resolved ? page([]) : page([changedAs(1, 'conflicting')])));
      t.on('register.get', ok({ element: changedAs(1, 'conflicting'), relations: [], conflict: { theirs: { name: 'Theirs', criticality: 'high' }, theirs_revision: 4, fields: ['criticality', 'name'] } }));
      t.on('register.resolve', () => {
        resolved = true;
        return ok({ element: changedAs(1, 'edited'), relations: [] });
      });
    });
    const { target } = await draw(ChangeSetReview as Component<never>, {}, tr);
    expect((target.querySelector('input[type="checkbox"]') as HTMLInputElement).disabled).toBe(true);
    const groups = target.querySelectorAll('.choice');
    expect(groups).toHaveLength(2);
    expect(words(groups[1]?.textContent)).toContain('Yours: Item 1 Theirs: Theirs');
    buttonNamed('Take theirs', groups[0])?.click();
    await flush();
    expect(tr.sentOf('register.resolve')).toHaveLength(0);
    buttonNamed('Edit', groups[1])?.click();
    await flush();
    await type(groups[1]?.querySelector('input') as HTMLInputElement, 'Both');
    buttonNamed('Use this', groups[1])?.click();
    await flush();
    expect(tr.sentOf('register.resolve')[0]?.input).toEqual({
      at: AT,
      id: id(1),
      choices: [{ field: 'criticality', choice: { choice: 'take_theirs' } }, { field: 'name', choice: { choice: 'edit', value: 'Both' } }],
    });
    expect(target.querySelectorAll('.choice')).toHaveLength(0);
  });

  // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-1
  it('pulls a newer shared revision while it is open, once', async () => {
    let pulled = false;
    const tr = transport((t) => {
      t.on('register.status', () => (pulled ? statusWith({ shared_revision: 6, conflicts: 2 }) : statusWith({ newer_revision: 6 })));
      t.on('register.pull', () => {
        pulled = true;
        return ok({ updated: 1, new_conflicts: 2, revision: 6 });
      });
    });
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null }, tr);
    expect(tr.sentOf('register.pull')).toHaveLength(1);
    expect(words(target.textContent)).toContain('2 items need a choice.');
    buttonNamed('Choose what to keep', target)?.click();
    await flush();
    expect(target.querySelector('[data-widget="change-set-review"]')).not.toBeNull();
  });

  it('says there is news when it could not be got, and does not ask again for the same one', async () => {
    const tr = transport((t) => {
      t.on('register.status', statusWith({ newer_revision: 6 }));
      t.on('register.pull', err('TSRV_FUNCTION_OFF', 'Off.'));
    });
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    try {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null }, tr);
      expect(words(target.textContent)).toContain('Your team has published changes. Get them');
      const asked = tr.sentOf('register.status').length;
      vi.advanceTimersByTime(5_000);
      await flush();
      expect(tr.sentOf('register.status').length).toBeGreaterThan(asked);
      expect(tr.sentOf('register.pull')).toHaveLength(1);
    } finally {
      vi.useRealTimers();
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  it('the ⋯ menu offers no set-up, and Get your team’s changes only with a team', async () => {
    const menu = async (tr: FakeTransport): Promise<string[]> => {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null }, tr);
      (target.querySelector('.menu-host > button') as HTMLButtonElement).click();
      await flush();
      return Array.from(target.querySelectorAll('.menu-host [role="menuitem"]')).map((b) => words(b.textContent));
    };
    const alone = await menu(transport());
    expect(alone.join()).not.toMatch(/team|field/i);
    const shared = await menu(transport((t) => t.on('register.status', ok({ changes: 0, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null }))));
    expect(shared).toContain('Get your team\'s changes');
  });

  it('an error from the register is drawn in its own words', async () => {
    const tr = transport((t) => t.on('register.search', err('RGS_NOT_CONNECTED', "This register isn't shared with a team yet.")));
    const { target } = await draw(ElementList as Component<never>, { tier: 'shared' }, tr);
    expect(words(target.textContent)).toContain("This register isn't shared with a team yet.");
  });

  // spec: ordin-desktop/components/ServiceApi#SVC-RG-2
  it('an agent\'s access shows the level in force, and nothing can be chosen before it is read', async () => {
    const tr = transport((t) => {
      t.on('register.access', ok({ level: 'read_and_edit' }));
      t.on('register.set_access', ok({}));
    });
    const { target } = await draw(RegisterAccess as Component<never>, { workspaceId: id(50), agentInstanceId: id(51) }, tr);
    const radios = Array.from(target.querySelectorAll('input'));
    expect(radios.map((r) => r.checked)).toEqual([false, false, true, false]);
    expect(radios.some((r) => r.disabled)).toBe(false);
    expect(tr.sentOf('register.access')[0]?.input).toEqual({ workspace_id: id(50), agent_instance_id: id(51) });
    radios[0]?.click();
    await flush();
    expect(tr.sentOf('register.set_access')[0]?.input).toEqual({ workspace_id: id(50), agent_instance_id: id(51), level: null });
  });
});

describe('the architecture screens laid out again', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  it('the inventory draws one card per kind in use and names the rest in one line', async () => {
    const tr = transport((t) => t.on('register.report', () => report([
      figureFor('application.active', 12), figureFor('application.archived', 2), figureFor('it_component.active', 4), figureFor('process.active', 0),
    ])));
    const { target } = await draw(ReportFigure as Component<never>, {}, tr);
    expect(Array.from(target.querySelectorAll('.card .number')).map((n) => words(n.textContent))).toEqual(['12', '4']);
    expect(words(target.querySelector('[data-key="application.active"]')?.getAttribute('aria-label'))).toBe('Application: 12. Show them');
    expect(words(target.querySelector('[data-key="application.archived"]')?.textContent)).toBe('2 archived');
    expect(words(target.querySelector('[data-testid="inventory-unused"]')?.textContent)).toContain('Process');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  it('a view with nothing to draw says what would appear', async () => {
    const tr = transport((t) => t.on('register.report', () => report([])));
    for (const view of REGISTER_VIEWS) {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: view.view }, tr);
      expect(target.querySelector('[data-testid="empty-view"]'), view.view).not.toBeNull();
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  it('names the classes of a measure, starts the roadmap ahead and keeps two marks of one place apart', () => {
    expect(wholeClasses(12).map((c) => [c.index, c.from, c.to])).toEqual([[0, 0, 2], [1, 3, 4], [2, 5, 7], [3, 8, 9], [4, 10, 12]]);
    expect(wholeClasses(0)).toEqual([{ index: 0, from: 0, to: 0 }]);
    expect(yearsFrom(new Date('2026-12-26T00:00:00Z'))).toEqual({ from: '2026-01-01', to: '2027-12-31' });
    const [a, b] = [radarPoint(2, 0, 0, 2, 420), radarPoint(2, 0, 1, 2, 420)];
    expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThan(22);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  it('the roadmap axis names at most twelve months, and years on a long range', () => {
    const year = months('2027-01-01', '2027-12-31');
    expect(year).toHaveLength(12);
    expect(year[0]?.label).toBe('Jan 2027');
    const labels = (from: string, to: string) => months(from, to).filter((m) => m.label !== null).map((m) => m.label);
    expect(labels('2026-01-01', '2027-12-31')).toEqual(['Jan 2026', 'Apr', 'Jul', 'Oct', 'Jan 2027', 'Apr', 'Jul', 'Oct']);
    expect(labels('2026-01-01', '2033-12-31')).toEqual(['2026', '2027', '2028', '2029', '2030', '2031', '2032', '2033']);
    expect(months('2027-01-01', '2026-01-01')).toEqual([]);
  });
});

describe('families, models and the two maps', () => {
  const tree = [{ id: 'a', parent: null }, { id: 'b', parent: 'a' }, { id: 'c', parent: 'b' }, { id: 'alone', parent: null }];
  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  it('a capability model is a top-level capability that holds others', () => {
    expect(models(tree).map((m) => m.id)).toEqual(['a']);
    expect(within(tree, 'b').map((m) => m.id)).toEqual(['b', 'c']);
    expect(within(tree, '')).toHaveLength(4);
    expect(treeOrder([...tree].reverse()).map((m) => [m.item.id, m.depth])).toEqual([['alone', 0], ['a', 0], ['b', 1], ['c', 2]]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  it('the radar asks for one family and marks what no application uses', async () => {
    const tr = transport((t) => t.on('register.report', () => report([
      figureFor('tools.assess', [{ id: id(2), name: 'Kafka', in_use: false }]), figureFor('ring_none', 0), figureFor('families', [{ id: id(9), name: 'Data', count: 1 }]),
    ])));
    const { target } = await draw(TechnologyRadar as Component<never>, {}, tr);
    expect(words(target.querySelector('.not-in-use')?.textContent)).toBe('Not in use yet');
    expect(target.querySelector('g.mark')?.classList.contains('hollow')).toBe(true);
    await pick(target.querySelector('select[name="family"]') as HTMLSelectElement, id(9));
    expect((tr.sentOf('register.report').at(-1)?.input as { params: { family?: string } }).params.family).toBe(id(9));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  it('the dependency map draws its links and starts from another element', async () => {
    const { tr, target } = await draw(DependencyMap as Component<never>, {});
    expect((tr.sentOf('register.report')[0]?.input as { params: object }).params).toEqual({ steps: 6 });
    expect(target.querySelectorAll('path.link-line')).toHaveLength(2);
    expect(Array.from(target.querySelectorAll('.in-words li')).map((l) => words(l.textContent))).toEqual(['Payments → Orders: Depends on', 'Orders → Database: Uses']);
    await pick(target.querySelector('select[name="start"]') as HTMLSelectElement, id(13));
    expect((tr.sentOf('register.report').at(-1)?.input as { params: { id?: string } }).params.id).toBe(id(13));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  it('the overlap heat map counts per family and lists what a cell counts', async () => {
    const { target } = await draw(OverlapMap as Component<never>, {});
    // A capability or a family with nothing in it is left out.
    expect(target.querySelectorAll('tbody tr')).toHaveLength(1);
    expect(Array.from(target.querySelectorAll('thead th')).map((h) => words(h.textContent))).toEqual(['Data', 'No family']);
    const cell = target.querySelector(`button.cell[data-column="${id(9)}"]`) as HTMLButtonElement;
    expect(words(cell.getAttribute('aria-label'))).toBe('Invoicing, Data: 2 technologies');
    cell.click();
    await flush();
    expect(Array.from(target.querySelectorAll('.detail .chip')).map((c) => words(c.textContent))).toEqual(['DB1', 'DB2']);
  });

  // Scenario: Happy path — the two maps are drawn alike; Edge case — a capability with one application
  // spec: ordin-desktop/components/ScreensModule#SM-RG-62
  it('draws applications as it draws technologies, with every capability that has one', async () => {
    const box = (n: number, name: string, parent: string | null, ...apps: string[]) =>
      figureFor(id(n), { parent, level: 0, applications: apps.map((a, i) => named(100 + n * 10 + i, a)), value: apps.length }, name);
    const land = report([box(3, 'Invoicing', null, 'Billing', 'Travel booking'), box(15, 'Procurement', null, 'Buying'), box(27, 'Empty', null), box(39, 'Dunning', id(3), 'Letters')]);
    const tr = transport((t) => t.on('register.report', (input) => ((input as { key: string }).key === 'landscape' ? land : OVERLAP)));
    const { target } = await draw(OverlapMap as Component<never>, {}, tr);
    const keys = (): string[] => [...target.querySelectorAll('.keys li')].map((k) => words(k.textContent));
    const technologies = keys();
    await pick(target.querySelector('select[name="shows"]') as HTMLSelectElement, 'application');
    expect(tr.sentOf('register.report').at(-1)?.input).toMatchObject({ key: 'landscape', params: { colour_by: 'application_count' } });
    expect(keys()).toEqual(technologies);
    expect(words(target.querySelector('.hint')?.textContent)).toBe('Each number is how many applications support a capability. Two or more is an overlap.');
    expect([...target.querySelectorAll('thead th')].map((h) => words(h.textContent))).toEqual(['Number', 'Applications']);
    const drawn = (): [string, string, string[]][] => [...target.querySelectorAll('tbody tr')].map((r) => [words(r.querySelector('th')?.textContent), words(r.querySelector('.cell')?.textContent), [...r.querySelectorAll('.chip')].map((c) => words(c.textContent))]);
    expect(drawn()).toEqual([['Invoicing', '2', ['Billing', 'Travel booking']], ['Dunning', '1', ['Letters']], ['Procurement', '1', ['Buying']]]);
    expect(target.querySelector('tbody .cell')?.className).toContain('heat-2');
    const model = [...target.querySelectorAll('select')].find((x) => x.name !== 'shows') as HTMLSelectElement;
    await pick(model, id(3));
    expect(drawn().map((r) => r[0])).toEqual(['Invoicing', 'Dunning']);
  });

  // Scenario: Error path — nothing to compare
  // spec: ordin-desktop/components/ScreensModule#SM-RG-62
  it('says what the map of applications needs when there is nothing', async () => {
    const tr = transport((t) => t.on('register.report', (input) => ((input as { key: string }).key === 'landscape' ? LANDSCAPE(0) : OVERLAP)));
    const { target } = await draw(OverlapMap as Component<never>, {}, tr);
    await pick(target.querySelector('select[name="shows"]') as HTMLSelectElement, 'application');
    expect(words(target.textContent)).toContain('This map needs capabilities and the applications that support them.');
  });
});

describe('adding, changing and deleting by hand', () => {
  const type = (root: ParentNode, field: string, value: string): void => {
    const box = root.querySelector(`[data-field="${field}"]`) as HTMLInputElement;
    box.value = value;
    box.dispatchEvent(new Event(box.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }));
    flushSync();
  };
  const CAPABILITY = { ...FIXTURE[2], element: { ...FIXTURE[2]?.element, name: 'Invoicing', maturity_note: 'Kept', tags: ['core'], external_links: [{ connector: 'x', scope: 's', external_id: '1', exchanged_at: '2026-01-01T00:00:00Z' }] }, meta: { state: 'new', base_revision: null, version: 4 } };
  const editable = (more: (t: FakeTransport) => void = () => undefined) => transport((t) => {
    t.on('register.declarations', ok([{ core_type: 'business_capability', key: 'region', label: 'Region', kind: 'number', enum_values: [] }]));
    t.on('register.get', ok({ element: CAPABILITY, relations: [] }));
    t.on('register.upsert_element', ok(CAPABILITY));
    t.on('register.upsert_relation', ok({ relation: {}, meta: null, tier: 'local', revision: null }));
    t.on('register.delete', ok({}));
    more(t);
  });
  const submit = async (target: HTMLElement, form: string): Promise<void> => {
    target.querySelector(`[data-testid="${form}"]`)?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await flush();
  };

  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  it('a new element starts as an application, with Save as the one main action', async () => {
    const tr = editable((t) => t.on('register.status', ok({ changes: 2, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null })));
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null }, tr);
    (target.querySelector('button[aria-label^="Add an element"]') as HTMLButtonElement).click();
    await flush();
    expect((target.querySelector('[data-field="core_type"]') as HTMLSelectElement).value).toBe('application');
    const kind = target.querySelector('[data-field="core_type"]') as HTMLSelectElement;
    kind.value = 'initiative';
    kind.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    expect(Array.from(target.querySelectorAll('[data-default="true"]')).map((b) => b.getAttribute('aria-label'))).toEqual(['Save']);
    type(target, 'name', 'Move to cloud');
    type(target, 'start', '2027-02-01');
    await submit(target, 'element-form');
    const sent = tr.sentOf('register.upsert_element')[0]?.input as { element: Record<string, unknown>; base?: number };
    expect(sent.element).toMatchObject({ core_type: 'initiative', name: 'Move to cloud', start: '2027-02-01', end: null });
    expect(sent.base).toBeUndefined();
    expect(target.querySelector('[data-testid="element-form"]')).toBeNull();
    expect(target.querySelector('[data-widget="element-card"]')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  it('an edit sends the whole element at the version it was read, and a refusal keeps the form', async () => {
    const tr = editable((t) => t.on('register.upsert_element', err('RGS_VERSION_STALE', 'The element changed since it was read')));
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null }, tr);
    (target.querySelector('[data-widget="element-list"] td button.link') as HTMLButtonElement).click();
    await flush();
    (target.querySelector('[data-widget="element-card"] button[aria-label="Edit…"]') as HTMLButtonElement).click();
    await flush();
    type(target, 'maturity_current', 'L2');
    type(target, 'maturity_target', 'L4');
    type(target, 'extra.region', '7');
    await submit(target, 'element-form');
    const sent = tr.sentOf('register.upsert_element')[0]?.input as { element: Record<string, unknown>; base?: number };
    expect(sent.base).toBe(4);
    expect(sent.element).toMatchObject({ id: id(3), name: 'Invoicing', maturity_current: 'L2', maturity_target: 'L4', maturity_note: 'Kept', tags: ['core'], extra: { region: { kind: 'number', value: 7 } } });
    expect(sent.element.lifecycle).toEqual(FIXTURE[2]?.element.lifecycle);
    expect(sent.element).not.toHaveProperty('external_links');
    expect((target.querySelector('[data-field="maturity_current"]') as HTMLSelectElement).value).toBe('L2');
    expect(target.querySelector('[role="alert"], .error-line, [data-error]') ?? target.querySelector('[data-testid="element-form"]')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  it('a relation is offered from both sides and saved in the right direction', async () => {
    const tr = editable();
    const { target } = await draw(ElementCard as Component<never>, { id: id(3), onedit: () => undefined }, tr);
    (target.querySelector('button[aria-label="Item actions"]') as HTMLButtonElement).click();
    await flush();
    buttonNamed('Add a relation…', target)?.click();
    await flush();
    const kinds = target.querySelector('[data-field="kind"]') as HTMLSelectElement;
    expect(Array.from(kinds.options).map((o) => words(o.textContent))).toEqual(['Choose…', 'Application – Supports – Invoicing', 'Initiative – Changes – Invoicing', 'Objective – Improves – Invoicing']);
    await pick(kinds, 'in.supports.application');
    await pick(target.querySelector('[data-field="other"]') as HTMLSelectElement, id(1));
    await submit(target, 'relation-form');
    expect(tr.sentOf('register.upsert_relation')[0]?.input).toEqual({ at: AT, relation: { kind: 'supports', from: id(1), to: id(3) } });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  it('Delete… asks first, and the shared register offers no change', async () => {
    const tr = editable();
    const { target } = await draw(ElementCard as Component<never>, { id: id(3), onedit: () => undefined }, tr);
    (target.querySelector('button[aria-label="Item actions"]') as HTMLButtonElement).click();
    await flush();
    buttonNamed('Delete…', target)?.click();
    await flush();
    expect(tr.sentOf('register.delete')).toHaveLength(0);
    expect(words(target.querySelector('[role="alertdialog"]')?.textContent)).toContain('Delete Invoicing?');
    buttonNamed('Delete', target)?.click();
    await flush();
    expect(tr.sentOf('register.delete')[0]?.input).toEqual({ at: AT, id: id(3) });
    const shared = await draw(ElementCard as Component<never>, { id: id(3), tier: 'shared', onedit: () => undefined }, editable());
    expect(shared.target.querySelector('button[aria-label="Edit…"]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  it('offers exactly the relations the register accepts', () => {
    const rust = readFileSync(join(__dirname, '../../../../crates/ordin-types/src/domain/register.rs'), 'utf8');
    const short: Record<string, string> = { App: 'application', Comp: 'it_component', Cap: 'business_capability', Proc: 'process', Org: 'organisation', Data: 'data_object', Intf: 'interface', Prov: 'provider', Stack: 'technical_stack', Init: 'initiative', Obj: 'objective', Plat: 'platform' };
    const catalogue = [...rust.matchAll(/^    \("([a-z_]+)", (\w+), (\w+)\),/gm)].map((m) => [m[1], short[m[2] ?? ''], short[m[3] ?? '']]);
    expect(RELATIONS.map((r) => [...r])).toEqual(catalogue);
  });
});

// ---- the roadmap's order, and Settings › Architecture register (SM-RG-25, SM-RG-27) ----

describe('the roadmap in order', () => {
  const wait = (n: number, name: string, more: Record<string, unknown> = {}) => ({ relation: id(900 + n), id: id(n), name, start: '2027-01-01', end: '2027-06-30', drawn: true, clash: null, ...more });
  const initiative = (n: number, name: string, start: string, end: string, more: Record<string, unknown> = {}) => ({ id: id(n), name, start, end, elements: [], replaces: [], waits_for: [], ...more });
  const bill = { id: id(13), name: 'Billing', core_type: 'application', lifecycle: [] };
  const first = initiative(60, 'Clean the data', '2027-01-01', '2027-06-30', { elements: [bill] });
  const second = initiative(61, 'Move the data', '2027-04-01', '2027-09-30', {
    elements: [bill, { ...bill, id: id(1), name: 'CRM' }],
    waits_for: [wait(60, 'Clean the data', { clash: 'starts_early' }), wait(62, 'Hire', { start: null, end: null, drawn: false, clash: 'undated' }), wait(63, 'Tender', { drawn: false })],
  });
  const ORDER = report([
    figureFor(id(11), { objective: id(11), initiatives: [first, second] }, 'Grow'),
    figureFor(id(12), { objective: id(12), initiatives: [second] }, 'Save'),
    figureFor('undated', []),
  ]);
  const ordered = (more: (t: FakeTransport) => void = () => undefined) => transport((t) => {
    t.on('register.report', ORDER);
    more(t);
  });
  const frame = (root: ParentNode, lane: number, n: number) => root.querySelector(`[data-lane="${id(lane)}"] .initiative[data-id="${id(n)}"]`) as HTMLElement;

  // spec: ordin-desktop/components/ScreensModule#SM-RG-25
  it('says in words what each initiative waits for, in every lane, and draws one arrow', async () => {
    const { target } = await draw(RoadmapWidget as Component<never>, { today: new Date('2027-05-01T00:00:00Z') }, ordered());
    for (const lane of [11, 12]) {
      expect(Array.from(frame(target, lane, 61).querySelectorAll('.order')).map((p) => words(p.textContent))).toEqual(['Starts before Clean the data ends', 'Waits for Hire, which has no end date', 'Waits for Tender, outside these dates']);
    }
    const arrows = Array.from(target.querySelectorAll('.waits g'));
    expect(arrows.map((g) => [g.getAttribute('data-from'), g.getAttribute('data-to'), g.classList.contains('clash')])).toEqual([[id(60), id(61), true]]);
    expect(words(arrows[0]?.getAttribute('aria-label'))).toBe('Move the data: Starts before Clean the data ends');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-25
  it('holds the items in the frame of what changes them, and folds them one by one or all at once', async () => {
    const { target } = await draw(RoadmapWidget as Component<never>, { today: new Date('2027-05-01T00:00:00Z') }, ordered());
    const f = frame(target, 11, 61);
    const fold = f.querySelector('.fold') as HTMLButtonElement;
    expect(words(fold.textContent)).toBe('Changes 2 items');
    expect(f.querySelectorAll('.element')).toHaveLength(2);
    expect(words(f.querySelector('.also')?.textContent)).toBe('Also changed by Clean the data');
    fold.click();
    await flush();
    expect(fold.getAttribute('aria-expanded')).toBe('false');
    expect(frame(target, 11, 61).querySelectorAll('.element')).toHaveLength(0);
    expect(frame(target, 11, 60).querySelectorAll('.element')).toHaveLength(1);
    const all = target.querySelector('[name="unfolded"]') as HTMLInputElement;
    expect(all.checked).toBe(true);
    all.click();
    await flush();
    expect(target.querySelectorAll('.element')).toHaveLength(0);
    all.click();
    await flush();
    expect(target.querySelectorAll('.element').length).toBeGreaterThan(3);
  });

  // The Mac's web view gives a pressed button no focus: it goes to the nearest part around it that can take it,
  // here the pane of the view. A menu that closed on that would be gone before the click.
  it('a menu entry chosen with the mouse runs, as the Mac presses it', async () => {
    const press = async (el: HTMLElement): Promise<void> => {
      const kept = !el.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
      if (!kept) el.parentElement?.closest<HTMLElement>('[tabindex]')?.focus();
      await flush();
      if (el.isConnected) el.click();
      await flush();
    };
    const edited: string[] = [];
    const { target } = await draw(RoadmapWidget as Component<never>, { today: new Date('2027-05-01T00:00:00Z'), onedit: (i: string) => edited.push(i) }, ordered());
    target.tabIndex = -1;
    const more = frame(target, 11, 61).querySelector('button[aria-haspopup="menu"]') as HTMLButtonElement;
    await press(more);
    await press(buttonNamed('Edit…', target) as HTMLButtonElement);
    expect(edited).toEqual([id(61)]);
    await press(more);
    await press(more);
    expect(target.querySelector('[role="menuitem"]')).toBeNull();
    await press(more);
    await press(buttonNamed('Add what it changes…', target) as HTMLButtonElement);
    expect((target.querySelector('[data-testid="relation-form"] [data-field="kind"]') as HTMLSelectElement).value).toMatch(/^out\.changes\./);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-25
  it('Waits for… opens the relation form with its kind filled; the team\'s register offers none', async () => {
    const shownForms: (string | undefined)[] = [];
    const before = Element.prototype.scrollIntoView;
    onTestFinished(() => { Element.prototype.scrollIntoView = before; });
    Element.prototype.scrollIntoView = function (this: Element): void { shownForms.push((this as HTMLElement).dataset.testid); };
    const tr = ordered((t) => t.on('register.upsert_relation', ok({ relation: {}, meta: null, tier: 'local', revision: null })));
    const { target } = await draw(RoadmapWidget as Component<never>, { today: new Date('2027-05-01T00:00:00Z'), onedit: () => undefined }, tr);
    (frame(target, 11, 61).querySelector('button[aria-haspopup="menu"]') as HTMLButtonElement).click();
    await flush();
    expect(Array.from(target.querySelectorAll('[role="menuitem"]')).map((b) => words(b.textContent))).toEqual(['Edit…', 'Waits for…', 'Add what it changes…']);
    buttonNamed('Waits for…', target)?.click();
    await flush();
    const kinds = target.querySelector('[data-testid="relation-form"] [data-field="kind"]') as HTMLSelectElement;
    expect(kinds.value).toBe('out.waits_for.initiative');
    // It is drawn above the chart, so it has to come into view by itself, and closing it goes back.
    expect(shownForms).toEqual(['relation-form']);
    expect((document.activeElement as HTMLElement).dataset.field).toBe('other');
    target.querySelector<HTMLButtonElement>('[data-testid="relation-form"] button[aria-label="Cancel"]')?.click();
    await flush();
    expect(target.querySelector('[data-testid="relation-form"]')).toBeNull();
    expect(document.activeElement?.closest<HTMLElement>('.initiative')?.dataset.id).toBe(id(61));
    const shared = await draw(RoadmapWidget as Component<never>, { tier: 'shared', today: new Date('2027-05-01T00:00:00Z') }, ordered());
    expect(shared.target.querySelector('.initiative button[aria-haspopup="menu"]')).toBeNull();
  });
});

describe('export, import and delete', () => {
  const menuOf = async (target: HTMLElement): Promise<string[]> => {
    target.querySelector<HTMLButtonElement>('.screen-header [aria-haspopup="menu"]')?.click();
    await flush();
    return Array.from(target.querySelectorAll('.screen-header [role="menuitem"]')).map((b) => words(b.textContent));
  };
  const TEAM = ok({ changes: 0, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null });
  const list = (tr: FakeTransport) => draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: null }, tr);
  const press = async (name: string, root: ParentNode = document.body): Promise<void> => {
    const b = buttonNamed(name, root);
    if (b === undefined) throw new Error(`no button ${name} in ${words(root.textContent)}`);
    b.click();
    await flush();
  };
  const shared = async (target: HTMLElement): Promise<void> => {
    await pick(target.querySelector('.tier-switch select') as HTMLSelectElement, 'shared');
  };
  const tickBox = async (box: HTMLInputElement | null | undefined): Promise<void> => {
    box?.click();
    await flush();
  };

  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  // spec: ordin-desktop/components/ScreensModule#SM-RG-30
  // spec: ordin-desktop/components/ScreensModule#SM-RG-57
  // spec: ordin-desktop/components/ScreensModule#SM-RG-58
  it('are in the menu of the element list only, and only Export and the PDF on the shared register', async () => {
    const tr = transport((t) => t.on('register.status', TEAM));
    const { target } = await list(tr);
    expect(await menuOf(target)).toEqual(['Add an element…', 'Add a principle…', 'Get your team\'s changes', 'Import…', 'Export…', 'Save the architecture report as PDF…', 'Change register…', 'Delete…']);
    await menuOf(target);
    await shared(target);
    expect(await menuOf(target)).toEqual(['Get your team\'s changes', 'Export…', 'Save the architecture report as PDF…', 'Change register…']);
    const view = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: 'radar' }, transport((t) => t.on('register.status', TEAM)));
    expect(await menuOf(view.target)).toEqual(['Save as PDF…']);
    // Scenario: Error path — a view on the shared revision
    await menuOf(view.target);
    await shared(view.target);
    expect(await menuOf(view.target)).toEqual(['Save as PDF…']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('exports the draft to a named file, says so on the shared register, and keeps the form when the chooser is closed', async () => {
    const tr = transport((t) => {
      t.on('register.status', TEAM);
      t.on('register.export', err('DSK_DIALOG_CANCELLED', ''));
    });
    const { target } = await list(tr);
    await shared(target);
    await menuOf(target);
    await press('Export…');
    expect((target.querySelector('.planning-form input') as HTMLInputElement).value).toMatch(/^Mine \d+ \w+ \d{4}$/);
    expect(words(target.textContent)).toContain('Keep it as you would any document of yours. It holds your draft, not the shared register.');
    await press('Export', target);
    expect(target.querySelector('.planning-form')).not.toBeNull();
    expect(target.querySelector('.error-line')).toBeNull();
    tr.on('register.export', ok({ items: 214, saved_path: 'Architecture register.json' }));
    await press('Export', target);
    expect(tr.sentOf('register.export').at(-1)?.input).toMatchObject({ file_name: expect.stringMatching(/^Mine \d+ \w+ \d{4}$/) });
    expect(words(target.querySelector('.said')?.textContent)).toBe('Saved 214 items to Architecture register.json.');
  });

  const PREVIEW = { import_id: id(700), made_at: '2026-12-01T10:00:00Z', added: 38, changed: 4, same: 172, refused_total: 1,
    rows: [{ id: id(701), item_kind: 'element', name: 'New CRM', change: 'added' }, { id: id(702), item_kind: 'element', name: 'Billing', change: 'changed' }], refused: [{ id: id(703), name: 'Loop', reason: 'RGS_PARENT_LOOP' }] };
  // Scenario: Happy path — an import shows what it would do
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('an import shows what it would do, writes only when asked, and can show what came in', async () => {
    const tr = transport((t) => {
      t.on('register.read_import', ok(PREVIEW));
      t.on('register.apply_import', ok({ added: 38, changed: 4 }));
    });
    const { target } = await list(tr);
    await menuOf(target);
    await press('Import…');
    const text = words(target.textContent);
    for (const part of ['The file was made on 1 December 2026.', '38 new · 4 changed · 172 the same', 'Nothing is deleted by an import.', 'New CRM', 'Billing', '1 item cannot be imported', "Loop An item can't sit under one of its own parts."]) expect(text).toContain(part);
    expect(buttonNamed('Import 38 items', target)?.disabled).toBe(false);
    expect(tr.sentOf('register.apply_import')).toHaveLength(0);
    const update = target.querySelector<HTMLInputElement>('input[name="update"]');
    expect(update?.checked).toBe(false);
    await tickBox(update);
    await press('Import 42 items', target);
    expect(tr.sentOf('register.apply_import').at(-1)?.input).toEqual({ at: AT, import_id: id(700), update: true });
    expect(words(target.querySelector('.said')?.textContent)).toBe('Imported 42 items. Show the changes');
    await press('Show the changes', target);
    expect(target.querySelector('[data-widget="change-set-review"]')).not.toBeNull();
    // With no team there is nowhere to publish to.
    expect(target.querySelector('[data-widget="change-set-review"] .message')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('cannot import nothing', async () => {
    const tr = transport((t) => t.on('register.read_import', ok({ ...PREVIEW, added: 0, changed: 0, rows: [], refused: [], refused_total: 0 })));
    const { target } = await list(tr);
    await menuOf(target);
    await press('Import…');
    expect(buttonNamed('Import 0 items', target)?.disabled).toBe(true);
  });

  // Scenario: Error path — a file of another kind
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('a file of another kind is refused in its own words, and a closed chooser draws nothing', async () => {
    const tr = transport((t) => t.on('register.read_import', err('RGS_IMPORT_UNREADABLE', "That file isn't an architecture register, or it is damaged. Nothing was changed.")));
    const { target } = await list(tr);
    await menuOf(target);
    await press('Import…');
    expect(words(target.querySelector('.error-line')?.textContent)).toContain("That file isn't an architecture register");
    expect(target.querySelector('.planning-form')).toBeNull();
    tr.on('register.read_import', err('DSK_DIALOG_CANCELLED', ''));
    await menuOf(target);
    await press('Import…');
    expect(target.querySelector('.error-line')).toBeNull();
  });

  const COUNT = { elements: 12, relations: 40, planning: 0, fields: 0 };
  const deleting = async (extra: (t: FakeTransport) => void = () => undefined) => {
    const tr = transport((t) => {
      t.on('register.status', TEAM);
      t.on('register.count_deletion', ok(COUNT));
      t.on('register.delete_many', ok(COUNT));
      extra(t);
    });
    const { target } = await list(tr);
    await menuOf(target);
    await press('Delete…');
    return { tr, target, page: target.querySelector('[data-testid="delete-page"]') as HTMLElement };
  };
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('deletes chosen items after showing the same numbers twice', async () => {
    const { tr, target, page: p } = await deleting();
    expect(buttonNamed('Delete 0 items', p)?.disabled).toBe(true);
    expect(tr.sentOf('register.count_deletion')).toHaveLength(0);
    const boxes = p.querySelectorAll<HTMLInputElement>('input[name="chosen"]');
    await tickBox(boxes[0]);
    await tickBox(boxes[1]);
    expect((tr.sentOf('register.count_deletion').at(-1)?.input as { what: { ids: string[] } }).what).toMatchObject({ scope: 'items' });
    expect((tr.sentOf('register.count_deletion').at(-1)?.input as { what: { ids: string[] } }).what.ids).toHaveLength(2);
    expect(words(p.querySelector('.count')?.textContent)).toBe('Deletes 12 elements and 40 relations');
    expect(words(p.textContent)).toContain('Your team’s register does not change until you publish.');
    await press('Delete 52 items', p);
    const dialog = document.querySelector('[role="dialog"]') as HTMLElement;
    expect(words(dialog.textContent)).toContain('Delete 52 items from Mine? Deletes 12 elements and 40 relations');
    expect(tr.sentOf('register.delete_many')).toHaveLength(0);
    await press('Delete 52 items', dialog);
    expect(tr.sentOf('register.delete_many').at(-1)?.input).toMatchObject({ expect: COUNT, what: { scope: 'items' } });
    expect(words(target.querySelector('.said')?.textContent)).toBe('Deleted 52 items.');
    expect(target.querySelector('[data-testid="delete-page"]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('deletes whole kinds, each named with its count', async () => {
    const { tr, page: p } = await deleting();
    await tickBox(p.querySelector<HTMLInputElement>('input[value="kinds"]'));
    expect(Array.from(p.querySelectorAll('.kinds li')).map((l) => words(l.textContent))).toEqual(['Application · 4']);
    await tickBox(p.querySelector<HTMLInputElement>('input[name="kind"]'));
    expect(tr.sentOf('register.count_deletion').at(-1)?.input).toEqual({ at: AT, what: { scope: 'kinds', types: ['application'], targets: false, patterns: false, principles: false } });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-43
  it('offers all principles as one kind, with their count', async () => {
    const { tr, page: p } = await deleting((t) => t.on('register.list_planning', (input) => page((input as { kind: string }).kind === 'principle' ? [planned(principleRecord()), planned(principleRecord({ id: A2, state: 'retired' }))] : [])));
    await tickBox(p.querySelector<HTMLInputElement>('input[value="kinds"]'));
    expect(Array.from(p.querySelectorAll('.kinds li')).map((l) => words(l.textContent))).toEqual(['Application · 4', 'Architecture principles · 2']);
    await tickBox(p.querySelector<HTMLInputElement>('input[name="kind"][value="principles"]'));
    expect(tr.sentOf('register.count_deletion').at(-1)?.input).toEqual({ at: AT, what: { scope: 'kinds', types: [], targets: false, patterns: false, principles: true } });
  });

  // Scenario: Error path — deleting everything by mistake
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('deletes everything only once the number of items is typed', async () => {
    const { tr, page: p } = await deleting();
    await tickBox(p.querySelector<HTMLInputElement>('input[value="everything"]'));
    await press('Delete 52 items', p);
    const dialog = document.querySelector('[role="dialog"]') as HTMLElement;
    const verb = (): HTMLButtonElement => buttonNamed('Delete 52 items', dialog) as HTMLButtonElement;
    expect(verb().disabled).toBe(true);
    verb().click();
    await flush();
    expect(tr.sentOf('register.delete_many')).toHaveLength(0);
    const typed = dialog.querySelector('input') as HTMLInputElement;
    for (const [value, off] of [['51', true], ['52', false]] as const) {
      typed.value = value;
      typed.dispatchEvent(new Event('input', { bubbles: true }));
      await flush();
      expect(verb().disabled).toBe(off);
    }
    verb().click();
    await flush();
    expect(tr.sentOf('register.delete_many').at(-1)?.input).toEqual({ at: AT, what: { scope: 'everything' }, expect: COUNT });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('shows the new numbers when the register changed, and keeps the choice after an export', async () => {
    const { tr, target, page: p } = await deleting((t) => {
      t.on('register.delete_many', err('RGS_VERSION_STALE', ''));
      t.on('register.export', ok({ items: 214, saved_path: 'Before.json' }));
    });
    await tickBox(p.querySelector<HTMLInputElement>('input[name="chosen"]'));
    await press('Export first…', p);
    await press('Export', p);
    expect(words(p.textContent)).toContain('Saved 214 items to Before.json.');
    expect(p.querySelector<HTMLInputElement>('input[name="chosen"]')?.checked).toBe(true);
    tr.on('register.count_deletion', ok({ ...COUNT, elements: 13 }));
    await press('Delete 52 items', p);
    await press('Delete 52 items', document.querySelector('[role="dialog"]') as HTMLElement);
    expect(words(p.querySelector('.count')?.textContent)).toBe('The register changed in the meantime. These are the new numbers. Deletes 13 elements and 40 relations');
    expect(buttonNamed('Delete 53 items', p)).toBeDefined();
    expect(target.querySelector('.error-line')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  it('a publish of more than 2,000 changes says how many go now', async () => {
    const tr = transport((t) => t.on('register.status', ok({ changes: 5_312, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null })));
    const { target } = await draw(ChangeSetReview as Component<never>, {}, tr);
    expect(words(target.textContent)).toContain('Publishes 2,000 of 5,312 changes. Publish again for the rest.');
    expect(buttonNamed('Publish 2,000 changes', target)).toBeDefined();
    await tickBox(target.querySelector<HTMLInputElement>('input[type="checkbox"]'));
    expect(buttonNamed('Publish 39 changes', target)).toBeDefined();
  });
});

describe('Settings › Architecture registers', () => {
  const FIELD = { decl: { core_type: 'application', key: 'cost_centre', label: 'Cost centre', kind: 'enum', enum_values: ['North', 'South'] }, elements: 12 };
  const FREE = { decl: { core_type: 'provider', key: 'region', label: 'Region', kind: 'string', enum_values: [] }, elements: 0 };
  /** A build that still carries registers through a team server lists the group `team`. */
  const BY_SERVER = [...GROUPS, 'team'];
  const settings = (more: (t: FakeTransport) => void = () => undefined, groups = GROUPS) => transport((t) => {
    t.on('register.field_use', ok([FREE, FIELD]));
    t.on('register.declare_field', ok({}));
    t.on('register.remove_field', ok({}));
    t.on('register.pull', ok({ changes: 0, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null }));
    more(t);
  }, groups);
  const withServer = (t: FakeTransport): void => {
    t.on('servers.list', ok([{ server_connection_id: id(200), display_name: 'Studio server', address: 'https://studio', state: 'connected', backend: SERVER, as_of: null }]));
    const local = t.replies.get('service.hello');
    t.on('service.hello', (input, envelope) =>
      envelope.backend === SERVER ? ok(hello(SERVER, ['service', 'team'])) : typeof local === 'function' ? local(input, envelope) : (local as never));
    const team = (n: number, name: string, functions: string[]) => ({ team_id: id(n), name, role: 'member', functions, revision: 4 });
    t.on('team.mine', ok([team(77, 'Platform', ['workspace', 'register']), team(78, 'Notes only', ['workspace'])]));
    t.on('register.connect_team', () => {
      t.on('register.status', ok({ changes: 0, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null }));
      return ok({ changes: 0, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null });
    });
  };
  /** Opens the first register's team and extra fields. */
  const choose = async (target: HTMLElement, n = 0): Promise<void> => {
    target.querySelectorAll<HTMLButtonElement>('tr[data-register] th button')[n]?.click();
    await flush();
  };
  const type = (root: ParentNode, field: string, value: string): void => {
    const box = root.querySelector(`[data-field="${field}"]`) as HTMLInputElement;
    box.value = value;
    box.dispatchEvent(new Event(box.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }));
    flushSync();
  };

  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  it('without a team server it says so and opens Servers', async () => {
    let opened = 0;
    const { target } = await draw(ArchitectureRegister as Component<never>, { onservers: () => (opened += 1) }, settings(undefined, BY_SERVER));
    await choose(target);
    expect(words(target.querySelector('[data-testid="register-team"]')?.textContent)).toContain('Your register is on this computer only. Connect a team server first.');
    buttonNamed('Open Servers', target)?.click();
    expect(opened).toBe(1);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  it('lists the teams that share a register, connects one, and then offers another only on request', async () => {
    const tr = settings(withServer, BY_SERVER);
    const { target } = await draw(ArchitectureRegister as Component<never>, { onservers: () => undefined }, tr);
    await choose(target);
    const labels = Array.from(target.querySelectorAll('fieldset label')).map((l) => words(l.textContent));
    expect(labels).toHaveLength(1);
    expect(labels[0]).toContain('Platform on');
    expect(buttonNamed('Connect', target)?.disabled).toBe(true);
    (target.querySelector('input[type="radio"]') as HTMLInputElement).click();
    await flush();
    buttonNamed('Connect', target)?.click();
    await flush();
    expect(tr.sentOf('register.connect_team')[0]?.input).toEqual({ at: NAMED, backend: SERVER, team_id: id(77) });
    // Connecting is setting up; the pull is the main register's of a workspace that uses it.
    expect(tr.sentOf('register.pull').map((e) => e.input)).toEqual([{ at: AT }]);
    expect(words(target.querySelector('[data-testid="register-team"]')?.textContent)).toMatch(/^Connected to Platform on .*Change team…$/);
    expect(target.querySelector('fieldset')).toBeNull();
    buttonNamed('Change team…', target)?.click();
    await flush();
    expect(target.querySelector('fieldset')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  it('lists the extra fields by kind with their use, and a field in use cannot be removed', async () => {
    const tr = settings();
    const { target } = await draw(ArchitectureRegister as Component<never>, { onservers: () => undefined }, tr);
    await choose(target);
    const rows = Array.from(target.querySelectorAll('tr[data-key]'));
    expect(rows.map((r) => Array.from(r.children).slice(0, 5).map((c) => words(c.textContent)))).toEqual([
      ['Application', 'Cost centre', 'Choice', 'North, South', 'Used by 12 items'],
      ['Supplier', 'Region', 'Text', '–', 'Not used'],
    ]);
    const open = async (n: number): Promise<HTMLButtonElement> => {
      (rows[n]?.querySelector('button[aria-haspopup="menu"]') as HTMLButtonElement).click();
      await flush();
      return Array.from(target.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')).at(-1) as HTMLButtonElement;
    };
    const held = await open(0);
    expect(held.getAttribute('aria-disabled')).toBe('true');
    expect(words(held.textContent)).toContain('Used by 12 items');
    held.click();
    await flush();
    expect(target.ownerDocument.querySelector('[role="alertdialog"]')).toBeNull();
    held.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    await flush();
    (await open(1)).click();
    await flush();
    buttonNamed('Remove the field', target.ownerDocument)?.click();
    await flush();
    expect(tr.sentOf('register.remove_field').map((s) => s.input)).toEqual([{ at: NAMED, core_type: 'provider', key: 'region' }]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  it('fills the name in the register from the label, and an edit adds choices without losing one', async () => {
    const tr = settings();
    const { target } = await draw(ArchitectureRegister as Component<never>, { onservers: () => undefined }, tr);
    await choose(target);
    const submit = async (): Promise<void> => {
      target.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      await flush();
    };
    (target.querySelector('button[aria-label="Add a field…"]') as HTMLButtonElement).click();
    await flush();
    type(target, 'label', 'Año de Compra (2)');
    expect((target.querySelector('[data-field="key"]') as HTMLInputElement).value).toBe('ano_de_compra_2');
    await submit();
    expect(tr.sentOf('register.declare_field')[0]?.input).toEqual({ at: NAMED, field: { core_type: 'application', key: 'ano_de_compra_2', label: 'Año de Compra (2)', kind: 'string', enum_values: [] } });
    (target.querySelector('tr[data-key] button[aria-haspopup="menu"]') as HTMLButtonElement).click();
    await flush();
    buttonNamed('Edit…', target)?.click();
    await flush();
    expect((target.querySelector('[data-field="key"]') as HTMLInputElement).disabled).toBe(true);
    type(target, 'values', 'East\nNorth');
    await submit();
    expect(tr.sentOf('register.declare_field')[1]?.input).toMatchObject({ field: { key: 'cost_centre', enum_values: ['North', 'South', 'East'] } });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  it('a kind without extra fields says in the form where to add one', async () => {
    const { target } = await draw(ElementForm as Component<never>, { onclose: () => undefined, onsaved: () => undefined }, transport((t) => t.on('register.declarations', ok([]))));
    expect(words(target.querySelector('[data-testid="extra-hint"]')?.textContent)).toBe('You can add fields of your own in Settings › Architecture registers.');
  });

  const OTHER = { id: id(61), name: 'Group standards', elements: 7, team: null, main_of: [] };
  const menuOfRow = async (target: HTMLElement, n: number, name: string): Promise<void> => {
    target.querySelectorAll<HTMLButtonElement>('tr[data-register] button[aria-haspopup="menu"]')[n]?.click();
    await flush();
    buttonNamed(name, target)?.click();
    await flush();
  };

  // spec: ordin-desktop/components/ScreensModule#SM-RG-37
  it('lists every register, makes one and renames one, with the plus as its one main action', async () => {
    const tr = settings((t) => {
      t.on('register.list', ok([OTHER, MINE]));
      t.on('register.create', err('RGS_REGISTER_NAME', 'Taken.'));
      t.on('register.rename', ok(OTHER));
    });
    const { target } = await draw(ArchitectureRegister as Component<never>, { onservers: () => undefined }, tr);
    const rows = Array.from(target.querySelectorAll('tr[data-register]')).map((r) => Array.from(r.children).slice(0, 4).map((c) => words(c.textContent)));
    expect(rows).toEqual([['Group standards', '7', 'Not used in any workspace', '–'], ['Mine', '40', 'Used in 1 workspace that is archived or in the bin', '–']]);
    expect(target.querySelector('[data-testid="register-set-up"]')).toBeNull();
    expect(Array.from(target.querySelectorAll('[data-default="true"]')).map((b) => b.getAttribute('aria-label'))).toEqual(['New register…']);
    (target.querySelector('[data-default="true"]') as HTMLButtonElement).click();
    await flush();
    expect(document.activeElement).toBe(target.querySelector('[data-field="name"]'));
    type(target, 'name', 'Mine');
    target.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await flush();
    // Refused: the form keeps what was typed.
    expect(tr.sentOf('register.create')[0]?.input).toEqual({ name: 'Mine' });
    expect((target.querySelector('[data-field="name"]') as HTMLInputElement).value).toBe('Mine');
    buttonNamed('Cancel', target)?.click();
    (target.querySelector('button[aria-label="Cancel"]') as HTMLButtonElement | null)?.click();
    await flush();
    await menuOfRow(target, 0, 'Rename…');
    type(target, 'name', 'Standards');
    target.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await flush();
    expect(tr.sentOf('register.rename')[0]?.input).toEqual({ register: OTHER.id, name: 'Standards' });
    expect(target.querySelector('tr[data-register]')).not.toBeNull();
  });

  // Scenario: Error path — a team that is taken
  // spec: ordin-desktop/components/ScreensModule#SM-RG-37
  it('a team another register is connected to is disabled and says which', async () => {
    const tr = settings((t) => {
      withServer(t);
      t.on('register.list', ok([{ ...MINE, team: [SERVER, id(77)] }, OTHER]));
    }, BY_SERVER);
    const { target } = await draw(ArchitectureRegister as Component<never>, { onservers: () => undefined }, tr);
    await choose(target, 1);
    expect(document.activeElement).toBe(target.querySelector('#settings-register-one'));
    const team = target.querySelector('fieldset label');
    expect((team?.querySelector('input') as HTMLInputElement).disabled).toBe(true);
    expect(words(team?.textContent)).toMatch(/^Platform on .* Used by Mine$/);
  });

  // Scenario: Error path — a register that changed while the person confirmed
  // spec: ordin-desktop/components/ScreensModule#SM-RG-37
  it('deletes a register only by its name, and shows the new numbers when they changed', async () => {
    const contents = (elements: number) => ({ elements, relations: 380, planning: 6, fields: 0, unpublished: 2, main_of: [WORKSPACE] });
    let held = 214;
    const tr = settings((t) => {
      t.on('register.list', () => ok([MINE, { ...OTHER, team: [SERVER, id(77)] }]));
      t.on('register.contents', () => ok(contents(held)));
      t.on('register.delete_register', (input) => ((input as { expect: { elements: number } }).expect.elements === held ? ok({}) : err('RGS_VERSION_STALE', '')));
    });
    const { target } = await draw(ArchitectureRegister as Component<never>, { onservers: () => undefined }, tr);
    await menuOfRow(target, 1, 'Delete…');
    const part = (): string => words(target.querySelector('[data-testid="delete-register"]')?.textContent);
    expect(document.activeElement?.id).toBe('register-delete-register-heading');
    for (const text of ['Deletes 214 elements, 380 relations and 6 parts of targets and patterns', 'Used in 1 workspace', '2 changes are not published.', 'Your team’s register stays as it is.', 'Export first…']) expect(part()).toContain(text);
    const verb = (): HTMLButtonElement => buttonNamed('Delete this register', target) as HTMLButtonElement;
    expect(verb().disabled).toBe(true);
    type(target, 'typed', 'Mine');
    expect(verb().disabled).toBe(true);
    type(target, 'typed', 'Group standards');
    held = 215;
    verb().click();
    await flush();
    expect(part()).toContain('The register changed in the meantime. These are the new numbers.');
    expect(part()).toContain('Deletes 215 elements');
    expect(verb().disabled).toBe(true);
    type(target, 'typed', 'Group standards');
    verb().click();
    await flush();
    expect(tr.sentOf('register.delete_register').at(-1)?.input).toEqual({ register: OTHER.id, expect: contents(215) });
    expect(target.querySelector('[data-testid="delete-register"]')).toBeNull();
  });
});


describe('choosing a register', () => {
  const OTHER = { id: id(61), name: 'Group standards', elements: 7, team: null, main_of: [] as string[] };
  const named = (r: { id: string; name: string }) => ({ id: r.id, name: r.name });
  const screen = (tr: FakeTransport, instance: string | null = 'radar') => draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance }, tr);
  const change = async (box: HTMLInputElement | HTMLSelectElement | null, value: string): Promise<void> => {
    if (box === null) throw new Error('no field');
    box.value = value;
    box.dispatchEvent(new Event(box.tagName === 'SELECT' ? 'change' : 'input', { bubbles: true }));
    await flush();
  };
  const registersForm = async (target: HTMLElement): Promise<void> => {
    target.querySelector<HTMLButtonElement>('.screen-header [aria-haspopup="menu"]')?.click();
    await flush();
    buttonNamed('Change register…', target)?.click();
    await flush();
  };
  const submit = async (target: HTMLElement): Promise<void> => {
    target.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await flush();
  };
  /** A backend whose workspace uses what was last chosen. */
  const choosing = (registers: (typeof OTHER)[], main: { id: string; name: string } | null = null, more: (t: FakeTransport) => void = () => undefined) => transport((t) => {
    let used: { main: { id: string; name: string } | null } = { main };
    const all = [...registers];
    t.on('register.list', () => ok(all));
    t.on('register.workspace', () => ok(used));
    t.on('register.set_workspace', (input) => {
      const i = input as { main: string };
      const of = (x: string) => named(all.find((r) => r.id === x) ?? OTHER);
      used = { main: of(i.main) };
      return ok(used);
    });
    t.on('register.create', (input) => {
      const i = input as { name: string; main_of?: string };
      const made = { ...OTHER, id: id(70), name: i.name, elements: 0 };
      all.push(made);
      if (i.main_of !== undefined) used = { main: named(made) };
      return ok(made);
    });
    more(t);
  });

  // Scenario: Happy path — the first time in a workspace; Edge case — leaving without choosing
  // spec: ordin-desktop/components/ScreensModule#SM-RG-32
  it('asks once which register the workspace uses, then draws the view that was asked for', async () => {
    const tr = choosing([OTHER]);
    const { target } = await screen(tr);
    expect(words(target.textContent)).toContain('Which register does this workspace use?');
    expect(words(target.textContent)).toContain('Everything you add or change here goes to the register you choose. You can change this later.');
    expect(target.querySelector('[data-widget]')).toBeNull();
    // The question has the one main action, and nothing of a register is offered or read before the answer.
    expect(Array.from(target.querySelectorAll('[data-default="true"]')).map((b) => words(b.textContent))).toEqual(['Use this register']);
    expect(target.querySelector('.screen-header [aria-haspopup="menu"]')).toBeNull();
    expect(tr.sent.filter((e) => 'at' in (e.input as object))).toHaveLength(0);
    // The only register there is is chosen, and has the focus.
    const radio = target.querySelector<HTMLInputElement>(`input[value="${OTHER.id}"]`);
    expect(radio?.checked).toBe(true);
    expect(document.activeElement).toBe(radio);
    expect(words(radio?.closest('label')?.textContent)).toContain('7 elements');
    expect([...tr.sentOf('register.create'), ...tr.sentOf('register.set_workspace')]).toHaveLength(0);
    await submit(target);
    expect(tr.sentOf('register.set_workspace')[0]?.input).toEqual({ workspace_id: WORKSPACE, main: OTHER.id });
    expect(target.querySelector('[data-widget="technology-radar"]')).not.toBeNull();
    expect(words(target.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Group standards');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-32
  it('with several registers chooses none, and with none offers only a new one', async () => {
    const several = await screen(choosing([OTHER, { ...OTHER, id: id(62), name: 'Risk' }]));
    expect(several.target.querySelector('input:checked')).toBeNull();
    expect(buttonNamed('Use this register', several.target)?.disabled).toBe(true);
    const tr = choosing([]);
    const { target } = await screen(tr, null);
    expect(target.querySelectorAll('input[type="radio"]')).toHaveLength(1);
    await change(target.querySelector('[data-field="name"]'), 'Payments programme');
    await submit(target);
    expect(tr.sentOf('register.create')[0]?.input).toEqual({ name: 'Payments programme', main_of: WORKSPACE });
    expect(target.querySelector('[data-widget="element-list"]')).not.toBeNull();
    expect(words(target.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Payments programme');
  });

  // Scenario: Edge case — the team offers one
  // spec: ordin-desktop/components/ScreensModule#SM-RG-71
  it('chooses the register of the team first', async () => {
    const tr = choosing([]);
    const named = { place: { host: 'github.com', repository: 'acme/a', branch: 'main', folder: 'architecture-register' }, name: 'Theirs' };
    tr.on('team_knowledge.status', ok({ team_workspace: { state: 'team', register: named } }));
    const { target } = await screen(tr, null);
    expect(target.querySelector<HTMLInputElement>('input[value="team"]')?.checked).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-31
  it('names the register and who else uses it on every view and over its forms', async () => {
    const tr = choosing([{ ...OTHER, main_of: [WORKSPACE, id(51)] }], named(OTHER));
    for (const { view } of REGISTER_VIEWS) {
      const { target } = await screen(tr, view);
      expect(words(target.querySelector('[data-testid="register-name"]')?.textContent), view).toBe('Group standards · Also used in 1 workspace that is archived or in the bin');
    }
    const { target } = await screen(tr, null);
    (target.querySelector('.screen-header button[aria-label^="Add an element"]') as HTMLButtonElement).click();
    await flush();
    expect(target.querySelector('form')).not.toBeNull();
    expect(target.querySelector('[data-testid="register-name"]')).not.toBeNull();
  });

  // Scenario: another register is chosen
  // spec: ordin-desktop/components/ScreensModule#SM-RG-51
  it('changes the register from one list, and says where changes will go', async () => {
    const tr = choosing([{ ...OTHER, main_of: [WORKSPACE] }, { ...OTHER, id: id(62), name: 'Risk', elements: 1 }], named(OTHER));
    const { target } = await screen(tr, null);
    await registersForm(target);
    const rows = Array.from(target.querySelectorAll('fieldset label')).map((l) => words(l.textContent));
    expect(rows).toEqual(['Group standards7 elements · Used in 1 workspace that is archived or in the bin', 'Risk1 element', 'A new register']);
    const radio = (value: string) => target.querySelector<HTMLInputElement>(`input[name="register"][value="${value}"]`);
    expect(radio(OTHER.id)?.checked).toBe(true);
    expect(words(target.textContent)).not.toContain('Changes made in this workspace will go to');
    radio(id(62))?.click();
    await flush();
    expect(words(target.textContent)).toContain('Changes made in this workspace will go to Risk. The agents here keep their level of access, for that register.');
    await submit(target);
    expect(tr.sentOf('register.set_workspace').map((e) => e.input)).toEqual([{ workspace_id: WORKSPACE, main: id(62) }]);
    expect(words(target.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Risk');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-51
  it('makes a new register for the workspace, and a refusal keeps what was typed', async () => {
    const tr = choosing([OTHER], named(OTHER));
    const make = tr.replies.get('register.create');
    tr.on('register.create', err('RGS_REGISTER_NAME', 'Taken.'));
    const { target } = await screen(tr, null);
    await registersForm(target);
    target.querySelector<HTMLInputElement>('input[value="new"]')?.click();
    await flush();
    expect(target.querySelector<HTMLButtonElement>('.planning-form button[aria-label="Save"]')?.disabled).toBe(true);
    await change(target.querySelector('[data-field="name"]'), 'Payments');
    expect(words(target.textContent)).toContain('will go to Payments.');
    await submit(target);
    expect(target.querySelector('.error-line')).not.toBeNull();
    expect(target.querySelector<HTMLInputElement>('[data-field="name"]')?.value).toBe('Payments');
    tr.on('register.create', make as never);
    await submit(target);
    expect(tr.sentOf('register.create').at(-1)?.input).toEqual({ name: 'Payments', main_of: WORKSPACE });
    expect(tr.sentOf('register.set_workspace')).toHaveLength(0);
    expect(words(target.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Payments');
  });

  // An element half typed for one register must not be saved into another.
  // spec: ordin-desktop/components/ScreensModule#SM-RG-31
  it('an open screen follows a change of register made elsewhere, and closes what was open', async () => {
    const tr = choosing([MINE as never, OTHER], named(MINE));
    const { target } = await screen(tr, null);
    (target.querySelector('.screen-header button[aria-label^="Add an element"]') as HTMLButtonElement).click();
    await flush();
    expect(target.querySelector('form')).not.toBeNull();
    tr.on('register.workspace', ok({ main: named(OTHER) }));
    registersChanged();
    await flush();
    expect(target.querySelector('form')).toBeNull();
    expect(words(target.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Group standards');
    tr.on('register.workspace', ok({ main: null }));
    registersChanged();
    await flush();
    expect(target.querySelector('[data-testid="first-register"]')).not.toBeNull();
  });

  it('a list that cannot be read says so and can be tried again', async () => {
    const tr = transport((t) => t.on('register.workspace', err('RGS_STORE', '')));
    const { target } = await screen(tr);
    expect(target.querySelector('.error-line')).not.toBeNull();
    expect(target.querySelector('[data-testid="first-register"]')).toBeNull();
    expect(target.querySelector('[data-widget]')).toBeNull();
  });
});

// ---- target architectures and reference patterns (SM-RG-16 to SM-RG-20) ----

const T1 = id(300);
const [S1, S2] = [id(301), id(302)];
const P1 = id(400);
const planned = (record: Record<string, unknown>, state = 'clean') => ({ record, meta: { state, base_revision: null, version: 3 }, tier: 'local', revision: null });
const targetRecord = (more: Record<string, unknown> = {}) => ({ kind: 'target', id: T1, name: 'One platform', date: '2027-12-31', description: '', scope: 'Selling', state: 'draft', status: 'active', objectives: [], leads_to: null, owner_note: null, review_on: null, ...more });
const lineRecord = (n: number, more: Record<string, unknown> = {}) => ({ kind: 'target_line', id: id(310 + n), target: T1, outcome: 'retire', item: id(1), item_name: 'CRM Classic', initiatives: [], ...more });
const lineRow = (n: number, more: Record<string, unknown> = {}) => ({ line: id(310 + n), name: 'CRM Classic', outcome: 'retire', item: named(1, 'CRM Classic'), proposed: null, replacement: null, proposed_replacement: null, status: 'not_planned', reason: 'no_dates', initiatives: [], suggestions: [{ id: id(10), name: 'Item 10', core_type: 'initiative' }], ...more });
const LINES = [lineRecord(0), lineRecord(1, { outcome: 'change', item_name: 'Billing' }), lineRecord(2, { outcome: 'introduce', item: null, item_name: 'New CRM', proposed: { core_type: 'application', name: 'New CRM' } })];
const GAP = report([
  figureFor('summary', { met: 14, planned: 5, not_planned: 3, total: 22 }),
  figureFor('lines', [
    lineRow(0),
    lineRow(1, { name: 'Billing', outcome: 'change', status: 'planned', reason: null, initiatives: [{ id: id(10), name: 'Item 10', core_type: 'initiative' }], suggestions: [] }),
    lineRow(2, { name: 'New CRM', outcome: 'introduce', item: null, proposed: { core_type: 'application', name: 'New CRM' }, reason: null, suggestions: [] }),
  ]),
  figureFor('stages', [{ id: S1, name: 'First', date: '2027-03-31', met: 1, total: 2 }]),
  figureFor('timing', [{ line: id(310), name: 'CRM Classic', problem: 'dependent_left', other: named(13, 'Billing') }]),
  figureFor('unassigned', [{ id: id(22), name: 'Someday', core_type: 'initiative' }]),
]);
const roleRow = (n: number, name: string, result: string, more: Record<string, unknown> = {}) => ({ pattern: { id: P1, name: 'Web app' }, application: named(1, 'Shop'), following: id(420), role: { id: id(410 + n), name, required: true, expects: 'it_component' }, result, elements: [], exception: null, ...more });
const CHECK = report([figureFor('rows', [
  roleRow(0, 'Database', 'missing'),
  roleRow(1, 'Queue', 'exception', { exception: { id: id(430), reason: 'Moving soon', ends_on: '2027-03-31' } }),
  roleRow(2, 'Cache', 'met', { elements: [{ id: id(2), name: 'Redis', core_type: 'it_component' }] }),
]), figureFor('summary', {})]);
const roleRecord = (n: number, name: string) => ({ kind: 'pattern_role', id: id(410 + n), pattern: P1, name, description: '', required: true, expects: 'it_component', approved: [], family: null });
const PATTERN = { kind: 'pattern', id: P1, name: 'Web app', description: '', status: 'active', owner_note: null, review_on: '2020-03-01' };

const viewNode = (key: string, name: string, more: Record<string, unknown> = {}) => ({ key, id: key.startsWith('line:') ? null : key, name, core_type: 'application', line: null, outcome: null, status: null, today: true, target: true, context: true, ...more });
const VIEW = report([
  figureFor('nodes', [
    viewNode(id(1), 'CRM Classic', { line: id(310), outcome: 'retire', status: 'not_planned', target: false, context: false }),
    viewNode(id(13), 'Billing', { line: id(311), outcome: 'change', status: 'met', context: false }),
    viewNode(`line:${id(312)}`, 'New CRM', { line: id(312), outcome: 'introduce', status: 'not_planned', today: false, context: false }),
    viewNode(id(3), 'Invoicing', { core_type: 'business_capability' }),
  ]),
  figureFor('links', [
    { from: id(1), to: id(3), kind: 'supports', relation: id(90), today: true, target: false, assumed: false },
    { from: id(13), to: id(3), kind: 'supports', relation: id(91), today: true, target: true, assumed: false },
  ]),
], true);

/** A register with a target, its lines, a pattern and one follower; `target` changes what the target holds. */
const planning = (target: Record<string, unknown> = {}, extra: (t: FakeTransport) => void = () => undefined): FakeTransport => transport((t) => {
  const patternParts = [roleRecord(0, 'Database'), roleRecord(1, 'Queue'), roleRecord(2, 'Cache'), { kind: 'pattern_following', id: id(420), pattern: P1, application: id(1) },
    { kind: 'pattern_exception', id: id(430), following: id(420), role: id(411), reason: 'Moving soon', ends_on: '2027-03-31' },
    { kind: 'pattern_link', id: id(440), pattern: P1, from: null, to: id(410), link: 'stores_in', label: null },
    { kind: 'pattern_link', id: id(441), pattern: P1, from: id(411), to: id(410), link: 'sends_events', label: 'orders' }];
  t.on('register.list_planning', (input) => {
    const { kind } = input as { kind: string };
    const all = [targetRecord(target), targetRecord({ id: id(303), name: 'Settled', state: 'agreed' }), PATTERN, ...patternParts];
    return page(all.filter((r) => r.kind === kind).map((r) => planned(r)));
  });
  t.on('register.get_planning', (input) => ((input as { id: string }).id === P1
    ? ok({ record: planned(PATTERN), children: patternParts.map((r) => planned(r)), names: [{ id: id(1), name: 'Shop', core_type: 'application', gone: false }] })
    : ok({ record: planned(targetRecord(target)), children: LINES.map((l) => planned(l)), names: [{ id: id(1), name: 'CRM Classic', core_type: 'application', gone: false }] })));
  t.on('register.upsert_planning', (input) => ok(planned({ id: T1, ...(input as { record: Record<string, unknown> }).record })));
  t.on('register.delete', ok({}));
  t.on('register.report', (input) => {
    const { key, params } = input as { key: string; params: Record<string, unknown> };
    if (key === 'target_gap') return GAP;
    if (key === 'pattern_check') return CHECK;
    if (key === 'target_view') return VIEW;
    if (key !== 'roadmap' || params.target === undefined) return ROADMAP;
    return report([figureFor('target', { id: T1, name: 'One platform', date: '2027-12-31', stages: [{ id: S1, name: 'First', date: '2027-03-31' }, { id: S2, name: 'Second', date: '2027-08-31' }] })]);
  });
  extra(t);
});
const onScreen = (view: string, tr: FakeTransport) => draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: view }, tr);
const click = async (name: string, root?: ParentNode): Promise<void> => {
  const b = buttonNamed(name, root);
  if (b === undefined) throw new Error(`no button ${name} in ${words((root ?? document.body).textContent)}`);
  b.click();
  await flush();
};
/** Opens the ⋯ menu of `part` from the keyboard and returns its entries. */
const menuOf = async (part: Element | null | undefined): Promise<HTMLButtonElement[]> => {
  const b = part?.querySelector<HTMLButtonElement>('[aria-haspopup="menu"]');
  if (b?.getAttribute('aria-expanded') === 'false') b.click();
  await flush();
  return Array.from(part?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? []);
};
const entries = async (part: Element | null | undefined): Promise<string[]> => (await menuOf(part)).map((b) => words(b.textContent));
const fromMenu = async (part: Element | null | undefined, name: string): Promise<void> => {
  (await menuOf(part)).find((b) => words(b.textContent) === name)?.click();
  await flush();
};
const set = async (target: HTMLElement, field: string, value: string): Promise<void> => {
  const box = target.querySelector<HTMLInputElement>(`[data-field="${field}"]`);
  if (box === null) throw new Error(`no field ${field}`);
  box.value = value;
  box.dispatchEvent(new Event('input', { bubbles: true }));
  box.dispatchEvent(new Event('change', { bubbles: true }));
  await flush();
};
const submit = async (target: HTMLElement): Promise<void> => {
  target.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  await flush();
};
const recordsSent = (tr: FakeTransport): Record<string, unknown>[] => tr.sentOf('register.upsert_planning').map((e) => (e.input as { record: Record<string, unknown> }).record);

// ---- architecture principles ----
const A1 = id(701);
const A2 = id(702);
const principleRecord = (more: Record<string, unknown> = {}) => ({
  kind: 'principle', id: A1, name: 'Buy before build', code: 'APP-1', area: 'application', strength: 'must', state: 'agreed', agreed_at: '2026-12-27T10:00:00Z', statement: 'We buy what the market offers.',
  rationale: 'It costs less.', implications: ['Look at the market first.'], test: 'Is there a product for it?', applies_to: { types: ['application'], tags: [] }, sources: [], objectives: [id(11)], patterns: [], initiatives: [],
  clashes: [{ principle: A2, note: 'Safety first.' }], owner_note: null, review_on: '2020-03-01', ...more,
});
const standRow = (n: number, name: string, result: string, more: Record<string, unknown> = {}) => ({
  principle: { id: A1, name: 'Buy before build' }, element: { id: id(n), name, core_type: 'application' }, result, assessment: null, exception: null, element_changed_at: '2026-12-20T10:00:00Z', suggestion: null, second: null, ...more,
});
const assessed = (n: number, result: string, note: string | null = null, more: Record<string, unknown> = {}) => ({ assessment: { id: id(n), result, note, made_at: '2026-12-26T10:00:00Z', made_by: 'person', earlier_wording: false, ...more } });
const STANDS = [
  standRow(1, 'Billing', 'departs', assessed(711, 'departs', 'Built here.')),
  standRow(13, 'Ledger', 'accepted', { ...assessed(712, 'departs', 'Old.'), exception: { id: id(720), reason: 'Moves in spring', ends_on: '2027-03-31', ended: false, initiative: null } }),
  standRow(25, 'Payroll', 'follows', assessed(713, 'follows', null, { made_by: 'agent', earlier_wording: true })),
  standRow(37, 'Portal', 'not_assessed', { suggestion: { pattern: { id: P1, name: 'Web app' } } }),
];
const COUNTS = { principle: { id: A1, name: 'Buy before build', code: 'APP-1', area: 'application', strength: 'must' }, follows: 1, not_relevant: 0, accepted: 1, departs: 1, departs_explained: 0, not_assessed: 1, total: 4, by_agent: 1, earlier_wording: 1, suggested: 1 };
const standing = (rows = STANDS, results?: string[], counts: Record<string, unknown> = {}, truncated = false) =>
  report([figureFor('summary', [{ ...COUNTS, ...counts }]), figureFor('rows', rows.filter((r) => results === undefined || results.includes(r.result)))], truncated);
/** A register with one principle that is agreed, unless told otherwise, and one draft that clashes with it. */
const principled = (more: Record<string, unknown> = {}, extra: (t: FakeTransport) => void = () => undefined): FakeTransport => transport((t) => {
  const records = [principleRecord(more), principleRecord({ id: A2, name: 'Keep data safe', code: 'APP-1', area: 'security', strength: 'should', state: 'draft', agreed_at: null, statement: 'Data is kept safe.', clashes: [], review_on: null })];
  const parts = [{ kind: 'principle_assessment', id: id(711), principle: A1, element: id(1), result: 'departs', note: 'Built here.', made_at: '2026-12-26T10:00:00Z', made_by: 'person' },
    { kind: 'principle_assessment', id: id(713), principle: A1, element: id(25), result: 'follows', note: null, made_at: '2026-12-26T10:00:00Z', made_by: 'agent' },
    { kind: 'principle_exception', id: id(720), principle: A1, element: id(13), reason: 'Moves in spring', ends_on: '2027-03-31', initiative: null }];
  t.on('register.list_planning', (input) => page([...records, ...parts, targetRecord()].filter((x) => x.kind === (input as { kind: string }).kind).map((x) => planned(x))));
  t.on('register.get_planning', (input) => {
    const got = [...records, ...parts].find((x) => x.id === (input as { id: string }).id);
    return got === undefined ? err('RGS_NOT_FOUND', 'Gone.') : ok({
      record: planned(got), children: got.kind === 'principle' ? [planned(parts[2] ?? {})] : [], conflict: null,
      names: [{ id: id(11), name: 'Spend less', core_type: 'objective', gone: false }, { id: A2, name: 'Keep data safe', core_type: null, gone: false }],
      clashed_by: got.id === A1 ? [{ id: A2, name: 'Keep data safe', note: 'Their side.' }] : [],
    });
  });
  t.on('register.report', (input) => {
    const { key, params } = input as { key: string; params: { results?: string[]; element?: string } };
    const rows = STANDS.filter((r) => params.element === undefined || r.element.id === params.element);
    return key === 'principle_check' ? standing(more.state === undefined || more.state === 'agreed' ? rows : [], params.results) : report([]);
  });
  t.on('register.upsert_planning', (input) => ok(planned({ id: id(730), ...(input as { record: Record<string, unknown> }).record })));
  t.on('register.delete', ok({}));
  extra(t);
});
const refusal = (code: string, message: string) => err(code, message);
const openPrinciple = async (tr: FakeTransport, name = 'Buy before build') => {
  const drawn = await onScreen('principles', tr);
  await click(name, drawn.target);
  await flush();
  return drawn;
};
const rowOf = (target: HTMLElement, n: number): Element | null => target.querySelector(`tr[data-id="${id(n)}"]`);
const showAll = async (target: HTMLElement, which = 'all'): Promise<void> => {
  const box = target.querySelector<HTMLSelectElement>('select[name="show"]');
  if (box === null) throw new Error('no Show');
  box.value = which;
  box.dispatchEvent(new Event('change', { bubbles: true }));
  await flush();
  await flush();
};

const iconNamed = (name: string, root: ParentNode): HTMLButtonElement | null => root.querySelector(`form button[aria-label="${name}"]`);
describe('architecture principles', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-38
  // spec: ordin-desktop/components/ScreensModule#SM-RG-60
  it('lists the principles under their states with their strength, area and how the register stands', async () => {
    const { target } = await onScreen('principles', principled());
    expect(Array.from(target.querySelectorAll('.principles h4')).map((h) => words(h.textContent))).toEqual(['Agreed (1)', 'Drafts (1)']);
    expect(words(target.querySelector(`li[data-id="${A1}"]`)?.textContent)).toBe('APP-1 Buy before build Must Application We buy what the market offers. 1 departs · 1 accepted · 1 not assessed Same code as Keep data safe Review was due on 1 March 2020');
    expect(target.querySelector(`li[data-id="${A2}"] [data-testid="stands"]`)).toBeNull();
    expect(words(target.querySelector(`.draft li[data-id="${A2}"] .labels`)?.textContent)).toMatch(/^Draft (Must|Should) Security$/);
    expect(target.querySelector('input[name="retired"]')).toBeNull();
    expect(words(target.textContent)).toContain('What Ordin decides for you in this workspace is set in Principles…, in the workspace\'s menu.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-38
  it('keeps retired principles behind a tick, and says when there are many', async () => {
    const gone = await onScreen('principles', principled({ state: 'retired' }));
    expect(gone.target.querySelector(`li[data-id="${A1}"]`)).toBeNull();
    gone.target.querySelector<HTMLInputElement>('input[name="retired"]')?.click();
    await flush();
    expect(Array.from(gone.target.querySelectorAll('.principles h4')).map((h) => words(h.textContent))).toContain('Retired (1)');
    expect(gone.target.querySelector(`.retired li[data-id="${A1}"]`)).not.toBeNull();
    const many = await onScreen('principles', principled({}, (t) => t.on('register.list_planning', page(Array.from({ length: 24 }, (_, n) => planned(principleRecord({ id: id(800 + n), name: `P${n}`, code: null, applies_to: { types: [], tags: [] } })))))));
    expect(words(many.target.querySelector('.principles [role="status"]')?.textContent)).toBe('You have 24 agreed principles. A set of 10 to 20 is easier to apply.');
    expect(words(many.target.querySelector('li[data-id] [data-testid="stands"]')?.textContent)).toBe('Guidance only');
  });

  // Scenario: Edge case — the order
  // spec: ordin-desktop/components/ScreensModule#SM-RG-60
  it('puts Must or Should first, then the areas in their order, then the names', async () => {
    const rule = (n: number, name: string, strength: string, area: string, state = 'agreed') => planned(principleRecord({ id: id(820 + n), name, code: null, strength, area, state }));
    const all = [rule(1, 'Zeta', 'must', 'data'), rule(2, 'Alpha', 'should', 'data'), rule(3, 'Beta', 'must', 'data'), rule(4, 'Last', 'must', 'application'), rule(5, 'Idea', 'should', 'general', 'draft')];
    const { target } = await onScreen('principles', principled({}, (t) => t.on('register.list_planning', page(all))));
    const names = (state: string): string[] => Array.from(target.querySelectorAll(`.cards.${state} .name`)).map((x) => words(x.textContent));
    expect([names('agreed'), names('draft')]).toEqual([['Last', 'Beta', 'Zeta', 'Alpha'], ['Idea']]);
    const order = target.querySelector('select[name="order"]') as HTMLSelectElement;
    expect(Array.from(order.options).map((o) => words(o.textContent))).toEqual(['Must first', 'Should first']);
    await pick(order, 'should');
    expect([names('agreed'), names('draft')]).toEqual([['Alpha', 'Last', 'Beta', 'Zeta'], ['Idea']]);
  });

  // Scenario: Edge case — no objective
  // spec: ordin-desktop/components/ScreensModule#SM-RG-61
  it('says in the form where objectives come from, offers those there are, and keeps them when they cannot be read', async () => {
    const add = async (tr: FakeTransport): Promise<HTMLElement> => {
      const { target } = await onScreen('principles', tr);
      target.querySelector<HTMLButtonElement>('.screen-header button[aria-label="Add a principle…"]')?.click();
      await flush();
      return target;
    };
    const field = (target: HTMLElement): Element | null => target.querySelector('[data-field="objectives"]');
    const how = 'Objectives are elements of your architecture. To make a new one, choose Add an element… in the ⋯ menu of Architecture, with the type Objective.';
    const objectives = (answer: () => unknown) => (t: FakeTransport): void => void t.on('register.search', (input) => ((input as { types?: string[] }).types?.includes('objective') ? answer() : page([])) as ReturnType<typeof ok>);
    const none = await add(principled({}, objectives(() => page([]))));
    expect(words(field(none)?.textContent)).toBe(`Objectives it serves There are no objectives here yet. ${how}`);
    expect(field(none)?.closest('details')).toBeNull();
    const some = await add(principled({}, objectives(() => page([{ ...FIXTURE[0], element: { ...FIXTURE[0]?.element, id: id(840), name: 'Spend less', core_type: 'objective' } }]))));
    expect(words(field(some)?.textContent)).toBe(`Objectives it serves Spend less ${how}`);
    let readable = false;
    const failed = await add(principled({}, objectives(() => (readable ? page([]) : err('RGS_STORE', 'No room')))));
    expect(field(failed)?.querySelector('.error-line')).not.toBeNull();
    readable = true;
    await click('Try again', field(failed) as HTMLElement);
    expect(words(field(failed)?.textContent)).toContain('There are no objectives here yet.');
  });

  // Scenario: the area ticks its usual types until the person changes one
  // spec: ordin-desktop/components/ScreensModule#SM-RG-39
  it('a new principle takes the types of its area until a tick is changed, and is saved with all its fields', async () => {
    const { target, tr } = await onScreen('principles', principled());
    target.querySelector<HTMLButtonElement>('.screen-header button[aria-label="Add a principle…"]')?.click();
    await flush();
    const ticked = (): string[] => Array.from(target.querySelectorAll<HTMLInputElement>('[data-field="types"] input:checked')).map((b) => b.value);
    await set(target, 'area', 'data');
    const data = ticked();
    expect(data).toContain('data_object');
    await set(target, 'area', 'technology');
    expect(ticked()).not.toEqual(data);
    const before = ticked();
    target.querySelector<HTMLInputElement>('[data-field="types"] input[value="provider"]')?.click();
    await flush();
    const changed = ticked();
    expect(changed).not.toEqual(before);
    await set(target, 'area', 'data');
    expect(ticked()).toEqual(changed);
    for (const box of target.querySelectorAll<HTMLInputElement>('[data-field="types"] input:checked')) box.click();
    await flush();
    expect(words(target.querySelector('[data-testid="guidance"]')?.textContent)).toBe('Guidance only. It will not be checked against your systems.');
    target.querySelector<HTMLInputElement>('[data-field="types"] input[value="application"]')?.click();
    await flush();
    await set(target, 'name', 'One source');
    await set(target, 'statement', 'Each fact has one source.');
    await set(target, 'strength', 'should');
    await set(target, 'implications', 'Name the source.\n\n Copy, never retype. ');
    await set(target, 'tags', 'core, core, shared');
    await click('Add a clash', target);
    expect(iconNamed('Save', target)?.disabled).toBe(true);
    await set(target, 'clash.0', A1);
    await set(target, 'clash-note.0', 'Buy, then copy.');
    await submit(target);
    expect(recordsSent(tr)).toEqual([{
      kind: 'principle', name: 'One source', area: 'data', code: null, rationale: null, implications: ['Name the source.', 'Copy, never retype.'], sources: [], owner_note: null, review_on: null, objectives: [], patterns: [], initiatives: [],
      clashes: [{ principle: A1, note: 'Buy, then copy.' }], statement: 'Each fact has one source.', strength: 'should', test: null, applies_to: { types: ['application'], tags: ['core', 'shared'] },
    }]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-39
  it('shows the wording of an agreed principle as text and sends it back unchanged', async () => {
    const { target, tr } = await openPrinciple(principled());
    await fromMenu(target.querySelector('.widget-header'), 'Edit…');
    expect(words(target.querySelector('[data-testid="fixed-wording"]')?.textContent)).toContain('This principle is agreed. Change it back to draft to edit its wording.');
    for (const field of ['statement', 'test', 'strength', 'types', 'tags']) expect(target.querySelector(`[data-field="${field}"]`), field).toBeNull();
    await set(target, 'rationale', 'It costs far less.');
    await submit(target);
    expect(recordsSent(tr)[0]).toMatchObject({ id: A1, state: 'agreed', statement: 'We buy what the market offers.', strength: 'must', test: 'Is there a product for it?', applies_to: { types: ['application'], tags: [] }, rationale: 'It costs far less.' });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-40
  it('opens a principle with its text, both sides of a clash and the table, departures first', async () => {
    const { target } = await openPrinciple(principled());
    expect(words(target.querySelector('[data-testid="principle-facts"]')?.textContent)).toBe('APP-1 · Application · Must · Agreed on 27 December 2026 · Review was due on 1 March 2020');
    expect(words(target.querySelector('[data-testid="clashes"]')?.textContent)).toBe('Keep data safe: Safety first. Keep data safe: Their side.');
    expect(words(target.querySelector('dl')?.textContent)).toContain('Spend less');
    expect(words(target.querySelector('[data-testid="counts"]')?.textContent)).toBe('1 departs · 1 accepted · 1 not assessed · 1 follows1 of these was assessed by an agent');
    expect(target.querySelector<HTMLSelectElement>('select[name="show"]')?.value).toBe('departures');
    expect(Array.from(target.querySelectorAll('tr[data-id] th')).map((x) => words(x.textContent))).toEqual(['Billing']);
    await showAll(target);
    const said = Array.from(target.querySelectorAll('tr[data-id]')).map((r) => Array.from(r.querySelectorAll('td')).slice(0, 3).map((c) => words(c.textContent)));
    expect(said).toEqual([
      ['Departs', 'Built here.', '26 December 2026'],
      ['Accepted until 31 March 2027', 'Moves in spring', '26 December 2026'],
      ['FollowsBy an agentMade for an earlier wording', '', '26 December 2026'],
      ['Not assessedSuggested: follows, because it meets Web app', '', '–'],
    ]);
    await click('Billing', target);
    expect(words(target.querySelector('[data-testid="dates"]')?.textContent)).toBe('Assessed on 26 December 2026 · Item last changed on 20 December 2026');
    expect(target.querySelector('aside.pane')).not.toBeNull();
    await click('All principles', target);
    await flush();
    expect(target.querySelector('[data-widget="architecture-principles"]')).not.toBeNull();
    expect(document.activeElement).toBe(target.querySelector('.principles'));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-40
  it('starts with what is not assessed when nothing departs, and says when nothing is checked', async () => {
    const calm = await openPrinciple(principled({}, (t) => t.on('register.report', (input) => standing(STANDS.slice(2), (input as { params: { results?: string[] } }).params.results, { departs: 0, accepted: 0, total: 2 }))));
    expect(calm.target.querySelector<HTMLSelectElement>('select[name="show"]')?.value).toBe('not_assessed');
    expect(Array.from(calm.target.querySelectorAll('tr[data-id] th')).map((x) => words(x.textContent))).toEqual(['Portal']);
    const draft = await openPrinciple(principled({ state: 'draft', agreed_at: null }));
    expect(words(draft.target.textContent)).toContain('The check starts when the principle is agreed.');
    expect(draft.target.querySelector('table')).toBeNull();
    const guidance = await openPrinciple(principled({ applies_to: { types: [], tags: [] } }));
    expect(words(guidance.target.querySelector('#register-principle-stand + p')?.textContent)).toBe('Guidance only');
  });

  // Scenario: agreeing without a test
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  it('offers only what the state allows, and an agreement that is refused leaves the draft', async () => {
    const { target, tr } = await openPrinciple(principled({ state: 'draft', agreed_at: null, test: null }, (t) => t.on('register.upsert_planning', refusal('RGS_PRINCIPLE_INCOMPLETE', 'Say how to test it first.'))));
    expect(await entries(target.querySelector('.widget-header'))).toEqual(['Edit…', 'Mark as agreed', 'Mark as retired', 'Delete…']);
    await fromMenu(target.querySelector('.widget-header'), 'Mark as agreed');
    expect(recordsSent(tr)[0]).toMatchObject({ id: A1, state: 'agreed', test: null });
    expect(words(target.querySelector('[role="alert"]')?.textContent)).toBe('Say how to test it first.');
    expect(words(target.querySelector('[data-testid="principle-facts"]')?.textContent)).toContain('Draft');
    const agreed = await openPrinciple(principled());
    expect(await entries(agreed.target.querySelector('.widget-header'))).toEqual(['Edit…', 'Change back to draft', 'Mark as retired', 'Delete…']);
    const retired = await onScreen('principles', principled({ state: 'retired' }));
    retired.target.querySelector<HTMLInputElement>('input[name="retired"]')?.click();
    await flush();
    await click('Buy before build', retired.target);
    await flush();
    expect(await entries(retired.target.querySelector('.widget-header'))).toEqual(['Edit…', 'Change back to draft', 'Delete…']);
  });

  // Scenario: a departure without a note
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  it('shows a missing note at the note and keeps what was chosen', async () => {
    const { target, tr } = await openPrinciple(principled({}, (t) => t.on('register.upsert_planning', refusal('RGS_ASSESSMENT_NOTE', 'Say why in the note.'))));
    await showAll(target);
    await fromMenu(rowOf(target, 37), 'Assess…');
    await set(target, 'result', 'departs');
    await submit(target);
    expect(recordsSent(tr)).toEqual([{ kind: 'principle_assessment', principle: A1, element: id(37), result: 'departs', note: null }]);
    const note = target.querySelector('[data-field="note"]');
    expect(note?.getAttribute('aria-invalid')).toBe('true');
    expect(document.activeElement).toBe(note);
    expect(target.querySelector<HTMLSelectElement>('[data-field="result"]')?.value).toBe('departs');
    expect(target.querySelectorAll('[role="alert"]')).toHaveLength(1);
    expect(words(target.querySelector('[role="alert"]')?.textContent)).toBe('Say why in the note.');
  });

  // Scenario: a suggestion is not a result
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  it('writes a suggestion only when it is confirmed, and confirms an agent\'s assessment as it stands', async () => {
    const { target, tr } = await openPrinciple(principled());
    await showAll(target);
    expect(rowOf(target, 37)?.getAttribute('data-result')).toBe('not_assessed');
    expect(recordsSent(tr)).toEqual([]);
    expect(await entries(rowOf(target, 37))).toEqual(['Confirm as follows', 'Assess…', 'Record an exception…']);
    await fromMenu(rowOf(target, 37), 'Confirm as follows');
    await flush();
    expect(await entries(rowOf(target, 25))).toEqual(['Confirm', 'Assess…', 'Record an exception…', 'Remove the assessment']);
    await fromMenu(rowOf(target, 25), 'Confirm');
    expect(recordsSent(tr)).toMatchObject([{ element: id(37), result: 'follows', note: null }, { id: id(713), element: id(25), result: 'follows' }]);
    expect((tr.sentOf('register.upsert_planning').at(-1)?.input as { base?: number }).base).toBe(3);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  it('records, edits and removes an exception, and removes an assessment', async () => {
    const { target, tr } = await openPrinciple(principled());
    await showAll(target);
    await fromMenu(rowOf(target, 1), 'Record an exception…');
    await set(target, 'reason', 'Moves next year');
    expect(iconNamed('Save', target)?.disabled).toBe(true);
    await set(target, 'ends_on', '2027-06-30');
    await submit(target);
    await flush();
    expect(recordsSent(tr)).toEqual([{ kind: 'principle_exception', principle: A1, element: id(1), reason: 'Moves next year', ends_on: '2027-06-30', initiative: null }]);
    expect(await entries(rowOf(target, 13))).toEqual(['Assess…', 'Edit the exception…', 'Remove the exception', 'Remove the assessment']);
    await fromMenu(rowOf(target, 13), 'Edit the exception…');
    expect(target.querySelector<HTMLTextAreaElement>('[data-field="reason"]')?.value).toBe('Moves in spring');
    iconNamed('Cancel', target)?.click();
    await flush();
    await fromMenu(rowOf(target, 13), 'Remove the exception');
    await fromMenu(rowOf(target, 1), 'Remove the assessment');
    expect(tr.sentOf('register.delete').map((c) => (c.input as { id: string }).id)).toEqual([id(720), id(711)]);
    const should = await openPrinciple(principled({ strength: 'should' }));
    expect(await entries(rowOf(should.target, 1))).toEqual(['Assess…', 'Add to a target…', 'Remove the assessment']);
  });

  // Scenario: a departure becomes a line of a target
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  it('starts a target line from a departure, with a note that names the principle', async () => {
    const { target } = await openPrinciple(principled());
    await fromMenu(rowOf(target, 1), 'Add to a target…');
    expect(target.querySelector<HTMLTextAreaElement>('[data-field="note"]')?.value).toBe('Departs from Buy before build');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  it('names what goes with a principle before it is deleted, and goes back to the list', async () => {
    const { target, tr } = await openPrinciple(principled({}, (t) => t.on('register.count_deletion', ok({ elements: 0, relations: 0, planning: 4, declarations: 0 }))));
    await fromMenu(target.querySelector('.widget-header'), 'Delete…');
    const ask = target.querySelector('[role="alertdialog"]');
    expect(words(ask?.textContent)).toContain('2 assessments and 1 exception');
    expect(ask?.contains(document.activeElement)).toBe(true);
    expect(tr.sentOf('register.delete')).toHaveLength(0);
    ask?.querySelector<HTMLButtonElement>('.danger')?.click();
    await flush();
    await flush();
    expect(tr.sentOf('register.delete').map((c) => (c.input as { id: string }).id)).toEqual([A1]);
    expect(target.querySelector('[data-widget="architecture-principles"]')).not.toBeNull();
  });

  // Scenario: keyboard only
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  it('opens a row\'s menu and its form from the keyboard, and gives the focus back', async () => {
    const { target } = await openPrinciple(principled());
    rowOf(target, 1)?.querySelector('th button')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'F10', shiftKey: true, bubbles: true, cancelable: true }));
    await flush();
    const items = Array.from(rowOf(target, 1)?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? []);
    expect(document.activeElement).toBe(items[0]);
    items.find((b) => words(b.textContent) === 'Assess…')?.click();
    await flush();
    iconNamed('Cancel', target)?.click();
    await flush();
    expect(document.activeElement).toBe(rowOf(target, 1)?.querySelector('[aria-haspopup="menu"]'));
  });

  // Scenario: the shared tier is read only
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  it('has no menus on the shared tier', async () => {
    const { target } = await draw(ArchitecturePrinciples as Component<never>, { tier: 'shared', register: 'Mine', chosen: A1 }, principled());
    await flush();
    expect(rowOf(target, 1)).not.toBeNull();
    expect(target.querySelector('[aria-haspopup="menu"]')).toBeNull();
    expect(target.querySelectorAll('thead td')).toHaveLength(0);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-43
  it('saves an open principle with its fields and its table', async () => {
    const tr = principled({}, (t) => t.on('register.save_pdf', ok({ saved_path: 'P.pdf' })));
    const { target } = await openPrinciple(tr);
    await fromMenu(target.querySelector('.screen-header'), 'Save as PDF…');
    await flush();
    const { document: doc } = tr.sentOf('register.save_pdf').at(-1)?.input as { document: { sections: { heading: string; parts: { part: string; rows?: string[][] }[] }[] } };
    expect(doc.sections.map((s) => s.heading)).toEqual(['Buy before build', 'How your systems stand']);
    expect(doc.sections[1]?.parts.find((p) => p.part === 'table')?.rows).toEqual([['Billing', 'Departs', 'Built here.', '26 December 2026']]);
  });
});

describe('departures from principles elsewhere', () => {
  const other = (n: number, name: string, result: string, more: Record<string, unknown> = {}) => ({ ...standRow(1, 'Billing', result, more), principle: { id: id(n), name } });
  const OWN = [other(701, 'Buy before build', 'not_assessed', { suggestion: { pattern: { id: P1, name: 'Web app' } } }), other(703, 'One source', 'departs_explained', assessed(714, 'departs', 'Two feeds.', { made_by: 'agent' }))];
  const count = (n: number, name: string, strength: string) => ({ ...COUNTS, principle: { ...COUNTS.principle, id: id(n), name, strength } });
  const own = report([figureFor('summary', [count(701, 'Buy before build', 'must'), count(703, 'One source', 'should')]), figureFor('rows', OWN)]);
  const checks = (tr: FakeTransport): Record<string, unknown>[] => tr.sentOf('register.report').map((e) => e.input as { key: string; params: Record<string, unknown> }).filter((i) => i.key === 'principle_check').map((i) => i.params);
  const withCard = (extra: (t: FakeTransport) => void = () => undefined) => principled({}, (t) => {
    t.on('register.report', (input) => ((input as { key: string }).key === 'principle_check' ? own : report([])));
    extra(t);
  });
  const card = (tr: FakeTransport, props: Record<string, unknown> = {}) => draw(ElementCard as Component<never>, { id: id(1), onedit: () => undefined, ...props }, tr);
  const row = (target: HTMLElement, n: number): Element | null => target.querySelector(`[data-principle="${id(n)}"]`);

  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  it('a card lists each principle with its result, departures first, and writes nothing by it', async () => {
    const { target, tr } = await card(withCard());
    expect(checks(tr)).toEqual([{ element: id(1) }]);
    expect(Array.from(target.querySelectorAll('[data-testid="card-principles"] li > span:first-child')).map((l) => words(l.textContent))).toEqual(['One source · Departs, explainedBy an agentTwo feeds.', 'Buy before build · Not assessedSuggested: follows, because it meets Web app']);
    expect(tr.sentOf('register.upsert_planning')).toHaveLength(0);
    expect(tr.sentOf('register.delete')).toHaveLength(0);
  });

  // Scenario: Happy path — an objective's card
  // spec: ordin-desktop/components/ScreensModule#SM-RG-70
  it('the card of an objective lists the principles that serve it, agreed ones first, and no retired one', async () => {
    const rule = (n: number, name: string, state: string, objectives: string[]) => planned(principleRecord({ id: id(n), name, state, objectives }));
    const all = [rule(841, 'An idea', 'draft', [id(1)]), rule(842, 'Not this one', 'agreed', [id(2)]), rule(843, 'Reuse first', 'agreed', [id(1)]), rule(844, 'Old rule', 'retired', [id(1)])];
    const typed = (core_type: string, extra: (t: FakeTransport) => void = () => undefined) => withCard((t) => {
      const was = FIXTURE[0];
      t.on('register.get', ok({ element: { ...was, element: { ...was?.element, id: id(1), core_type } }, relations: [], conflict: null }));
      t.on('register.list_planning', page(all));
      extra(t);
    });
    const said = (target: HTMLElement): string[] => Array.from(target.querySelectorAll('[data-testid="card-serving"] li')).map((l) => words(l.textContent));
    const { target, tr } = await card(typed('objective'));
    expect(said(target)).toEqual(['Reuse first · Must · Agreed', 'An idea · Must · Draft']);
    expect(words(target.textContent)).toContain('Principles that serve it');
    expect(tr.sentOf('register.upsert_planning')).toHaveLength(0);
    const other = await card(typed('application'));
    expect(other.target.querySelector('[data-testid="card-serving"]')).toBeNull();
    expect(other.tr.sentOf('register.list_planning')).toHaveLength(0);
    // Scenario: Error path — principles cannot be read
    const refused = (t: FakeTransport): void => void t.on('register.list_planning', err('RGS_STORE', 'No room'));
    const failed = await card(typed('objective', refused));
    expect(failed.target.querySelector('[data-testid="card-serving"]')).toBeNull();
    expect(failed.target.querySelector('.error-line')).not.toBeNull();
    const older = await card(typed('objective', refused), { tier: 'shared' });
    expect(older.target.querySelector('.error-line')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  it('a row of the card has the menu of the row, and its form gives the focus back', async () => {
    const onchanged = vi.fn();
    const { target, tr } = await card(withCard(), { onchanged });
    expect(await entries(row(target, 703))).toEqual(['Confirm', 'Assess…', 'Add to a target…', 'Remove the assessment']);
    await fromMenu(row(target, 703), 'Add to a target…');
    expect(target.querySelector<HTMLTextAreaElement>('[data-field="note"]')?.value).toBe('Departs from One source');
    iconNamed('Cancel', target)?.click();
    await flush();
    expect(document.activeElement).toBe(row(target, 703)?.querySelector('[aria-haspopup="menu"]'));
    expect(await entries(row(target, 701))).toEqual(['Confirm as follows', 'Assess…', 'Record an exception…']);
    await fromMenu(row(target, 701), 'Assess…');
    await set(target, 'result', 'departs');
    await set(target, 'note', 'Built here.');
    await submit(target);
    expect(recordsSent(tr)).toEqual([{ kind: 'principle_assessment', principle: A1, element: id(1), result: 'departs', note: 'Built here.' }]);
    expect(onchanged.mock.calls).toEqual([['principles']]);
    await fromMenu(row(target, 703), 'Remove the assessment');
    expect(tr.sentOf('register.delete').map((c) => (c.input as { id: string }).id)).toEqual([id(714)]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  it('draws no part without a principle, no menu on the shared tier, and nothing of an older team server', async () => {
    const none = await card(withCard((t) => t.on('register.report', report([]))));
    expect(none.target.querySelector('[data-testid="card-principles"]')).toBeNull();
    expect(none.target.querySelector('[data-testid="departures"]')).toBeNull();
    const shared = await card(withCard(), { tier: 'shared' });
    expect(shared.target.querySelectorAll('[data-testid="card-principles"] li')).toHaveLength(2);
    expect(shared.target.querySelector('[data-testid="card-principles"] [aria-haspopup]')).toBeNull();
    const refused = (t: FakeTransport): void => void t.on('register.report', err('RGS_REPORT_PARAM', 'Not known.'));
    expect((await card(withCard(refused), { tier: 'shared' })).target.querySelector('.error-line')).toBeNull();
    expect((await card(withCard(refused))).target.querySelector('.error-line')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  it('the card of an initiative names what departs among the items it changes', async () => {
    const initiative = { ...FIXTURE[9], element: { ...FIXTURE[9]?.element, name: 'Move to cloud' } };
    const { target, tr } = await card(withCard((t) => {
      t.on('register.get', ok({ element: initiative, relations: [] }));
      t.on('register.report', (input) => ((input as { params: { initiative?: string } }).params.initiative === undefined ? report([]) : standing(STANDS, ['departs'])));
    }), { id: id(10) });
    expect(checks(tr)).toEqual([{ element: id(10) }, { initiative: id(10), results: ['departs', 'departs_explained'] }]);
    expect(words(target.querySelector('[data-testid="departures"]')?.textContent)).toBe('Billing departs from Buy before build.');
    expect(target.querySelector('[data-testid="card-principles"]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  it('a target names what departs among its items after the timing problems, and saves it in its PDF', async () => {
    const answers = (input: unknown) => ({ target_gap: GAP, target_view: VIEW, principle_check: standing(STANDS, ['departs']) } as Record<string, unknown>)[(input as { key: string }).key] ?? report([]);
    const tr = planning({}, (t) => {
      t.on('register.report', (input) => answers(input) as ReturnType<typeof ok>);
      t.on('register.save_pdf', ok({ saved_path: 'T.pdf' }));
    });
    const { target } = await onScreen('targets', tr);
    await click('One platform', target);
    expect(checks(tr)).toEqual([{ target: T1, results: ['departs', 'departs_explained'] }]);
    expect(Array.from(target.querySelectorAll('.targets h4')).map((h) => words(h.textContent)).join('|')).toContain('Timing problems|Departures from principles');
    expect(words(target.querySelector('[data-testid="departures"]')?.textContent)).toBe('Billing departs from Buy before build.');
    expect(recordsSent(tr)).toEqual([]);
    await fromMenu(target.querySelector('.screen-header'), 'Save as PDF…');
    await flush();
    expect(words(JSON.stringify(tr.sentOf('register.save_pdf').at(-1)?.input))).toContain('Departures from principles\\n- Billing departs from Buy before build.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  it('an open card follows what is said on the principle\'s page beside it', async () => {
    const { target, tr } = await openPrinciple(principled());
    await click('Billing', target.querySelector('table') as HTMLElement);
    await flush();
    expect(target.querySelector('.element-card')).not.toBeNull();
    const before = checks(tr).filter((c) => c.element !== undefined).length;
    expect(before).toBeGreaterThan(0);
    await fromMenu(rowOf(target, 1), 'Remove the assessment');
    await flush();
    expect(checks(tr).filter((c) => c.element !== undefined).length).toBe(before + 1);
    expect(target.querySelector('select[name="show"]')).not.toBeNull();
  });
});

describe('target architectures', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  it('lists the targets with their date, state and how much is done', async () => {
    const { target } = await onScreen('targets', planning({ review_on: '2020-03-01' }));
    const row = target.querySelector(`li[data-id="${T1}"]`);
    expect(words(row?.textContent)).toBe('One platform 31 December 2027 Draft 14 of 22 done Review was due on 1 March 2020');
    expect(words(target.textContent)).toContain('Mine');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  it('with no target says what would appear and how to add it', async () => {
    const { target } = await onScreen('targets', transport());
    const empty = words(target.querySelector('[data-testid="empty-view"]')?.textContent);
    expect(empty).toContain('A target architecture says what a part of your landscape should look like by a date. Add one to see what is still to do.');
    expect(empty).toContain('choose the plus at the top of this screen');
    expect(target.querySelector('button[aria-label="Add a target…"]')).not.toBeNull();
  });

  // Scenario: Happy path — progress of a target
  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  it('opens one with its counts, stages, timing problems, lines and the initiatives of no target', async () => {
    const { target } = await onScreen('targets', planning());
    await click('One platform', target);
    expect(words(target.querySelector('[data-testid="target-counts"]')?.textContent)).toBe('14 done · 5 planned · 3 not planned');
    expect(Array.from(target.querySelectorAll('.stages li')).map((s) => words(s.textContent))).toEqual(['First 31 March 2027 1 of 2 done', 'One platform 31 December 2027 14 of 22 done']);
    expect(words(target.querySelector('.timing')?.textContent)).toBe('CRM Classic is to be retired, but Billing still depends on it.');
    const rows = Array.from(target.querySelectorAll<HTMLTableRowElement>('tbody tr')).map((r) => words(Array.from(r.cells).map((c) => c.textContent).join(' ')));
    expect(rows).toEqual(['Retire CRM Classic Not planned No dates recorded 1 suggestion', 'Change Billing Planned Item 10', 'Introduce New CRM Not in your architecture yet Not planned']);
    expect(words(target.querySelector('[data-testid="unassigned"]')?.textContent)).toBe('Someday');
    await click('All targets', target);
    expect(target.querySelector('[data-widget="target-architectures"]')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  it('offers only what the state of a target allows', async () => {
    const offered = async (state: string, tier = 'local') => {
      const { target } = await draw(TargetArchitectures as Component<never>, { chosen: T1, tier }, planning({ state }));
      return { of: await entries(target.querySelector('.widget-header')), line: await entries(target.querySelector(`tr[data-id="${id(311)}"]`)), menus: target.querySelectorAll('[aria-haspopup="menu"]').length };
    };
    expect(await offered('draft')).toMatchObject({ of: ['Edit…', 'Add a line…', 'Mark as agreed', 'Archive', 'Delete…'], line: ['Edit…', 'Choose initiatives…', 'Mark as done…', 'Remove the line'] });
    expect(await offered('agreed')).toMatchObject({ of: ['Edit…', 'Change back to draft', 'Mark as superseded', 'Archive', 'Delete…'], line: ['Edit…', 'Choose initiatives…', 'Mark as done…'] });
    expect((await offered('superseded')).of).toContain('Change back to draft');
    // spec: ordin-desktop/components/ScreensModule#SM-RG-20
    expect((await offered('draft', 'shared')).menus).toBe(0);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  it('sends a new state with the version it read, and keeps what the register refuses', async () => {
    const tr = planning();
    const { target } = await onScreen('targets', tr);
    await click('One platform', target);
    await fromMenu(target.querySelector('.widget-header'), 'Mark as agreed');
    const sent = tr.sentOf('register.upsert_planning')[0]?.input as { base: number; record: Record<string, unknown> };
    expect([sent.base, sent.record.id, sent.record.state, 'provenance' in sent.record]).toEqual([3, T1, 'agreed', false]);
    // The target stays open after the change.
    expect(target.querySelector('[data-widget="target-architecture"]')).not.toBeNull();
    tr.on('register.upsert_planning', err('RGS_STAGE_DATE', 'A stage has to come before its target.'));
    await fromMenu(target.querySelector('.widget-header'), 'Edit…');
    await set(target, 'name', 'Typed');
    await submit(target);
    expect(words(target.textContent)).toContain('A stage has to come before its target.');
    expect(target.querySelector<HTMLInputElement>('[data-field="name"]')?.value).toBe('Typed');
  });

  // Scenario: Edge case — a suggestion is not a choice
  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  it('lists a suggested initiative first, not ticked', async () => {
    const tr = planning({}, (t) => t.on('register.search', page([FIXTURE[21], FIXTURE[9]])));
    const { target } = await onScreen('targets', tr);
    await click('One platform', target);
    await fromMenu(target.querySelector(`tr[data-id="${id(310)}"]`), 'Choose initiatives…');
    const boxes = Array.from(target.querySelectorAll<HTMLInputElement>('[data-field="initiatives"] input[type="checkbox"]'));
    expect(boxes.map((b) => [b.value, b.checked])).toEqual([[id(10), false], [id(22), false]]);
    boxes[0]?.click();
    await flush();
    await submit(target);
    expect(recordsSent(tr)[0]).toMatchObject({ id: id(310), initiatives: [id(10)] });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  it('puts a new element in place of the one a line proposed', async () => {
    const tr = planning({}, (t) => t.on('register.upsert_element', ok(FIXTURE[12])));
    const { target } = await onScreen('targets', tr);
    await click('One platform', target);
    await fromMenu(target.querySelector(`tr[data-id="${id(312)}"]`), 'Add to your architecture…');
    expect(target.querySelector<HTMLInputElement>('[data-field="name"]')?.value).toBe('New CRM');
    expect(target.querySelector<HTMLSelectElement>('[data-field="core_type"]')?.disabled).toBe(true);
    await submit(target);
    expect(recordsSent(tr)[0]).toMatchObject({ id: id(312), item: id(13), proposed: null });
  });

  // Scenario: Edge case — keyboard only
  // spec: ordin-desktop/components/ScreensModule#SM-RG-20
  it('adds a target and a line, and works each menu, from the keyboard', async () => {
    const tr = planning();
    const { target } = await onScreen('targets', tr);
    target.querySelector<HTMLButtonElement>('button[aria-label="Add a target…"]')?.click();
    await flush();
    expect((document.activeElement as HTMLElement).dataset.field).toBe('name');
    await set(target, 'name', 'Next');
    await set(target, 'date', '2028-01-31');
    await submit(target);
    expect(recordsSent(tr)[0]).toMatchObject({ kind: 'target', name: 'Next', date: '2028-01-31', state: 'draft', status: 'active' });
    // The new target opens. The arrow keys move in its menu; Escape closes it and gives the focus back.
    const head = target.querySelector('.widget-header') as HTMLElement;
    const items = await menuOf(head);
    expect(document.activeElement).toBe(items[0]);
    items[0]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true, cancelable: true }));
    expect(document.activeElement).toBe(items[1]);
    items[1]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    await flush();
    expect(document.activeElement).toBe(head.querySelector('[aria-haspopup="menu"]'));
    await fromMenu(head, 'Add a line…');
    await set(target, 'outcome', 'retire');
    await set(target, 'item', id(1));
    await submit(target);
    expect(recordsSent(tr)[1]).toMatchObject({ kind: 'target_line', target: T1, outcome: 'retire', item: id(1), proposed: null });
    // A line's menu opens by Shift+F10.
    const row = target.querySelector(`tr[data-id="${id(310)}"]`);
    row?.querySelector('button')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'F10', shiftKey: true, bubbles: true, cancelable: true }));
    await flush();
    expect(words(document.activeElement?.textContent)).toBe('Edit…');
    expect(Array.from(target.querySelectorAll('button, select, input, a')).filter((x) => x.getAttribute('tabindex') === '-1')).toHaveLength(0);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  it('has no main action until a form is open', async () => {
    const tr = planning({}, (t) => t.on('register.status', ok({ changes: 2, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null })));
    const { target } = await onScreen('targets', tr);
    const main = () => Array.from(target.querySelectorAll('[data-default="true"]')).map((b) => words(b.textContent) || b.getAttribute('aria-label'));
    expect(main()).toEqual([]);
    target.querySelector<HTMLButtonElement>('button[aria-label="Add a target…"]')?.click();
    await flush();
    expect(main()).toEqual(['Save']);
  });
});

describe('the roadmap of a target', () => {
  // Scenario: Happy path — markers on the roadmap
  // spec: ordin-desktop/components/ScreensModule#SM-RG-19
  it('draws a named marker for the target and each stage, and none without a target', async () => {
    const tr = planning();
    const { target } = await draw(RoadmapWidget as Component<never>, { today: new Date('2027-05-01T00:00:00Z') }, tr);
    const choice = target.querySelector<HTMLSelectElement>('select[name="target"]') as HTMLSelectElement;
    expect(Array.from(choice.options).map((o) => words(o.textContent))).toEqual(['None', 'One platform', 'Settled']);
    const before = words(target.querySelector('.chart')?.textContent);
    expect(target.querySelectorAll('[data-marker]')).toHaveLength(0);
    choice.value = T1;
    choice.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    expect(Array.from(target.querySelectorAll('[data-marker]')).map((m) => words(m.textContent))).toEqual(['First 31 March 2027', 'Second 31 August 2027', 'One platform 31 December 2027']);
    const to = target.querySelector<HTMLInputElement>('input[name="to"]') as HTMLInputElement;
    to.value = '2027-10-31';
    to.dispatchEvent(new Event('input'));
    await flush();
    expect(target.querySelectorAll('[data-marker]')).toHaveLength(2);
    expect(words(target.querySelector('[data-testid="outside"]')?.textContent)).toBe('Outside these dates: One platform (31 December 2027)');
    choice.value = '';
    choice.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    expect(target.querySelectorAll('[data-marker]')).toHaveLength(0);
    to.value = '2028-12-31';
    to.dispatchEvent(new Event('input'));
    await flush();
    expect(words(target.querySelector('.chart')?.textContent)).toBe(before);
  });
});

describe('reference patterns', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-18
  it('lists the patterns, and opens one with its roles and its table in words', async () => {
    const { target } = await onScreen('patterns', planning());
    expect(words(target.querySelector(`li[data-id="${P1}"]`)?.textContent)).toBe('Web app 3 roles 1 application follows it Review was due on 1 March 2020');
    await click('Web app', target);
    expect(Array.from(target.querySelectorAll('[data-testid="roles"] .name')).map((r) => words(r.textContent))).toEqual(['Cache', 'Database', 'Queue']);
    expect(Array.from(target.querySelectorAll('tbody td')).map((c) => words(c.textContent))).toEqual(['Met', 'Missing', 'Exception until 31 March 2027']);
    await click('Met', target);
    expect(words(target.querySelector('[data-testid="behind"]')?.textContent)).toBe('Shop, Cache: Met Redis');
    await click('Exception until 31 March 2027', target);
    expect(words(target.querySelector('[data-testid="behind"]')?.textContent)).toContain('Reason: Moving soon');
  });

  // Scenario: Happy path — a gap becomes a line. Scenario: Error path — an agreed target
  // spec: ordin-desktop/components/ScreensModule#SM-RG-18
  it('turns a missing role into a line of a draft target', async () => {
    const tr = planning();
    const { target } = await onScreen('patterns', tr);
    await click('Web app', target);
    const cell = target.querySelector(`td[data-role="${id(410)}"]`);
    cell?.querySelector('button')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'F10', shiftKey: true, bubbles: true, cancelable: true }));
    await flush();
    expect(await entries(cell)).toEqual(['Record an exception…', 'Add to a target…']);
    await fromMenu(cell, 'Add to a target…');
    const into = target.querySelector<HTMLSelectElement>('[data-field="target"]') as HTMLSelectElement;
    // The agreed target is not offered.
    expect(Array.from(into.options).map((o) => words(o.textContent))).toEqual(['Choose…', 'One platform']);
    await set(target, 'target', T1);
    await submit(target);
    expect(recordsSent(tr)).toHaveLength(1);
    expect(words(String(recordsSent(tr)[0]?.note))).toBe('Database of Web app');
    expect(recordsSent(tr)[0]).toMatchObject({ kind: 'target_line', target: T1, outcome: 'change', item: id(1) });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-18
  it('records an exception, changes the one there is, and offers none on a met role', async () => {
    const tr = planning();
    const { target } = await draw(ReferencePatterns as Component<never>, { chosen: P1 }, tr);
    expect(await entries(target.querySelector(`td[data-role="${id(412)}"]`))).toEqual([]);
    await fromMenu(target.querySelector(`td[data-role="${id(410)}"]`), 'Record an exception…');
    await set(target, 'reason', 'Later');
    await set(target, 'ends_on', '2027-06-30');
    await submit(target);
    expect(recordsSent(tr)[0]).toEqual({ kind: 'pattern_exception', following: id(420), role: id(410), reason: 'Later', ends_on: '2027-06-30' });
    const held = target.querySelector(`td[data-role="${id(411)}"]`);
    expect(await entries(held)).toEqual(['Record an exception…', 'Remove the exception']);
    await fromMenu(held, 'Record an exception…');
    expect(target.querySelector<HTMLTextAreaElement>('[data-field="reason"]')?.value).toBe('Moving soon');
    await submit(target);
    expect(recordsSent(tr)[1]).toMatchObject({ id: id(430), ends_on: '2027-03-31' });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-20
  it('adds a pattern and a role, and nothing on the shared tier', async () => {
    const tr = planning();
    const { target } = await onScreen('patterns', tr);
    target.querySelector<HTMLButtonElement>('button[aria-label="Add a pattern…"]')?.click();
    await flush();
    await set(target, 'name', 'Batch');
    await submit(target);
    expect(recordsSent(tr)[0]).toMatchObject({ kind: 'pattern', name: 'Batch', status: 'active' });
    const shared = await draw(ReferencePatterns as Component<never>, { chosen: P1, tier: 'shared' }, planning());
    expect(shared.target.querySelectorAll('[aria-haspopup="menu"]')).toHaveLength(0);
    await fromMenu((await draw(ReferencePatterns as Component<never>, { chosen: P1 }, tr)).target.querySelector('.widget-header'), 'Add a block…');
    const form = drawn.at(-1)?.target as HTMLElement;
    await set(form, 'name', 'Search');
    await submit(form);
    expect(recordsSent(tr)[1]).toMatchObject({ kind: 'pattern_role', pattern: P1, name: 'Search', required: true, expects: 'it_component', approved: [], family: null });
  });
});

describe('a pattern as a picture', () => {
  const block = (target: ParentNode, key: string): HTMLElement => target.querySelector(`.blocks li[data-key="${key}"]`) as HTMLElement;
  const at = (target: ParentNode, key: string): string => `${block(target, key).style.left} ${block(target, key).style.top}`;
  const press = async (key: string): Promise<void> => {
    document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }));
    await flush();
  };
  const opened = async (more: Record<string, unknown> = {}, tr = planning()) => draw(ReferencePatterns as Component<never>, { chosen: P1, ...more }, tr);

  // Scenario: Happy path — a pattern drawn from nothing
  // spec: ordin-desktop/components/ScreensModule#SM-RG-21
  it('draws a block for each role and the application, and says each connection', async () => {
    const { target } = await opened();
    expect(Array.from(target.querySelectorAll('.blocks li strong')).map((b) => words(b.textContent)).sort()).toEqual(['Cache', 'Database', 'Queue', 'The application']);
    expect(words(block(target, id(410)).textContent)).toBe('DatabaseService · Required');
    expect(Array.from(target.querySelectorAll('.lines .said')).map((l) => words(l.textContent))).toEqual(['stores data in', 'orders']);
    expect(Array.from(target.querySelectorAll('.in-words li')).map((l) => words(l.textContent))).toEqual(['The application stores data in Database', 'Queue sends events to Database (orders)']);
    expect(words(target.querySelector('.heading')?.textContent)).toBe('Not connected yet');
    expect(Array.from(target.querySelectorAll('.legend li')).map((l) => words(l.textContent))).toEqual(['The application', 'Service', 'sends events to', 'stores data in']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  it('a pattern with no role shows the application and what to add', async () => {
    const { target } = await opened({}, planning({}, (t) => t.on('register.get_planning', ok({ record: planned(PATTERN), children: [], names: [] }))));
    expect(target.querySelectorAll('.blocks li')).toHaveLength(1);
    expect(words(target.querySelector('[data-testid="picture-empty"]')?.textContent)).toBe('Add a block for each part an application of this kind needs, then connect them.');
  });

  // Scenario: Happy path — an application against the picture
  // spec: ordin-desktop/components/ScreensModule#SM-RG-21
  it('shows an application against it without moving a block, and what is behind a result', async () => {
    const { target } = await opened();
    const before = [id(410), id(411), id(412)].map((k) => at(target, k));
    const choice = target.querySelector<HTMLSelectElement>('select[name="shown-for"]') as HTMLSelectElement;
    expect(Array.from(choice.options).map((o) => words(o.textContent))).toEqual(['The pattern', 'Shop']);
    await pick(choice, id(1));
    expect(words(block(target, 'application').querySelector('strong')?.textContent)).toBe('Shop');
    expect(words(block(target, id(410)).textContent)).toContain('Missing');
    expect(words(block(target, id(411)).textContent)).toContain('Exception until 31 March 2027');
    expect([id(410), id(411), id(412)].map((k) => at(target, k))).toEqual(before);
    expect(target.querySelectorAll('.picture [aria-haspopup="menu"]')).toHaveLength(0);
    block(target, id(412)).querySelector('button')?.click();
    await flush();
    expect(words(target.querySelector('[data-testid="behind"]')?.textContent)).toBe('Shop, Cache: Met Redis');
  });

  // Scenario: Edge case — keyboard only
  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  it('connects and moves a block from the keyboard, and Escape puts it back', async () => {
    const { target, tr } = await opened();
    expect(await entries(block(target, id(412)))).toEqual(['Edit…', 'Connect to…', 'Move', 'Remove the block']);
    expect(await entries(block(target, 'application'))).toEqual(['Connect to…', 'Move']);
    const start = at(target, id(412));
    await fromMenu(block(target, id(412)), 'Move');
    expect((document.activeElement as HTMLElement).dataset.stop).toBe(id(412));
    await press('ArrowDown');
    await press('ArrowDown');
    expect(at(target, id(412))).not.toBe(start);
    expect(words(target.querySelector('[data-testid="moving"]')?.textContent)).toContain('Cache is in column');
    await press('Escape');
    expect(at(target, id(412))).toBe(start);
    expect(recordsSent(tr)).toHaveLength(0);
    await fromMenu(block(target, id(412)), 'Move');
    await press('ArrowRight');
    await press('Enter');
    expect(recordsSent(tr)[0]).toMatchObject({ kind: 'pattern_role', id: id(412), name: 'Cache', place: { column: 4, row: 0 } });
    await fromMenu(block(target, id(412)), 'Connect to…');
    expect(target.querySelector<HTMLSelectElement>('[data-field="from"]')?.value).toBe(id(412));
    await set(target, 'to', 'application');
    await set(target, 'link', 'runs_on');
    await submit(target);
    expect(recordsSent(tr)[1]).toEqual({ kind: 'pattern_link', pattern: P1, from: id(412), to: null, link: 'runs_on', label: null });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  it('dragging a block saves its cell, and dragging from its edge opens the connection form', async () => {
    const { target, tr } = await opened();
    const pointer = (type: string, x: number, y: number): MouseEvent => new MouseEvent(type, { clientX: x, clientY: y, button: 0, bubbles: true });
    const node = block(target, id(410)).querySelector('.node') as HTMLElement;
    const [x, y] = [parseFloat(block(target, id(410)).style.left), parseFloat(block(target, id(410)).style.top)];
    node.dispatchEvent(pointer('pointerdown', x + 90, y + 42));
    node.dispatchEvent(pointer('pointermove', x + 90, y + 42 + 450));
    node.dispatchEvent(pointer('pointerup', x + 90, y + 42 + 450));
    await flush();
    expect(recordsSent(tr)[0]).toMatchObject({ kind: 'pattern_role', id: id(410), place: { column: 1, row: 3 } });
    const app = block(target, 'application');
    const from = app.querySelector('.node') as HTMLElement;
    const [ax, ay] = [parseFloat(app.style.left), parseFloat(app.style.top)];
    from.dispatchEvent(pointer('pointerdown', ax + 178, ay + 42));
    from.dispatchEvent(pointer('pointermove', x + 90, y + 42));
    from.dispatchEvent(pointer('pointerup', x + 90, y + 42));
    await flush();
    expect([target.querySelector<HTMLSelectElement>('[data-field="from"]')?.value, target.querySelector<HTMLSelectElement>('[data-field="to"]')?.value]).toEqual(['application', id(410)]);
  });

  // Scenario: Error path — a connection that exists
  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  it('turns, removes and changes a connection, and undoes what the register refuses', async () => {
    const { target, tr } = await opened();
    const line = target.querySelector(`.lines li[data-key="${id(441)}"]`) as HTMLElement;
    line.querySelector<HTMLElement>('.said')?.click();
    await flush();
    expect(await entries(line)).toEqual(['Edit…', 'Turn round', 'Remove the connection']);
    await fromMenu(line, 'Turn round');
    expect(recordsSent(tr)[0]).toMatchObject({ kind: 'pattern_link', id: id(441), from: id(410), to: id(411) });
    tr.on('register.upsert_planning', err('RGS_PLANNING_DUPLICATE', 'These two are already connected in this way.'));
    const before = at(target, id(410));
    await fromMenu(block(target, id(410)), 'Move');
    await press('ArrowDown');
    await press('Enter');
    expect(words(target.textContent)).toContain('These two are already connected in this way.');
    expect(at(target, id(410))).toBe(before);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  it('asks before a block with connections and exceptions goes, and clears every stored place', async () => {
    const { target, tr } = await opened({}, planning({}, (t) => t.on('register.get_planning', ok({
      record: planned({ ...PATTERN, application_place: { column: 2, row: 2 } }),
      children: [{ ...roleRecord(0, 'Database'), place: { column: 0, row: 0 } }, roleRecord(1, 'Queue'), roleRecord(2, 'Cache'),
        { kind: 'pattern_following', id: id(420), pattern: P1, application: id(1) }, { kind: 'pattern_exception', id: id(430), following: id(420), role: id(411), reason: 'Moving soon', ends_on: '2027-03-31' },
        { kind: 'pattern_link', id: id(441), pattern: P1, from: id(411), to: id(410), link: 'sends_events', label: null }].map((r) => planned(r)), names: [],
    }))));
    await fromMenu(target.querySelector(`[data-testid="roles"] li[data-id="${id(411)}"]`), 'Remove the block');
    expect(tr.sentOf('register.delete')).toHaveLength(0);
    expect(words(target.querySelector('[role="alertdialog"]')?.textContent)).toContain('1 connection and 1 exception will be removed with it.');
    await click('Remove the block', target.querySelector('[role="alertdialog"]') as ParentNode);
    expect(tr.sentOf('register.delete')[0]?.input).toEqual({ at: AT, id: id(411) });
    await fromMenu(block(target, id(412)), 'Remove the block');
    expect(tr.sentOf('register.delete')[1]?.input).toEqual({ at: AT, id: id(412) });
    await fromMenu(target.querySelector('.widget-header'), 'Tidy up');
    expect(recordsSent(tr).map((r) => [r.kind, 'place' in r ? r.place : r.application_place])).toEqual([['pattern', null], ['pattern_role', null]]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-30
  it('offers no act on the shared tier, and zooms', async () => {
    const { target } = await opened({ tier: 'shared' });
    expect(target.querySelectorAll('.picture [aria-haspopup="menu"]')).toHaveLength(0);
    expect(target.querySelector('.picture [role="region"]')?.getAttribute('aria-label')).toMatch(/Picture of/);
    const wide = (): number => parseFloat((target.querySelector('.drawing') as HTMLElement).style.width);
    const before = wide();
    target.querySelector<HTMLButtonElement>('button[aria-label="Zoom in"]')?.click();
    await flush();
    expect(wide()).toBeCloseTo(before * 1.25);
    target.querySelector<HTMLButtonElement>('button[aria-label="Fit"]')?.click();
    await flush();
    expect(wide()).toBeCloseTo(before);
  });
});

describe('a target as a picture', () => {
  const boxes = (target: ParentNode): Record<string, string> => Object.fromEntries(Array.from(target.querySelectorAll<HTMLElement>('.blocks li')).map((b) => [words(b.querySelector('strong')?.textContent), b.style.top]));

  // Scenario: Happy path — today and target
  // spec: ordin-desktop/components/ScreensModule#SM-RG-23
  it('switches between today, the target and both, and leaves each item where it is', async () => {
    const tr = planning();
    const { target } = await draw(TargetArchitectures as Component<never>, { chosen: T1 }, tr);
    const inTarget = boxes(target);
    expect(Object.keys(inTarget).sort()).toEqual(['Billing', 'Invoicing', 'New CRM']);
    expect(words(target.querySelector(`.blocks li[data-key="${id(13)}"]`)?.textContent)).toContain('Change · Done');
    expect(words(target.querySelector(`.blocks li[data-key="${id(3)}"]`)?.textContent)).toContain('Not part of this target');
    expect(words(target.textContent)).toContain('Showing the first 150 items');
    target.querySelector<HTMLInputElement>('input[value="today"]')?.click();
    await flush();
    const today = boxes(target);
    expect(Object.keys(today).sort()).toEqual(['Billing', 'CRM Classic', 'Invoicing']);
    expect(today.Billing).toBe(inTarget.Billing);
    target.querySelector<HTMLInputElement>('input[value="both"]')?.click();
    await flush();
    expect(Object.keys(boxes(target))).toHaveLength(4);
    expect(Array.from(target.querySelectorAll('.legend li')).map((l) => words(l.textContent))).toEqual(['Only today', 'Only in the target']);
    expect(Array.from(target.querySelectorAll('.in-words li')).map((l) => words(l.textContent))).toEqual(['CRM Classic → Invoicing: Supports', 'Billing → Invoicing: Supports']);
    const context = target.querySelector<HTMLInputElement>('input[name="context"]') as HTMLInputElement;
    expect(context.checked).toBe(true);
    context.click();
    await flush();
    expect(tr.sentOf('register.report').map((e) => e.input).filter((i) => (i as { key: string }).key === 'target_view').at(-1)).toMatchObject({ params: { target: T1, context: false } });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-23
  it('an item opens its card, and one with a line has the menu of the line', async () => {
    const seen: string[] = [];
    const { target } = await draw(TargetArchitectures as Component<never>, { chosen: T1, onopen: (one: string) => seen.push(one) }, planning());
    const billing = target.querySelector(`.blocks li[data-key="${id(13)}"]`) as HTMLElement;
    billing.querySelector<HTMLButtonElement>('.node')?.click();
    expect(seen).toEqual([id(13)]);
    expect(await entries(billing)).toEqual(['Edit…', 'Choose initiatives…', 'Mark as done…', 'Remove the line']);
    expect(await entries(target.querySelector(`.blocks li[data-key="${id(3)}"]`))).toEqual([]);
  });
});

describe('targets and patterns among the changes to publish', () => {
  // spec: ordin-desktop/components/RegisterService#RGS-AP-11
  it('names an assessment and an exception by their element and their principle', async () => {
    const under = { principle: id(701), element: id(1), element_name: 'Billing' };
    const principle = { kind: 'principle', id: id(701), name: 'Buy before build' };
    const made = {
      principle_assessment: { kind: 'principle_assessment', id: id(702), ...under, result: 'follows' },
      principle_exception: { kind: 'principle_exception', id: id(703), ...under, reason: 'r', ends_on: '2028-12-31' },
    };
    const tr = transport((t) => {
      t.on('register.search', page([]));
      t.on('register.list_planning', (input) => {
        const one = (made as Record<string, unknown>)[(input as { kind: string }).kind];
        return page(one === undefined ? [] : [planned(one as never, 'new')]);
      });
      // The principle itself is not among the changes, so its name is read.
      t.on('register.get_planning', ok({ record: planned(principle as never), children: [], names: [], clashed_by: [] }));
    });
    const { target } = await draw(ChangeSetReview as Component<never>, {}, tr);
    const listed = Array.from(target.querySelectorAll('li > label')).map((l) => words(l.textContent));
    expect(listed).toEqual(['Principle assessment: Billing, Buy before build · New', 'Principle exception: Billing, Buy before build · New']);
  });
  // spec: ordin-desktop/components/ScreensModule#SM-RG-43
  it('names the fields of a principle in a choice between two versions, and lets its texts be typed', async () => {
    const mine = principleRecord({ statement: 'Buy first.' });
    const tr = principled({}, (t) => {
      t.on('register.search', page([]));
      t.on('register.list_planning', (input) => page((input as { kind: string }).kind === 'principle' ? [planned(mine, 'conflicting')] : []));
      t.on('register.get_planning', ok({ record: planned(mine, 'conflicting'), children: [], names: [], clashed_by: [], conflict: { theirs: principleRecord({ state: 'draft', strength: 'should' }), theirs_revision: 4, fields: ['statement', 'strength', 'state'] } }));
    });
    const { target } = await draw(ChangeSetReview as Component<never>, {}, tr);
    const groups = Array.from(target.querySelectorAll('.choice'));
    expect(groups.map((g) => words(g.querySelector('.field')?.textContent))).toEqual(['Statement', 'Strength', 'State of the principle']);
    expect(groups.map((g) => buttonNamed('Edit', g) !== undefined)).toEqual([true, false, false]);
  });
  // spec: ordin-desktop/components/ScreensModule#SM-RG-20
  it('lists them by kind and name, and settles a conflict by their own command', async () => {
    let settled = false;
    const theirs = { ...lineRecord(0, { note: 'Theirs', initiatives: [id(10)] }) };
    const tr = transport((t) => {
      t.on('register.search', page([]));
      t.on('register.get', ok({ element: FIXTURE[9], relations: [] }));
      t.on('register.list_planning', (input) => {
        const { kind, states } = input as { kind: string; states: string[] };
        expect(states).toEqual(['new', 'edited', 'deleted', 'conflicting']);
        if (kind === 'target') return page([planned(targetRecord(), 'edited')]);
        return page(kind === 'target_line' ? [planned(lineRecord(0, { note: 'Mine' }), settled ? 'edited' : 'conflicting'), planned(lineRecord(1), 'deleted')] : []);
      });
      t.on('register.get_planning', ok({ record: planned(lineRecord(0, { note: 'Mine' }), 'conflicting'), children: [], names: [{ id: id(1), name: 'CRM Classic', core_type: 'application', gone: false }], conflict: { theirs, theirs_revision: 4, fields: ['initiatives', 'note'] } }));
      t.on('register.resolve_planning', () => {
        settled = true;
        return ok(planned(lineRecord(0), 'edited'));
      });
      t.on('register.publish', err('RGS_SERVER_TOO_OLD', "Your team's shared register needs updating before it can hold targets and patterns. Your draft is safe."));
    });
    const { target } = await draw(ChangeSetReview as Component<never>, {}, tr);
    const listed = Array.from(target.querySelectorAll('li > label')).map((l) => words(l.textContent));
    expect(listed).toEqual(['Target: One platform · Changed', 'Target line: Retire CRM Classic · Needs a choice', 'Target line: Retire CRM Classic · Deleted']);
    const groups = target.querySelectorAll('.choice');
    expect(words(groups[0]?.textContent)).toBe('Initiatives Yours: – Theirs: Item 10 Keep mine Take theirs');
    expect(words(groups[1]?.textContent)).toBe('Note Yours: Mine Theirs: Theirs Keep mine Take theirs Edit');
    await click('Take theirs', groups[0] as ParentNode);
    await click('Keep mine', groups[1] as ParentNode);
    expect(tr.sentOf('register.resolve_planning')[0]?.input).toEqual({ at: AT, id: id(310), choices: [{ field: 'initiatives', choice: { choice: 'take_theirs' } }, { field: 'note', choice: { choice: 'keep_mine' } }] });
    expect(tr.sentOf('register.resolve')).toHaveLength(0);
    // Scenario: Error path — an older team server
    const message = target.querySelector('.message input') as HTMLInputElement;
    message.value = 'Targets';
    message.dispatchEvent(new Event('input'));
    await flush();
    (target.querySelectorAll('input[type="checkbox"]')[2] as HTMLInputElement).click();
    await flush();
    await click('Publish 2 changes', target);
    expect(tr.sentOf('register.publish')[0]?.input).toEqual({ at: AT, items: [T1, id(310)], message: 'Targets' });
    expect(words(target.textContent)).toContain("Your team's shared register needs updating before it can hold targets and patterns. Your draft is safe.");
    expect(target.querySelectorAll('li > label')).toHaveLength(3);
  });
});

describe('a picture enlarged and saved', () => {
  const box = (target: ParentNode): HTMLDialogElement => target.querySelector('dialog.picture') as HTMLDialogElement;
  const byLabel = (target: ParentNode, name: string) => target.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`);
  const saves = (tr: FakeTransport): FakeTransport => {
    tr.on('files.save_export', ok({ saved_path: 'One.drawio' }));
    tr.on('files.save_picture', ok({ saved_path: 'One.png' }));
    return tr;
  };
  const screen = async (view: string, name: string, tr: FakeTransport) => {
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: view }, tr);
    await click(name, target);
    return target;
  };
  const openMenu = async (target: HTMLElement): Promise<string[]> => {
    target.querySelector<HTMLButtonElement>('.screen-header [aria-haspopup="menu"]')?.click();
    await flush();
    return Array.from(target.querySelectorAll('.screen-header [role="menuitem"]')).map((b) => words(b.textContent));
  };

  // Scenario: Happy path — the whole picture at once
  // spec: ordin-desktop/components/ScreensModule#SM-RG-54
  it('fills the window with its choices and zoom, and Escape goes back to Enlarge', async () => {
    const { target } = await draw(TargetArchitectures as Component<never>, { chosen: T1 }, planning());
    const count = target.querySelectorAll('.blocks li').length;
    const first = target.querySelector('.blocks li');
    byLabel(target, 'Enlarge')?.click();
    await flush();
    const view = box(target);
    expect([view.classList.contains('big'), view.getAttribute('role'), view.open]).toEqual([true, 'dialog', true]);
    expect(words(view.querySelector('h3')?.textContent)).toBe('One platform');
    expect(view.querySelectorAll('.blocks li')).toHaveLength(count);
    expect(view.querySelector('.blocks li')).toBe(first);
    expect(byLabel(target, 'Enlarge')).toBeNull();
    expect(byLabel(view, 'Zoom in')).not.toBeNull();
    view.querySelector<HTMLInputElement>('input[value="today"]')?.click();
    await flush();
    expect(words(view.querySelector('.blocks')?.textContent)).toContain('CRM Classic');
    expect(document.activeElement).toBe(buttonNamed('Close', view));
    document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    await flush();
    expect([view.classList.contains('big'), view.getAttribute('role'), view.open]).toEqual([false, 'group', true]);
    expect(document.activeElement).toBe(byLabel(target, 'Enlarge'));
    expect(target.querySelector<HTMLInputElement>('input[value="today"]')?.checked).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-54
  it('a pattern can be drawn on while enlarged, and an act that opens a form closes the view', async () => {
    const { target } = await draw(ReferencePatterns as Component<never>, { chosen: P1 }, planning());
    byLabel(target, 'Enlarge')?.click();
    await flush();
    const node = target.querySelector(`.blocks li[data-key="${id(412)}"]`) as HTMLElement;
    node.querySelector<HTMLButtonElement>('[aria-haspopup="menu"]')?.click();
    await flush();
    Array.from(node.querySelectorAll<HTMLElement>('[role="menuitem"]')).find((b) => words(b.textContent) === 'Edit…')?.click();
    await flush();
    expect(target.querySelector('dialog.picture.big')).toBeNull();
    expect(target.querySelector('form')).not.toBeNull();
  });

  // Scenario: Happy path — a draw.io file that can be worked on
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  it.each([['targets', 'One platform'], ['patterns', 'Web app']])('the ⋯ menu of an open picture in %s saves it for draw.io', async (view, name) => {
    const tr = saves(planning());
    const target = await screen(view, name, tr);
    const entries = await openMenu(target);
    expect(entries.slice(entries.indexOf('Save as PDF…'), entries.indexOf('Save as PDF…') + 3)).toEqual(['Save as PDF…', 'Save as PNG…', 'Save for draw.io…']);
    await click('Save for draw.io…', target);
    await flush();
    const sent = tr.sentOf('files.save_export').at(-1)?.input as { file_name: string; text: string };
    expect(sent.file_name).toMatch(new RegExp(`^${name} · .+\\.drawio$`));
    expect(sent.text).toContain('<mxfile');
    expect(words(target.querySelector('.said')?.textContent)).toBe('Saved to One.drawio.');
  });

  // Scenario: Error path — the disk refuses
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  it('says what came of a save, and in the enlarged view too', async () => {
    const tr = saves(planning());
    const target = await screen('targets', 'One platform', tr);
    await openMenu(target);
    // This window has no canvas, so the PNG cannot be drawn.
    await click('Save as PNG…', target);
    expect(words(target.textContent)).toContain('This picture is too large to save as PNG. Save it for draw.io or as a PDF.');
    expect(tr.sentOf('files.save_picture')).toHaveLength(0);
    byLabel(target, 'Enlarge')?.click();
    await flush();
    const view = box(target);
    const fromView = async (answer: ReturnType<typeof ok>): Promise<void> => {
      tr.on('files.save_export', answer);
      view.querySelector<HTMLButtonElement>('.bar [aria-haspopup="menu"]')?.click();
      await flush();
      await click('Save for draw.io…', view);
      await flush();
    };
    // spec: ordin-desktop/components/ScreensModule#SM-RG-59
    tr.on('register.save_pdf', ok({ saved_path: 'One.pdf' }));
    view.querySelector<HTMLButtonElement>('.bar [aria-haspopup="menu"]')?.click();
    await flush();
    expect(Array.from(view.querySelectorAll('.bar [role="menuitem"]')).map((b) => words(b.textContent))).toEqual(['Save as PDF…', 'Save as PNG…', 'Save for draw.io…']);
    await click('Save as PDF…', view);
    for (let n = 0; n < 4; n++) await flush();
    expect(words(view.querySelector('.saved')?.textContent)).toBe('Saved to One.pdf.');
    await fromView(ok({ saved_path: 'One.drawio' }));
    expect(words(view.querySelector('.saved')?.textContent)).toBe('Saved to One.drawio.');
    await fromView(err('DSK_SAVE_COPY_FAILED', 'The file could not be saved.') as ReturnType<typeof ok>);
    expect(view.querySelector('.error-line')).not.toBeNull();
    expect(view.classList.contains('big')).toBe(true);
    await fromView(err('DSK_DIALOG_CANCELLED', '') as ReturnType<typeof ok>);
    expect([words(view.querySelector('.saved')?.textContent), view.querySelector('.error-line')]).toEqual(['', null]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-56
  it('offers neither without a picture', async () => {
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: 'targets' }, planning());
    const entries = await openMenu(target);
    expect(entries).not.toContain('Save as PNG…');
    expect(byLabel(target, 'Enlarge')).toBeNull();
  });
});

describe('the register as a PDF', () => {
  type Sent = { file_name: string; document: { title: string; as_of: string; sections: { heading: string; parts: { part: string }[] }[] } };
  const save = async (view: string | null, tr: FakeTransport, before: (target: HTMLElement) => Promise<void> = async () => undefined) => {
    tr.on('register.save_pdf', ok({ saved_path: 'Report.pdf' }));
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: view }, tr);
    await before(target);
    target.querySelector<HTMLButtonElement>('.screen-header [aria-haspopup="menu"]')?.click();
    await flush();
    await click(view === null ? 'Save the architecture report as PDF…' : 'Save as PDF…', target);
    for (let n = 0; n < 6; n++) await flush();
    return { target, sent: tr.sentOf('register.save_pdf').at(-1)?.input as Sent | undefined, said: words(target.querySelector('.said')?.textContent) };
  };

  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  it.each(REGISTER_VIEWS.map((v) => v.view).filter((v) => v !== 'dependencies'))('the %s view saves what it shows under its own name, with the tier and the date', async (view) => {
    const drawings = ['landscape', 'radar', 'roadmap', 'maturity', 'portfolio', 'overlap'];
    const { sent, said } = await save(view, (view === 'principles' ? principled : planning)({}, (t) => t.on('register.report', (input) => {
      const { key, params } = input as { key: string; params: Record<string, unknown> };
      const known: Record<string, unknown> = { radar: RADAR, roadmap: ROADMAP, maturity_gap: MATURITY, technology_overlap: OVERLAP, portfolio: PORTFOLIO, landscape: LANDSCAPE(2), target_gap: GAP, pattern_check: CHECK, principle_check: standing() };
      return (known[key] ?? (key === 'matrix' ? matrix(params.cell === 'relation' ? undefined : null) : report([figureFor('application.active', 4)]))) as ReturnType<typeof ok>;
    })));
    expect(said, view).toBe('Saved to Report.pdf.');
    expect(sent?.document.title).toBe(sent?.file_name);
    expect(sent?.document.as_of, view).toMatch(/^Your draft · \d+ \w+ \d{4}$/);
    expect(sent?.document.sections.flatMap((s) => s.parts).some((p) => p.part === (drawings.includes(view) ? 'drawing' : 'table')), view).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  it('the portfolio saves its quadrants with each application numbered as in the table', async () => {
    const { sent } = await save('portfolio', planning({}, (t) => t.on('register.report', PORTFOLIO)));
    type Shape = { shape: string; text?: string };
    const parts = (sent?.document.sections[0]?.parts ?? []) as { part: string; shapes?: Shape[]; rows?: string[][] }[];
    const drawn = parts.find((p) => p.part === 'drawing')?.shapes ?? [];
    const said = drawn.map((s) => s.text ?? '');
    for (const word of ['Invest', 'Migrate', 'Tolerate', 'Eliminate', 'Poor', 'Excellent', 'Business fit', 'Technical fit']) expect(said, word).toContain(word);
    const rows = parts.find((p) => p.part === 'table')?.rows ?? [];
    expect(rows.find((r) => r[0] === 'Ledger')?.slice(0, 3)).toEqual(['Ledger', '2', 'Migrate']);
    for (const [, n] of rows) if (n !== '–') expect(said, n).toContain(n);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  it('saves an open target with its picture as it is shown, and an open pattern with its picture', async () => {
    const one = await save('targets', planning(), async (target) => {
      await click('One platform', target);
      target.querySelector<HTMLInputElement>('input[value="today"]')?.click();
      await flush();
    });
    expect(one.sent?.document.sections.map((s) => s.heading)).toEqual(['Target: One platform']);
    expect(JSON.stringify(one.sent)).toContain('Show: Today');
    expect(JSON.stringify(one.sent?.document.sections[0]?.parts.find((p) => p.part === 'drawing'))).not.toContain('New CRM');
    const two = await save('patterns', planning(), (target) => click('Web app', target));
    expect(two.sent?.document.sections[0]).toMatchObject({ heading: 'Pattern: Web app' });
    expect(two.sent?.document.sections[0]?.parts.some((p) => p.part === 'drawing')).toBe(true);
  });

  // Scenario: Happy path — a register report
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  it('the element list saves the register report, with a section for each target and pattern and their pictures', async () => {
    const tr = planning({}, (t) => {
      t.on('register.field_use', ok([{ decl: { core_type: 'application', key: 'region', label: 'Region', kind: 'string' }, elements: 2 }]));
      t.on('register.report', (input) => {
        const known: Record<string, unknown> = { inventory: report([figureFor('application.active', 4)]), landscape: LANDSCAPE(2), portfolio: PORTFOLIO, radar: RADAR, roadmap: ROADMAP, maturity_gap: MATURITY, target_gap: GAP, target_view: VIEW, pattern_check: CHECK, principle_check: standing(STANDS, ['departs']) };
        return known[(input as { key: string }).key] as ReturnType<typeof ok>;
      });
    });
    const { sent, said } = await save(null, tr);
    expect(said).toBe('Saved to Report.pdf.');
    expect(sent?.document.title).toBe('Architecture · Mine');
    expect(sent?.document.sections.map((s) => s.heading)).toEqual(['Inventory', 'Landscape map', 'Applications', 'Technology', 'Roadmap', 'Target: One platform', 'Target: One platform', 'Pattern: Web app', 'Maturity assessment', 'Extra fields']);
    expect(words(JSON.stringify(sent))).toContain('- Billing departs from Buy before build.');
    for (const s of sent?.document.sections.filter((x) => /^(Target|Pattern):/.test(x.heading)) ?? []) expect(s.parts.some((p) => p.part === 'drawing'), s.heading).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-43
  it('the register report has the principles as their list has them, without retired ones', async () => {
    const tr = principled({}, (t) => {
      t.on('register.field_use', ok([]));
      t.on('register.list_planning', (input) => page((input as { kind: string }).kind === 'principle' ? [planned(principleRecord()), planned(principleRecord({ id: A2, name: 'Keep data safe', area: 'security', state: 'draft', code: null })), planned(principleRecord({ id: id(703), name: 'Old rule', state: 'retired' }))] : []));
      t.on('register.report', (input) => ((input as { key: string }).key === 'principle_check' ? standing([]) : report([])));
    });
    const { sent } = await save(null, tr);
    const [section, ...rest] = sent?.document.sections ?? [];
    expect(rest).toEqual([]);
    expect(section?.heading).toBe('Architecture principles');
    expect(section?.parts.map((p) => p.part)).toEqual(['text', 'table', 'text', 'table']);
    const said = JSON.stringify(section);
    expect(said).toContain('APP-1 Buy before build');
    expect(said).toContain('1 departs · 1 accepted · 1 not assessed');
    expect(said).not.toContain('Old rule');
    expect(words(said)).toContain('Agreed (1)');
    expect(words(said)).toContain('Drafts (1)');
  });

  // Scenario: Happy path — every pattern in one file
  // spec: ordin-desktop/components/ScreensModule#SM-RG-59
  it('the list of patterns is saved with every pattern in full, and not at all when one cannot be read', async () => {
    const other = { ...PATTERN, id: id(490), name: 'Batch job' };
    const two = (broken: boolean) => planning({}, (t) => {
      const [list, one] = [t.replies.get('register.list_planning'), t.replies.get('register.get_planning')] as ((input: unknown) => unknown)[];
      const answer = (reply: unknown, input: unknown) => (typeof reply === 'function' ? reply(input) : reply) as ReturnType<typeof ok>;
      t.on('register.list_planning', (input) => ((input as { kind: string }).kind === 'pattern' ? page([planned(PATTERN), planned(other)]) : answer(list, input)));
      t.on('register.get_planning', (input) => {
        if ((input as { id: string }).id !== other.id) return answer(one, input);
        return broken ? err('RGS_STORE', 'No room') : ok({ record: planned(other), children: [], names: [], clashed_by: [] });
      });
    });
    const { sent } = await save('patterns', two(false));
    expect(sent?.document.sections.map((s) => s.heading)).toEqual(['Reference patterns', 'Pattern: Batch job', 'Pattern: Web app']);
    for (const s of sent?.document.sections.slice(1) ?? []) expect(s.parts.some((p) => p.part === 'drawing'), s.heading).toBe(true);
    const failed = await save('patterns', two(true));
    expect(failed.sent).toBeUndefined();
    expect(failed.target.querySelector('.error-line')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  it('leaves out what is empty, says when there is nothing, and draws nothing when the chooser is closed', async () => {
    const empty = transport((t) => {
      t.on('register.report', report([]));
      t.on('register.field_use', ok([]));
    });
    const nothing = await save(null, empty);
    expect(nothing.sent).toBeUndefined();
    expect(nothing.said).toBe('There is nothing here to save yet.');
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance: 'radar' }, transport((t) => t.on('register.save_pdf', err('DSK_DIALOG_CANCELLED', ''))));
    target.querySelector<HTMLButtonElement>('.screen-header [aria-haspopup="menu"]')?.click();
    await flush();
    await click('Save as PDF…', target);
    expect(words(target.querySelector('.said')?.textContent)).toBe('');
    expect(target.querySelector('.error-line')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  it('a part of the report that cannot be read stops the PDF with its own sentence', async () => {
    const tr = transport((t) => {
      t.on('register.field_use', ok([]));
      t.on('register.report', (input) => ((input as { key: string }).key === 'radar' ? err('RGS_STORE', 'No room') : report([])));
    });
    const { target, sent, said } = await save(null, tr);
    expect(sent).toBeUndefined();
    expect(said).toBe('');
    expect(target.querySelector('.error-line')).not.toBeNull();
  });
});

describe('one register on the architecture screens', () => {
  const GROUP = { ...MINE, id: id(61), name: 'Group standards', main_of: [] };
  const LABS = { ...MINE, id: id(62), name: 'Labs', main_of: [] };
  type Input = { at: { in: string; register?: string }; id?: string };
  const registerOf = (input: unknown): string => (input as Input).at.register ?? 'main';
  const element = (n: number, name: string) => ({ ...FIXTURE[0], element: { ...FIXTURE[0]?.element, id: id(n), name } });
  const pattern = (n: number, name: string, status = 'active') => planned({ ...PATTERN, id: id(n), name, status });
  /** Mine is the workspace's; Group standards holds two elements and two patterns. */
  const several = (others = [GROUP], extra: (t: FakeTransport) => void = () => undefined): FakeTransport => transport((t) => {
    t.on('register.list', ok([MINE, ...others]));
    t.on('register.search', (input) => page(registerOf(input) === 'main' ? [element(1, 'Billing')] : [element(501, 'Billing'), element(502, 'Gateway')]));
    t.on('register.list_planning', (input) => page(registerOf(input) === GROUP.id && (input as { kind: string }).kind === 'pattern' ? [pattern(601, 'Web app'), pattern(602, 'Batch', 'archived')] : []));
    extra(t);
  });
  const screen = (tr: FakeTransport, instance: string | null = null) => draw(RegisterScreen as Component<never>, { workspaceId: WORKSPACE, instance }, tr);
  const openCopy = async (target: HTMLElement): Promise<HTMLElement> => {
    await fromMenu(target.querySelector('.screen-header'), 'Copy from another register…');
    return target.querySelector('[data-testid="copy-page"]') as HTMLElement;
  };
  const box = (page: HTMLElement, name: string): HTMLInputElement => page.querySelector(`input[aria-label="${name}"]`) as HTMLInputElement;
  const pick = async (page: HTMLElement, ...names: string[]): Promise<void> => {
    for (const name of names) box(page, name).click();
    await flush();
  };
  const from = async (page: HTMLElement, value: string): Promise<void> => {
    const select = page.querySelector('select[name="from"]') as HTMLSelectElement;
    select.value = value;
    select.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
  };
  const chosen = (page: HTMLElement): string => words(page.querySelector('p[role="status"]')?.textContent);

  // spec: ordin-desktop/components/ScreensModule#SM-RG-49
  it.each(REGISTER_VIEWS.map((v) => v.view))('the %s view reads and draws the register of the workspace only', async (view) => {
    const { target, tr } = await screen(several([GROUP, LABS]), view);
    expect(words(target.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Mine');
    expect(words(target.textContent)).not.toMatch(/Group standards|Labs|Read only|main register/i);
    for (const h of target.querySelectorAll('th')) expect(words(h.textContent)).not.toBe('Register');
    for (const c of tr.sent.filter((e) => 'at' in ((e.input ?? {}) as object))) expect((c.input as Input).at).toEqual(AT);
  });

  // Scenario: Happy path — adding says where
  // spec: ordin-desktop/components/ScreensModule#SM-RG-50
  it.each([
    ['targets', 'a target'],
    ['patterns', 'a pattern'],
    ['principles', 'a principle'],
  ])('on the %s view the plus, its tooltip, the menu and the form say that it adds %s', async (view, what) => {
    const { target } = await screen(several(), view);
    const plus = target.querySelector<HTMLButtonElement>(`.screen-header button[aria-label="Add ${what}…"]`);
    expect(plus?.title).toBe(`Add ${what}…`);
    expect(await entries(target.querySelector('.screen-header'))).toContain(`Add ${what}…`);
    plus?.click();
    await flush();
    const form = target.querySelector('form') as HTMLElement;
    expect(words(form.querySelector('h3')?.textContent)).toBe(`Add ${what}`);
    expect(form.querySelector('[name="register"], [data-field="register"]')).toBeNull();
    // The register's name stays in sight above the form.
    expect(words(target.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Mine');
  });

  // Scenario: Happy path — copying three items
  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  it('copies chosen elements and patterns together, and names what was left out', async () => {
    const { target, tr } = await screen(several([GROUP], (t) => {
      t.on('register.copy', ok({ ids: [id(901), id(902), id(903)], items: 9, left_out: [{ on: 'Billing', what: { field: { label: 'Region' } } }, { on: 'Web app', what: { approved: { name: 'PostgreSQL' } } }] }));
    }));
    const page = await openCopy(target);
    expect(words(page.querySelector('h3')?.textContent)).toBe('Copy to Mine');
    expect(document.activeElement).toBe(page.querySelector('h3'));
    // The only other register is chosen, and the elements are first.
    expect(page.querySelector<HTMLSelectElement>('select[name="from"]')?.value).toBe(GROUP.id);
    expect(Array.from(page.querySelectorAll('.element-list h3, .records h3')).map((h) => words(h.textContent))).toEqual(['Elements', 'Reference patterns', 'Architecture principles']);
    expect(words(page.querySelector('[data-kind="pattern"]')?.textContent)).toContain('Batch Archived');
    expect(page.querySelector('input[type="search"]')).not.toBeNull();
    expect(chosen(page)).toBe('Nothing chosen yet.');
    expect(page.querySelectorAll('[data-default="true"]')).toHaveLength(1);
    expect(buttonNamed('Copy', page)?.disabled).toBe(true);
    await pick(page, 'Billing');
    expect(chosen(page)).toBe('1 chosen. It becomes a new item in Mine, even where it has one of the same name. Later changes to one do not reach the other.');
    await pick(page, 'Gateway', 'Web app');
    expect(chosen(page)).toBe('3 chosen. They become new items in Mine, even where it has one of the same name. Later changes to one do not reach the other.');
    const reads = tr.sentOf('register.search').length;
    await click('Copy', page);
    expect(tr.sentOf('register.copy').map((c) => c.input)).toEqual([{ workspace_id: WORKSPACE, from: GROUP.id, what: [{ element: id(501) }, { element: id(502) }, { pattern: id(601) }] }]);
    expect(target.querySelector('[data-testid="copy-page"]')).toBeNull();
    expect(words(target.querySelector('.said')?.textContent)).toBe('Copied 3 items to Mine.');
    expect(document.activeElement).toBe(target.querySelector('.said'));
    const left = target.querySelector('[data-testid="left-out"]');
    expect(words(left?.querySelector('p')?.textContent)).toBe('Left out, because it belongs to Group standards:');
    expect(Array.from(left?.querySelectorAll('li') ?? []).map((l) => words(l.textContent))).toEqual(['Billing: the extra field Region', 'Web app: the approved item PostgreSQL']);
    expect(tr.sentOf('register.search').length).toBeGreaterThan(reads);
    expect(registerOf(tr.sentOf('register.search').at(-1)?.input)).toBe('main');
  });

  // Scenario: Edge case — copying from another register
  // spec: ordin-desktop/components/ScreensModule#SM-RG-43
  it('has each principle with its area and state, and says how many assessments were left out', async () => {
    const { target, tr } = await screen(several([GROUP], (t) => {
      t.on('register.list_planning', (input) => page(registerOf(input) === GROUP.id && (input as { kind: string }).kind === 'principle' ? [planned(principleRecord({ id: id(651), name: 'Keep data safe', area: 'security', state: 'draft' })), planned(principleRecord())] : []));
      t.on('register.copy', ok({ ids: [id(901)], items: 1, left_out: [{ on: 'Buy before build', what: { assessments: { count: 2 } } }] }));
    }));
    const copy = await openCopy(target);
    expect(Array.from(copy.querySelectorAll('.element-list h3, .records h3')).map((h) => words(h.textContent))).toEqual(['Elements', 'Reference patterns', 'Architecture principles']);
    expect(Array.from(copy.querySelectorAll('[data-kind="principle"] label')).map((l) => words(l.textContent))).toEqual(['Buy before build Application · Agreed', 'Keep data safe Security · Draft']);
    await pick(copy, 'Buy before build');
    expect(chosen(copy)).toMatch(/^1 chosen\./);
    await click('Copy', copy);
    expect(tr.sentOf('register.copy').map((c) => c.input)).toEqual([{ workspace_id: WORKSPACE, from: GROUP.id, what: [{ principle: A1 }] }]);
    expect(words(target.querySelector('.said')?.textContent)).toBe('Copied 1 item to Mine.');
    expect(Array.from(target.querySelectorAll('[data-testid="left-out"] li')).map((l) => words(l.textContent))).toEqual(['Buy before build: 2 assessments']);
  });

  // spec: ordin-desktop/components/RegisterService#RGS-AP-12
  it('says what a copied principle left behind', async () => {
    const { target } = await screen(several([GROUP], (t) => {
      t.on('register.copy', ok({ ids: [id(901)], items: 1, left_out: [
        { objective: { name: 'Spend less' } }, { pattern: { name: 'Web app' } }, { initiative: { name: 'Move' } }, { clash: { name: 'Keep data safe' } }, { assessments: { count: 12 } }, { exceptions: { count: 1 } },
      ].map((what) => ({ on: 'Buy first', what })) }));
    }));
    const page = await openCopy(target);
    await pick(page, 'Billing');
    await click('Copy', page);
    expect(Array.from(target.querySelectorAll('[data-testid="left-out"] li')).map((l) => words(l.textContent))).toEqual([
      'Buy first: the objective Spend less', 'Buy first: the reference pattern Web app', 'Buy first: the initiative Move', 'Buy first: the clash with Keep data safe', 'Buy first: 12 assessments', 'Buy first: 1 exception',
    ]);
  });

  // Scenario: Edge case — one register only
  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  it('offers no copy with one register, nor on the shared tier', async () => {
    const one = await screen(several([]));
    expect(await entries(one.target.querySelector('.screen-header'))).not.toContain('Copy from another register…');
    const { target } = await screen(several([GROUP], (t) => t.on('register.status', ok({ changes: 0, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null }))));
    const tiers = target.querySelector('.tier-switch select') as HTMLSelectElement;
    expect(await entries(target.querySelector('.screen-header'))).toContain('Copy from another register…');
    tiers.value = 'shared';
    tiers.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    expect(await entries(target.querySelector('.screen-header'))).not.toContain('Copy from another register…');
  });

  // Scenario: Edge case — another register is chosen halfway
  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  it('with several registers asks which, and another register clears the choice', async () => {
    const { target, tr } = await screen(several([GROUP, LABS]));
    const page = await openCopy(target);
    expect(page.querySelector<HTMLSelectElement>('select[name="from"]')?.value).toBe('');
    expect(page.querySelector('[data-widget="element-list"]')).toBeNull();
    await from(page, GROUP.id);
    expect(Array.from(page.querySelectorAll('.element-list h3, .records h3')).map((h) => words(h.textContent))).toEqual(['Elements', 'Reference patterns', 'Architecture principles']);
    await pick(page, 'Billing', 'Web app');
    expect(chosen(page)).toMatch(/^2 chosen\./);
    await from(page, LABS.id);
    expect(chosen(page)).toBe('Nothing chosen yet.');
    expect(buttonNamed('Copy', page)?.disabled).toBe(true);
    expect(words(page.textContent)).toContain('This register has no reference patterns.');
    expect(words(page.textContent)).toContain('This register has no architecture principles.');
    expect((tr.sentOf('register.search').at(-1)?.input as Input).at).toEqual({ in: 'named', register: LABS.id });
    await click('Cancel', page);
    expect(target.querySelector('[data-testid="copy-page"]')).toBeNull();
    expect(tr.sentOf('register.copy')).toHaveLength(0);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  it('lets no more than a hundred be chosen', async () => {
    const many = Array.from({ length: 101 }, (_, n) => element(1000 + n, `E${n}`));
    const { target } = await screen(several([GROUP], (t) => t.on('register.search', page(many))));
    const copy = await openCopy(target);
    const all = copy.querySelector<HTMLInputElement>('thead input') as HTMLInputElement;
    expect(all.disabled).toBe(true);
    for (let n = 0; n < 100; n += 1) box(copy, `E${n}`).click();
    await flush();
    expect(chosen(copy)).toMatch(/^100 chosen\..* At most 100 at a time$/);
    expect([box(copy, 'E100').disabled, box(copy, 'Web app').disabled, box(copy, 'E0').disabled]).toEqual([true, true, false]);
    await pick(copy, 'E0');
    expect([box(copy, 'E100').disabled, box(copy, 'Web app').disabled]).toEqual([false, false]);
  });

  // Scenario: Error path — the copy is refused
  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  it('a refused copy keeps what still exists chosen', async () => {
    const { target, tr } = await screen(several([GROUP], (t) => {
      t.on('register.copy', err('RGS_STORE', ''));
      t.on('register.get', (input) => ((input as Input).id === id(502) ? err('RGS_NOT_FOUND', '') : ok({ element: element(501, 'Billing'), relations: [] })));
      t.on('register.get_planning', ok({ record: pattern(601, 'Web app'), children: [], names: [] }));
    }));
    const page = await openCopy(target);
    await pick(page, 'Billing', 'Gateway', 'Web app');
    await click('Copy', page);
    expect(page.querySelector('.error-line')).not.toBeNull();
    expect(chosen(page)).toMatch(/^3 chosen\./);
    tr.on('register.copy', err('RGS_NOT_FOUND', ''));
    const reads = tr.sentOf('register.search').length;
    await click('Copy', page);
    expect(page.querySelector('.error-line')).not.toBeNull();
    expect(chosen(page)).toMatch(/^2 chosen\./);
    expect([box(page, 'Billing').checked, box(page, 'Gateway').checked, box(page, 'Web app').checked]).toEqual([true, false, true]);
    expect(tr.sentOf('register.search').length).toBeGreaterThan(reads);
    expect(words(target.querySelector('.said')?.textContent)).toBe('');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  it('a register deleted meanwhile is no longer offered, and none is chosen', async () => {
    const { target, tr } = await screen(several([GROUP, LABS]));
    const page = await openCopy(target);
    await from(page, GROUP.id);
    await pick(page, 'Billing');
    tr.on('register.copy', err('RGS_REGISTER_UNKNOWN', 'It may have been deleted.'));
    tr.on('register.list', ok([MINE, LABS]));
    await click('Copy', page);
    const still = target.querySelector('[data-testid="copy-page"]') as HTMLElement;
    expect(words(still.querySelector('.error-line')?.textContent)).toContain('It may have been deleted.');
    expect(still.querySelector<HTMLSelectElement>('select[name="from"]')?.value).toBe('');
    expect(Array.from(still.querySelectorAll('select[name="from"] option')).map((o) => words(o.textContent))).toEqual(['Choose a register', 'Labs']);
    expect(chosen(still)).toBe('Nothing chosen yet.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  it('a list that cannot be read says so in its place, and the other can be used', async () => {
    const { target, tr } = await screen(several([GROUP], (t) => t.on('register.list_planning', err('RGS_STORE', '', { action: 'try_again' }))));
    const page = await openCopy(target);
    const patterns = page.querySelector('[data-kind="pattern"]') as HTMLElement;
    expect(patterns.querySelector('.error-line')).not.toBeNull();
    await pick(page, 'Billing');
    expect(buttonNamed('Copy', page)?.disabled).toBe(false);
    tr.on('register.list_planning', () => ok({ items: [pattern(601, 'Web app')], next_cursor: null }));
    await click('Try again', patterns);
    expect(box(page, 'Web app')).not.toBeNull();
    expect(box(page, 'Billing').checked).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-53
  it('the import page says which register the file is from, when it names one, and which it goes into', async () => {
    const preview = { import_id: id(700), made_at: '2026-12-01T10:00:00Z', added: 1, changed: 0, same: 0, refused_total: 0, rows: [], refused: [] };
    for (const [register_name, named] of [['Group standards', true], [null, false]] as const) {
      const { target } = await screen(several([], (t) => t.on('register.read_import', ok({ ...preview, register_name }))));
      await fromMenu(target.querySelector('.screen-header'), 'Import…');
      const said = words(target.querySelector('.planning-form')?.textContent);
      expect(said.includes('From the register Group standards')).toBe(named);
      expect(said).toContain('Into Mine');
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-53
  it('says under the choice of an agent’s access which register it is for', async () => {
    const { target } = await draw(RegisterAccess as Component<never>, { workspaceId: WORKSPACE, agentInstanceId: id(70) }, transport((t) => t.on('register.access', ok({ agent_instance_id: id(70), workspace_id: WORKSPACE, level: 'read' }))));
    expect(words(target.querySelector('.hint')?.textContent)).toBe('For this workspace’s architecture.');
  });
});
