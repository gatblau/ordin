// @vitest-environment happy-dom
// The architecture register on the screens (ScreensModule.md SM-RG-1 to SM-RG-7): the pure rules, then
// each of the twelve widgets over a fixture register of 40 elements served by the fake backend, and the
// Register screen's main action and refusal.
import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { startApp } from '../src/lib/app/bootstrap';
import { i18n } from '../src/lib/i18n/fluent';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import ChangeSetReview from '../src/lib/views/register/ChangeSetReview.svelte';
import DependencyMap from '../src/lib/views/register/DependencyMap.svelte';
import ElementCard from '../src/lib/views/register/ElementCard.svelte';
import ElementList from '../src/lib/views/register/ElementList.svelte';
import LandscapeMap from '../src/lib/views/register/LandscapeMap.svelte';
import LifecycleTimeline from '../src/lib/views/register/LifecycleTimeline.svelte';
import MaturityAssessment from '../src/lib/views/register/MaturityAssessment.svelte';
import RegisterMatrix from '../src/lib/views/register/RegisterMatrix.svelte';
import RegisterScreen from '../src/lib/views/register/RegisterScreen.svelte';
import RelationGraph from '../src/lib/views/register/RelationGraph.svelte';
import ReportFigure from '../src/lib/views/register/ReportFigure.svelte';
import RoadmapWidget from '../src/lib/views/register/RoadmapWidget.svelte';
import TechnologyRadar from '../src/lib/views/register/TechnologyRadar.svelte';
import { classes, classOf } from '../src/lib/views/register/register-model';
import { err, FakeTransport, ok, R1_GROUPS, settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const GROUPS = [...R1_GROUPS, 'register'];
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
  figureFor('downstream', { count: 2, rows: [
    { id: id(2), name: 'Orders', core_type: 'application', distance: 1, direction: 'downstream', criticality: 'high', single_point_of_failure: false },
    { id: id(26), name: 'Database', core_type: 'it_component', distance: 2, direction: 'downstream', criticality: 'mission_critical', single_point_of_failure: true },
  ] }),
  figureFor('upstream', { count: 0, rows: [] }),
  figureFor('single_points_of_failure', { count: 1, rows: [{ id: id(26), name: 'Database', via: id(1) }] }),
]);
const LANDSCAPE = (value: number | null) => report([figureFor(id(3), { parent: null, level: 0, applications: [], value }, 'K')]);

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

describe('the twelve widgets', () => {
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
      [DependencyMap as Component<never>, { id: id(1), name: 'Item 1' }],
    ];
    for (const [widget, props] of widgets) {
      const { target } = await draw(widget, props);
      const tier = target.querySelector('[data-testid="widget-tier"]');
      expect(words(tier?.textContent), String(target.querySelector('[data-widget]')?.getAttribute('data-widget'))).toBe('Your draft');
    }
    expect(drawn).toHaveLength(12);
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
    const { tr, target } = await draw(RegisterScreen as Component<never>, { workspaceId: null, instance: null });
    (target.querySelector('[aria-label="More actions"]') as HTMLButtonElement).click();
    await flush();
    buttonNamed('Reports', target)?.click();
    await flush();
    tr.sent.length = 0;
    (target.querySelector('[data-widget="report-figure"] button.figure') as HTMLButtonElement).click();
    await flush();
    const searches = tr.sentOf('register.search').map((e) => e.input as { types: string[] });
    expect(searches.some((s) => s.types.length === 1 && s.types[0] === 'application')).toBe(true);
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

  it('the landscape map prints the measure and lists five classes', async () => {
    const { target } = await draw(LandscapeMap as Component<never>, {});
    const select = target.querySelector('select') as HTMLSelectElement;
    select.value = 'application_count';
    select.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    const box = target.querySelector(`.box[data-key="${id(3)}"]`);
    expect(words(box?.querySelector('.value')?.textContent)).toMatch(/^2 · /);
    expect(target.querySelectorAll('.legend li')).toHaveLength(6);
    select.value = 'it_component_count';
    select.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    expect(words(target.querySelector(`.box[data-key="${id(3)}"] .value`)?.textContent)).toMatch(/^3 · /);
  });
});

describe('the Register screen', () => {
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

  it('an error from the register is drawn in its own words', async () => {
    const tr = transport((t) => t.on('register.search', err('RGS_NOT_CONNECTED', "This register isn't shared with a team yet.")));
    const { target } = await draw(ElementList as Component<never>, { tier: 'shared' }, tr);
    expect(words(target.textContent)).toContain("This register isn't shared with a team yet.");
  });
});
