// @vitest-environment happy-dom
// Show as diagram (ScreensModule.md SM-WF-8, SM-WF-9, the diagram half of SM-WF-14; plan 25 Phase 2). The
// user's report: the workflow screen drew no diagram, as the UI prototype does.
import { requestWorkflowAction } from '../src/lib/views/authoring/workflow.svelte';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import type { WorkflowFileStep } from '../src/lib/service-api/types.gen';
import WorkflowScreen from '../src/lib/views/authoring/WorkflowScreen.svelte';
import { cut, DIAGRAM_KINDS, layoutDiagram, SHAPE_HEIGHT, SHAPE_WIDTH } from '../src/lib/views/authoring/workflow-diagram';
import { hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = '0192f0a1-7c3e-7b2a-9d41-5e6f7a8b9c0d';
const WF = '0192f400-0000-7000-8000-000000000001';
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();

const agent = (position: string, line: string, asks_first = false): WorkflowFileStep =>
  ({ kind: 'agent', agent: 'a', position, line, asks_first, ordin_checks: false, uses: [] }) as WorkflowFileStep;
/** One of each of the seven kinds, with an empty path drawn as "carry on". */
const SEVEN: WorkflowFileStep[] = [
  agent('1', 'Read the rates file'),
  agent('2', 'Send the summary to the supplier', true),
  { kind: 'if', position: '3', decided_by: { by: 'ordin', words: 'the rates went up' }, paths: [{ name: 'Yes', steps: [agent('3.1', 'Flag it')] }, { name: 'Otherwise', steps: [] }] },
  { kind: 'if', position: '4', decided_by: { by: 'person', words: 'which supplier first?' }, paths: [{ name: 'North', steps: [] }, { name: 'South', steps: [] }] },
  { kind: 'for_each', position: '5', list: { input: 'Suppliers' }, max_items: 3, steps: [agent('5.1', 'Check one supplier')] },
  { kind: 'repeat_until', position: '6', decided_by: { by: 'application', check: 'list_has_items', step: '5' }, max_times: 3, steps: [agent('6.1', 'Try again')] },
  { kind: 'run_workflow', position: '7', workflow: 'Monthly report' },
];
const view = (steps: WorkflowFileStep[] = SEVEN) => ({
  agents: [{ agent: { kind: 'agent_instance', agent_instance_id: 'i' }, key: 'a', presence: 'present' }],
  file: {
    agents: [{ id: 'a1', key: 'a', name: 'Rates reader', repository: { profile_key: 'company' }, role: 'reads', version: '1' }],
    format: 1,
    inputs: [{ kind: 'list', label: 'Suppliers', required: true }],
    limits: { agents_at_once: 2, external_action_agents: [], failure_repeat_limit: 2, max_rounds: 5, wall_clock_minutes: 30 },
    name: 'Supplier rates refresh',
    origin: 'Written in this workspace',
    purpose: 'Refresh the rates',
    steps,
  },
  version: 1,
  versions: [{ version: 1, saved_at: '2026-01-08T10:00:00Z', change_note: 'First' }],
  workflow: { id: WF, name: 'Supplier rates refresh', origin: 'own', state: 'saved', workspace_id: WS, created_at: '2026-01-06T10:00:00Z' },
});

async function flush(): Promise<void> {
  for (let i = 0; i < 5; i++) {
    await settle();
    flushSync();
  }
}

async function draw(steps: WorkflowFileStep[] = SEVEN) {
  const { app, transport } = await appWith((t) => t.on('service.hello', ok(hello(LOCAL, R1_GROUPS))).on('workflows.get', ok(view(steps))));
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(WorkflowScreen as never, { target, props: { backend: app.local, workspaceId: WS, instance: WF } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  return { target, transport };
}

const toggle = (target: HTMLElement): HTMLButtonElement | undefined =>
  [...target.querySelectorAll<HTMLButtonElement>('button[aria-pressed]')].find((b) => /Show as (diagram|a list)/.test(clean(b.textContent)));
async function press(button: HTMLElement | undefined | null): Promise<void> {
  expect(button).toBeTruthy();
  button?.click();
  await flush();
}

describe('Show as diagram (SM-WF-8)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WF-8
  it('Happy path — pressing Show as diagram draws one svg named after the workflow, and Show as a list restores the list', async () => {
    const { target } = await draw();
    const button = toggle(target);
    expect(clean(button?.textContent)).toBe('Show as diagram');
    expect(button?.getAttribute('aria-pressed')).toBe('false');
    expect(target.querySelector('svg[role=img]')).toBeNull();

    await press(button);
    const svgs = target.querySelectorAll('svg[role=img]');
    expect(svgs).toHaveLength(1);
    expect(clean(svgs[0]?.getAttribute('aria-label'))).toBe('Diagram of the workflow Supplier rates refresh');
    expect(clean(toggle(target)?.textContent)).toBe('Show as a list');
    expect(toggle(target)?.getAttribute('aria-pressed')).toBe('true');
    expect(clean(target.textContent)).toContain('For reading. The numbered list is the same workflow; change it there.');

    await press(toggle(target));
    expect(target.querySelector('svg[role=img]')).toBeNull();
    expect(target.querySelector('.visually-hidden ol.steps')).toBeNull();
  });

  it('The list stays in the page for screen readers while the diagram shows', async () => {
    const { target } = await draw();
    await press(toggle(target));
    const hidden = target.querySelector('.visually-hidden ol.steps');
    expect(hidden).not.toBeNull();
    expect(clean(hidden?.textContent)).toContain('Read the rates file');
  });

  it('The toggle is hidden while changing, and the editor shows the list', async () => {
    const { target } = await draw();
    await press(toggle(target));
    // SM-WF-3: Change comes from the workflow's tree menu (SM-WF-16: no ⋯ menu on the screen).
    requestWorkflowAction(WF, 'change');
    await flush();
    expect(toggle(target)).toBeUndefined();
    expect(target.querySelector('svg[role=img]')).toBeNull();
    await press([...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.getAttribute('aria-label') === 'Cancel'));
    expect(clean(toggle(target)?.textContent)).toBe('Show as diagram');
  });
});

describe('Drawing the diagram (SM-WF-9)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WF-9
  it('Each of the seven kinds is drawn with its own shape class, and an empty path reads carry on', async () => {
    const { target } = await draw();
    await press(toggle(target));
    const kinds = new Set([...target.querySelectorAll('svg g.shape')].map((g) => g.getAttribute('data-kind')));
    expect([...kinds].sort()).toEqual([...DIAGRAM_KINDS].sort());
    for (const kind of DIAGRAM_KINDS) expect(target.querySelector(`svg g.shape.kind-${kind}`)).not.toBeNull();
    expect(target.querySelector('g.kind-if polygon')).not.toBeNull();
    expect(target.querySelector('g.kind-me polygon')).not.toBeNull();
    expect(target.querySelector('g.kind-ask .flag')).not.toBeNull();
    expect(target.querySelector('g.kind-call rect.inner')).not.toBeNull();
    expect([...target.querySelectorAll('svg .pill text')].map((p) => clean(p.textContent))).toEqual(['Yes', 'Otherwise', 'North', 'South']);
    expect([...target.querySelectorAll('svg .carry-on')].map((p) => clean(p.textContent))).toEqual(['carry on', 'carry on', 'carry on']);
    expect(target.querySelectorAll('svg [onclick], svg button, svg a')).toHaveLength(0);
  });

  it('The key names the seven shapes', async () => {
    const { target } = await draw();
    await press(toggle(target));
    const key = target.querySelector('ul[aria-label="Key to the diagram"]');
    expect([...(key?.querySelectorAll('li') ?? [])].map((li) => clean(li.textContent))).toEqual([
      'Agent step', 'Asks you first', 'If — decided by the application or Ordin', 'Ask me — your answer decides', 'For each', 'Repeat until', 'Run another workflow',
    ]);
  });

  it('Shapes are 210 × 40 with 22 px between rows, and text is cut to 34 characters with …', () => {
    const long = 'x'.repeat(60);
    const layout = layoutDiagram([agent('1', long), agent('2', 'b')], (s) => (s.kind === 'agent' ? s.line : ''));
    const [first, second] = layout.shapes;
    expect([first?.width, first?.height]).toEqual([SHAPE_WIDTH, SHAPE_HEIGHT]);
    expect((second?.y ?? 0) - ((first?.y ?? 0) + SHAPE_HEIGHT)).toBe(22);
    expect(first?.text).toBe(`${'x'.repeat(33)}…`);
    expect([...(first?.text ?? '')]).toHaveLength(34);
    expect(cut('short')).toBe('short');
  });

  it('Paths are side by side and the diagram grows to fit them', () => {
    const wide: WorkflowFileStep = { kind: 'if', position: '1', decided_by: { by: 'ordin', words: 'w' }, paths: [{ name: 'A', steps: [agent('1.1', 'a')] }, { name: 'B', steps: [agent('1.2', 'b')] }, { name: 'C', steps: [] }] };
    const layout = layoutDiagram([wide], () => 'w');
    const inner = layout.shapes.filter((s) => s.kind === 'agent');
    expect(inner[0]?.y).toBe(inner[1]?.y);
    expect((inner[1]?.x ?? 0) - (inner[0]?.x ?? 0)).toBeGreaterThanOrEqual(SHAPE_WIDTH);
    expect(layout.width).toBeGreaterThanOrEqual(3 * SHAPE_WIDTH);
  });

  // SM-WF-9, amended 2026-02-28: the smoke test's New design review (1, 2a, 2b) read as a straight line.
  it('Steps that run at the same time (2a, 2b) share a row, split from the row above and join below', () => {
    const layout = layoutDiagram([agent('1', 'summary'), agent('2a', 'check'), agent('2b', 'threats'), agent('3', 'report')], (s) => s.position);
    const at = (p: string) => layout.shapes.find((s) => s.full === p);
    expect(at('2a')?.y).toBe(at('2b')?.y);
    expect((at('2b')?.x ?? 0) - (at('2a')?.x ?? 0)).toBeGreaterThanOrEqual(SHAPE_WIDTH);
    expect(at('2a')?.y).toBeGreaterThan(at('1')?.y ?? 0);
    expect(at('3')?.y).toBeGreaterThan(at('2a')?.y ?? 0);
    expect(layout.width).toBeGreaterThanOrEqual(2 * SHAPE_WIDTH);
    // One arrow into each same-time step, one into step 3: three arrows, none into the second of a row.
    const arrowsTo = (p: string) => layout.lines.filter((l) => l.arrow && l.y2 === at(p)?.y && l.x2 === (at(p)?.x ?? 0) + SHAPE_WIDTH / 2);
    expect(arrowsTo('2a')).toHaveLength(1);
    expect(arrowsTo('2b')).toHaveLength(1);
    expect(arrowsTo('3')).toHaveLength(1);
  });

  // SM-WF-6, amended 2026-02-28: the list shows same-time steps as a branch, as an If's paths are shown.
  it('In the list, steps at the same time form one group, each in its own path, none set apart', async () => {
    const uses = (step: WorkflowFileStep, input: string): WorkflowFileStep => ({ ...step, uses: [{ input }] }) as WorkflowFileStep;
    const { target } = await draw([agent('1', 'summary'), uses(agent('2a', 'check'), 'Design'), uses(agent('2b', 'threats'), 'Design'), agent('3', 'report')]);
    const top = [...target.querySelectorAll<HTMLElement>('.steps')][0];
    const items = [...(top?.children ?? [])];
    expect(items).toHaveLength(3);
    const group = items[1] as HTMLElement;
    expect(group.dataset.testid).toBe('workflow-same-time');
    expect(clean(group.querySelector(':scope > .secondary')?.textContent)).toBe('At the same time');
    const paths = [...group.querySelectorAll(':scope > .paths > li.path')];
    expect(paths.map((p) => clean(p.querySelector('.number')?.textContent))).toEqual(['2a', '2b']);
    expect(paths.map((p) => clean(p.querySelector('.secondary')?.textContent))).toEqual(['uses: “Design”', 'uses: “Design”']);
  });

  it('Positions with letters but different numbers are not grouped in the list', async () => {
    const { target } = await draw([agent('2a', 'a'), agent('3a', 'b')]);
    expect(target.querySelector('[data-testid=workflow-same-time]')).toBeNull();
  });

  it('Positions with letters but different numbers stay on their own rows', () => {
    const layout = layoutDiagram([agent('2a', 'a'), agent('3a', 'b')], (s) => s.position);
    const [first, second] = layout.shapes;
    expect(second?.y).toBeGreaterThan(first?.y ?? 0);
  });
});

describe('Performance (SM-WF-14, the diagram half)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WF-14
  it('The layout of a 50-item workflow takes under 100 ms', () => {
    const steps: WorkflowFileStep[] = [];
    for (let i = 0; i < 10; i++) {
      steps.push(agent(`${i}`, `step ${i}`));
      steps.push(agent(`${i}b`, `second step ${i}`, true));
      steps.push({ kind: 'for_each', position: `${i}e`, list: { input: 'L' }, max_items: 3, steps: [agent(`${i}.1`, 'inner')] });
      steps.push({ kind: 'if', position: `${i}i`, decided_by: { by: 'ordin', words: 'w' }, paths: [{ name: 'Yes', steps: [] }, { name: 'No', steps: [] }] });
    }
    const start = performance.now();
    const layout = layoutDiagram(steps, () => 'words');
    expect(performance.now() - start).toBeLessThan(100);
    expect(layout.shapes).toHaveLength(50);
  });

  it('No diagram is laid out while the list shows', async () => {
    const { target } = await draw();
    expect(target.querySelector('[data-testid=workflow-diagram]')).toBeNull();
  });
});

describe('Colour tokens of the diagram, both themes (SM-WF-9)', () => {
  const CSS = readFileSync(join(__dirname, '..', 'src/styles/tokens.css'), 'utf8');
  const block = (selector: string): Map<string, string> => {
    const at = CSS.indexOf(`${selector} {`);
    const body = CSS.slice(CSS.indexOf('{', at) + 1, CSS.indexOf('}', at)).replace(/\/\*[\s\S]*?\*\//g, '');
    return new Map(body.split(';').filter((l) => l.includes(':')).map((l) => [l.slice(0, l.indexOf(':')).trim(), l.slice(l.indexOf(':') + 1).trim()] as [string, string]));
  };
  const LIGHT = block(':root');
  const DARK = block(":root[data-theme='dark']");
  const resolve = (name: string, theme: 'light' | 'dark'): string => {
    let value = (theme === 'dark' && DARK.has(name) ? DARK.get(name) : LIGHT.get(name)) ?? '';
    for (let guard = 0; guard < 10 && value.includes('var('); guard++) {
      value = value.replace(/var\((--[a-z0-9-]+)(?:,\s*((?:[^()]|\([^()]*\))*))?\)/i, (_, p: string, fb?: string) =>
        (theme === 'dark' && DARK.has(p) ? DARK.get(p) : LIGHT.get(p)) ?? fb ?? '');
    }
    return value.trim();
  };
  const lum = (hex: string): number => {
    const [r, g, b] = [1, 3, 5].map((i) => {
      const c = parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * (r ?? 0) + 0.7152 * (g ?? 0) + 0.0722 * (b ?? 0);
  };
  const ratio = (a: string, b: string): number => {
    const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
    return ((hi ?? 0) + 0.05) / ((lo ?? 0) + 0.05);
  };
  const KINDS = [...DIAGRAM_KINDS, 'path'];

  it.each(KINDS)('--wf-%s is defined and resolves to a colour in both themes', (kind) => {
    for (const theme of ['light', 'dark'] as const) expect(resolve(`--wf-${kind}`, theme)).toMatch(/^#[0-9a-fA-F]{6}$/);
  });
  it.each(KINDS)('the text on a %s shape passes 4.5:1 in both themes', (kind) => {
    for (const theme of ['light', 'dark'] as const) {
      expect(ratio(resolve('--color-diagram-ink', theme), resolve(`--color-diagram-${kind}-fill`, theme))).toBeGreaterThanOrEqual(4.5);
    }
  });
  it.each(KINDS)('the outline --wf-%s stands out from the page at 3:1 in both themes', (kind) => {
    for (const theme of ['light', 'dark'] as const) expect(ratio(resolve(`--wf-${kind}`, theme), resolve('--color-surface', theme))).toBeGreaterThanOrEqual(3);
  });
  it('the muted carry on beside the shapes passes 4.5:1 in both themes', () => {
    for (const theme of ['light', 'dark'] as const) expect(ratio(resolve('--color-text-muted', theme), resolve('--color-surface', theme))).toBeGreaterThanOrEqual(4.5);
  });
});
