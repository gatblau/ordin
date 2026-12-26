// @vitest-environment happy-dom
// The architecture register on the screens (ScreensModule.md SM-RG-1 to SM-RG-15): the pure rules, then
// each of the fourteen widgets over a fixture register of 40 elements served by the fake backend, and the
// Register screen's main action and refusal.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { startApp } from '../src/lib/app/bootstrap';
import { i18n } from '../src/lib/i18n/fluent';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import ApplicationPortfolio from '../src/lib/views/register/ApplicationPortfolio.svelte';
import ChangeSetReview from '../src/lib/views/register/ChangeSetReview.svelte';
import ConnectTeamDialog from '../src/lib/views/register/ConnectTeamDialog.svelte';
import DependencyMap from '../src/lib/views/register/DependencyMap.svelte';
import OverlapMap from '../src/lib/views/register/OverlapMap.svelte';
import ElementCard from '../src/lib/views/register/ElementCard.svelte';
import ElementList from '../src/lib/views/register/ElementList.svelte';
import LandscapeMap from '../src/lib/views/register/LandscapeMap.svelte';
import LifecycleTimeline from '../src/lib/views/register/LifecycleTimeline.svelte';
import MaturityAssessment from '../src/lib/views/register/MaturityAssessment.svelte';
import RegisterAccess from '../src/lib/views/register/RegisterAccess.svelte';
import RegisterMatrix from '../src/lib/views/register/RegisterMatrix.svelte';
import RegisterScreen from '../src/lib/views/register/RegisterScreen.svelte';
import RelationGraph from '../src/lib/views/register/RelationGraph.svelte';
import ReportFigure from '../src/lib/views/register/ReportFigure.svelte';
import RoadmapWidget from '../src/lib/views/register/RoadmapWidget.svelte';
import TechnologyRadar from '../src/lib/views/register/TechnologyRadar.svelte';
import { cellPoint, classes, classOf, models, months, radarPoint, REGISTER_VIEWS, RELATIONS, treeOrder, wholeClasses, within, yearsFrom } from '../src/lib/views/register/register-model';
import { err, FakeTransport, hello, ok, R1_GROUPS, settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const GROUPS = [...R1_GROUPS, 'register'];
const SERVER = '01940c2e-7a51-7c3a-9a0e-00000000beef';
const id = (n: number): string => `01940c2e-7a51-7c3a-9a0e-${n.toString(16).padStart(12, '0')}`;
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
const DUPLICATION = report([figureFor(id(3), { count: 2, applications: [named(1, 'Billing'), named(13, 'Ledger')] }, 'Invoicing')]);

function transport(extra: (tr: FakeTransport) => void = () => undefined): FakeTransport {
  const tr = new FakeTransport({ localGroups: GROUPS });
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
    if (key === 'duplication') return DUPLICATION;
    if (key === 'portfolio') return String(params.as_of) < '2026-06-01' ? PORTFOLIO_BEFORE : PORTFOLIO;
    if (key === 'matrix') return params.cell === 'relation' ? matrix() : matrix(params.cell === 'field:radar_ring' ? 'hold' : null);
    if (key === 'landscape') return params.colour_by === 'it_component_count' ? LANDSCAPE(3) : LANDSCAPE(2);
    return report([figureFor('application.active', 4, 'Applications')]);
  });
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
  const part = mount(component, { target, props: { handle: app.local.handle, backend: app.local, tier: 'local', ...props } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  drawn.push({ target, part });
  await flush();
  return { app, tr, target };
}

const words = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const buttonNamed = (name: string, root: ParentNode = document): HTMLButtonElement | undefined =>
  Array.from(root.querySelectorAll('button')).find((b) => words(b.textContent) === name);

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

  it('a shared tier names its revision', async () => {
    const tr = transport((t) => t.on('register.search', page(FIXTURE.map((f) => ({ ...f, tier: 'shared', meta: null, revision: 7 })))));
    const { target } = await draw(ElementList as Component<never>, { tier: 'shared' }, tr);
    expect(words(target.querySelector('[data-testid="widget-tier"]')?.textContent)).toBe('Shared, revision 7');
  });
});

describe('drill down from a report figure', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  it('opens an element list filtered to the figure', async () => {
    const { tr, target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: 'inventory' });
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

  it('the maturity assessment shows score, target, gap, date and trend', async () => {
    const { target } = await draw(MaturityAssessment as Component<never>, {});
    const row = target.querySelector(`li[data-id="${id(3)}"]`);
    expect(words(row?.querySelector('.score')?.textContent)).toBe('L2 Repeatable');
    expect(words(row?.querySelector('.target-words')?.textContent)).toBe('Target L4 Managed');
    expect(words(row?.querySelector('.gap')?.textContent)).toBe('Gap 2');
    expect(words(row?.querySelector('.assessed')?.textContent)).toBe('Assessed 2027-03-10');
    expect(row?.querySelector('.trend')?.getAttribute('data-points')).toBe('2');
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
    expect(tr.sentOf('register.report').at(-1)?.input).toEqual({ tier: 'local', key: 'portfolio', params: { as_of: '2026-03-01' } });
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
      { tier: 'local', key: 'matrix', params: { rows: 'application', columns: 'business_capability', cell: 'relation' } },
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
  it('keeps Publish as its one main action beside the portfolio and the matrix, whose headers hold fields only', async () => {
    const link = { relation: { id: id(90), kind: 'supports', from: id(1), to: id(2), description: '', extra: {}, provenance: { source: 'local' } }, meta: null, tier: 'local', revision: null };
    const tr = transport((t) => {
      t.on('register.status', ok({ changes: 2, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null }));
      t.on('register.get', ok({ element: { ...FIXTURE[0], element: { ...FIXTURE[0]?.element, business_fit: 'adequate', technical_fit: 'poor', fit_assessed_on: '2026-12-01', fit_note: 'Ageing' } }, relations: [link] }));
    });
    let target!: HTMLElement;
    for (const [view, widget] of [['portfolio', 'application-portfolio'], ['matrix', 'matrix']] as const) {
      ({ target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: view }, tr));
      expect(Array.from(target.querySelectorAll('[data-default="true"]')).map((b) => words(b.textContent))).toEqual(['Publish']);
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
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: null });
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
    const widgets: Record<string, string> = { inventory: 'report-figure', landscape: 'landscape-map', dependencies: 'dependency-map', overlap: 'overlap-map', portfolio: 'application-portfolio', matrix: 'matrix', radar: 'technology-radar', roadmap: 'roadmap', maturity: 'maturity-assessment' };
    expect(REGISTER_VIEWS.map((v) => v.view).sort()).toEqual(Object.keys(widgets).sort());
    const drawn = (target: HTMLElement): (string | null)[] => Array.from(target.querySelectorAll('[data-widget]')).map((w) => w.getAttribute('data-widget'));
    for (const { view } of REGISTER_VIEWS) {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: view });
      expect(drawn(target), view).toEqual([widgets[view]]);
    }
    for (const instance of [null, 'no-such-view']) {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance });
      expect(drawn(target)).toEqual(['element-list']);
      expect(words(target.textContent)).toContain('The same register in all your workspaces.');
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-1
  it('shows no Publish button when no team is connected', async () => {
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: null });
    expect(buttonNamed('Publish', target)).toBeUndefined();
    expect(target.querySelectorAll('[data-default="true"]')).toHaveLength(0);
  });

  it('shows Publish when a team is connected and there are changes', async () => {
    const tr = transport((t) => t.on('register.status', ok({ changes: 2, conflicts: 0, team: ['backend', id(77)], shared_revision: 4, last_pull: null })));
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: null }, tr);
    expect(buttonNamed('Publish', target)).toBeDefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-3
  it('a refused publish lists the two items and offers Pull from the team server', async () => {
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
    expect(words(alert?.querySelector('p')?.textContent)).toBe('Someone published newer changes to 2 items. Pull them, choose what to keep, then publish again.');
    expect(alert?.querySelectorAll('li')).toHaveLength(2);
    expect(buttonNamed('Pull from the team server', alert as ParentNode)).toBeDefined();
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
    expect(tr.sentOf('register.publish')[0]?.input).toEqual({ message: 'New links' });
    (target.querySelectorAll('input[type="checkbox"]')[1] as HTMLInputElement).click();
    await flush();
    buttonNamed('Publish 1 change', target)?.click();
    await flush();
    expect(tr.sentOf('register.publish')[1]?.input).toEqual({ items: [id(1), id(90)], message: 'New links' });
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
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: null }, tr);
    expect(tr.sentOf('register.pull')).toHaveLength(1);
    expect(words(target.textContent)).toContain('2 items need a choice.');
    buttonNamed('Choose what to keep', target)?.click();
    await flush();
    expect(target.querySelector('[data-widget="change-set-review"]')).not.toBeNull();
  });

  it('names the newer revision when it could not be pulled, and does not ask again for the same one', async () => {
    const tr = transport((t) => {
      t.on('register.status', statusWith({ newer_revision: 6 }));
      t.on('register.pull', err('TSRV_FUNCTION_OFF', 'Off.'));
    });
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    try {
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: null }, tr);
      expect(words(target.textContent)).toContain('Newer shared revision: 6');
      const asked = tr.sentOf('register.status').length;
      vi.advanceTimersByTime(5_000);
      await flush();
      expect(tr.sentOf('register.status').length).toBeGreaterThan(asked);
      expect(tr.sentOf('register.pull')).toHaveLength(1);
    } finally {
      vi.useRealTimers();
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-1
  it('Connect to a team… lists the teams of the connected team servers that share a register', async () => {
    const tr = transport((t) => {
      t.on('servers.list', ok([{ server_connection_id: id(200), display_name: 'Studio server', address: 'https://studio', state: 'connected', backend: SERVER, as_of: null }]));
      const local = t.replies.get('service.hello');
      t.on('service.hello', (input, envelope) =>
        envelope.backend === SERVER ? ok(hello(SERVER, ['service', 'team'])) : typeof local === 'function' ? local(input, envelope) : (local as never));
      const team = (n: number, name: string, functions: string[]) => ({ team_id: id(n), name, role: 'member', functions, revision: 4 });
      t.on('team.mine', ok([team(77, 'Platform', ['workspace', 'register']), team(78, 'Notes only', ['workspace'])]));
      t.on('register.connect_team', statusWith({}));
    });
    let connected = 0;
    const { target } = await draw(ConnectTeamDialog as Component<never>, { onclose: () => undefined, onconnected: () => (connected += 1) }, tr);
    const labels = Array.from(target.querySelectorAll('fieldset label')).map((l) => words(l.textContent));
    expect(labels).toHaveLength(1);
    expect(labels[0]).toContain('Platform on');
    expect(tr.sentOf('team.mine')[0]?.backend).toBe(SERVER);
    expect(buttonNamed('Connect', target)?.disabled).toBe(true);
    (target.querySelector('input[type="radio"]') as HTMLInputElement).click();
    await flush();
    buttonNamed('Connect', target)?.click();
    await flush();
    expect(tr.sentOf('register.connect_team')[0]?.input).toEqual({ backend: SERVER, team_id: id(77) });
    expect(connected).toBe(1);
  });

  it('Connect to a team… is in the menu, and says what to do when no server shares a register', async () => {
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: null });
    (target.querySelector('.menu-host > button') as HTMLButtonElement).click();
    await flush();
    expect(buttonNamed('Pull from the team server', target)?.disabled).toBe(true);
    buttonNamed('Connect to a team…', target)?.click();
    await flush();
    expect(words(target.querySelector('[role="dialog"]')?.textContent)).toContain('None of your team servers offers a shared register yet.');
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
      const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: view.view }, tr);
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
    await pick(target.querySelector('select[name="shows"]') as HTMLSelectElement, 'application');
    expect(words(target.querySelector('.ranked .name')?.textContent)).toBe('Invoicing');
    expect(target.querySelectorAll('.ranked .chip')).toHaveLength(2);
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
  it('a view starts a new element from its own kind, with Save as the one main action', async () => {
    const tr = editable((t) => t.on('register.status', ok({ changes: 2, conflicts: 0, team: [SERVER, id(77)], shared_revision: 4, last_pull: null })));
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: 'roadmap' }, tr);
    (target.querySelector('button[aria-label="Add an element…"]') as HTMLButtonElement).click();
    await flush();
    expect((target.querySelector('[data-field="core_type"]') as HTMLSelectElement).value).toBe('initiative');
    expect(Array.from(target.querySelectorAll('[data-default="true"]')).map((b) => words(b.textContent))).toEqual(['Save']);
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
    const { target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: null }, tr);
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
    expect(Array.from(kinds.options).map((o) => words(o.textContent))).toEqual(['Choose…', 'Application – Supports – Invoicing', 'Initiative – Changes – Invoicing']);
    await pick(kinds, 'in.supports.application');
    await pick(target.querySelector('[data-field="other"]') as HTMLSelectElement, id(1));
    await submit(target, 'relation-form');
    expect(tr.sentOf('register.upsert_relation')[0]?.input).toEqual({ relation: { kind: 'supports', from: id(1), to: id(3) } });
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
    expect(tr.sentOf('register.delete')[0]?.input).toEqual({ id: id(3) });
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
