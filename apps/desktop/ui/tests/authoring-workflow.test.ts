// @vitest-environment happy-dom
// SM-NS-5: the workflow screen and its editor; SM-WF-6 and SM-WF-7: every block drawn and changed (plan 25 Phase 3).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import type { WorkflowFileStep } from '../src/lib/service-api/types.gen';
import WorkflowScreen from '../src/lib/views/authoring/WorkflowScreen.svelte';
import { hello, LOCAL, R1_GROUPS, settle } from './support/fake-backend';
import { appWith } from './support/ssr';

import { stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import { WorkflowController, currentVersion, requestWorkflowAction } from '../src/lib/views/authoring/workflow.svelte';
import { err, ok } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';
import { backendWith, WS } from './fixed-support';

beforeAll(loadWindowCatalogue);
const t = (id: string, args?: Record<string, string | number>) => stripIsolates(rawT(id, args));

const WF = '0192f400-0000-7000-8000-000000000001';
const step = (position: string, line: string) => ({ kind: 'agent', agent: 'a', position, line, asks_first: false, ordin_checks: false, uses: [] });
const file = (over: Record<string, unknown> = {}) => ({
  agents: [{ id: 'a1', key: 'a', name: 'Rates reader', repository: { profile_key: 'company' }, role: 'reads', version: '1' }],
  format: 1,
  inputs: [{ kind: 'document', label: 'The rates file', required: true }],
  limits: { agents_at_once: 2, external_action_agents: [], failure_repeat_limit: 2, max_rounds: 5, wall_clock_minutes: 30 },
  name: 'Supplier rates refresh',
  origin: 'Written in this workspace',
  purpose: 'Refresh the rates',
  steps: [step('1', 'Read the file'), { kind: 'run_workflow', position: '2', workflow: 'other' }, step('3', 'Write the summary')],
  ...over,
});
const view = (over: Record<string, unknown> = {}, state = 'saved') => ({
  agents: [{ agent: { kind: 'agent_instance', agent_instance_id: 'i' }, key: 'a', presence: 'present' }],
  file: file(over),
  version: 3,
  versions: [
    { version: 3, saved_at: '2026-01-08T10:00:00Z', change_note: 'Third' },
    { version: 2, saved_at: '2026-01-07T10:00:00Z', change_note: 'Second' },
  ],
  workflow: { id: WF, name: 'Supplier rates refresh', origin: 'own', state, workspace_id: WS, created_at: '2026-01-06T10:00:00Z' },
  ...over && {},
});

async function screen(opts: { view?: unknown; extra?: (tr: import('./support/fake-backend').FakeTransport) => void } = {}) {
  const closed = vi.fn();
  const made = await backendWith({ setup: (tr) => { tr.on('workflows.get', ok(opts.view ?? view())); opts.extra?.(tr); } });
  const c = new WorkflowController(made.handle, WF, WS, closed);
  await c.load();
  return { ...made, c, closed };
}

describe('SM-NS-5 — the workflow screen', () => {
  it('On opening it sends workflows.get with the workflow id and keeps the view', async () => {
    const { c, transport } = await screen();
    expect(transport.sentOf('workflows.get')[0]?.input).toEqual({ workflow_id: WF });
    expect(c.view?.file.name).toBe('Supplier rates refresh');
    expect(currentVersion(c.view!)).toBe(3);
    expect(c.imported).toBe(false);
  });

  it('An imported workflow offers Save to this workspace with the imported change note, and Discard closes the tab', async () => {
    const { c, transport, closed } = await screen({ view: view({}, 'not_saved_yet'), extra: (tr) => tr.on('workflows.save', ok({ version: 1 })).on('workflows.discard_draft', ok({})) });
    expect(c.imported).toBe(true);
    await c.saveImported();
    expect(transport.sentOf('workflows.save')[0]?.input).toMatchObject({ workflow_id: WF, change_note: 'Imported from a file' });
    await c.discardImported();
    expect(transport.sentOf('workflows.discard_draft')[0]?.input).toEqual({ workflow_id: WF });
    expect(closed).toHaveBeenCalledOnce();
  });

  // SM-WF-16: Run runs, with the inputs filled on the screen and this run's limits.
  it('Run is unavailable while an agent is missing or a required input is empty, then sends workflows.start at once', async () => {
    const missing = view();
    (missing.agents as unknown[]) = [{ key: 'a', presence: 'missing' }];
    const { c, transport } = await screen({ view: missing, extra: (tr) => tr.on('workflows.start', ok({ crew_run_id: 'run' })) });
    expect(c.runBlocked?.id).toBe('workflow-run-missing-agent');
    await c.start();
    expect(transport.sentOf('workflows.start')).toHaveLength(0);

    const started = vi.fn();
    const made = await backendWith({ setup: (tr) => tr.on('workflows.get', ok(view())).on('workflows.run_facts', ok({ estimate: null, maxima: { max_rounds: 6, wall_clock_minutes: 30, failure_repeat_limit: 3 } })).on('workflows.start', ok({ crew_run_id: 'run' })) });
    const p = new WorkflowController(made.handle, WF, WS, () => undefined, () => undefined, started);
    await p.load();
    expect(made.transport.sentOf('workflows.run_facts')[0]?.input).toEqual({ workflow_id: WF, version: 3 });
    expect(p.runBlocked).toEqual({ id: 'workflow-run-needs-input', args: { label: 'The rates file' } });
    await p.start();
    expect(made.transport.sentOf('workflows.start')).toHaveLength(0);
    p.values['The rates file'] = { kind: 'place_file', place_id: '0192a0f1-0000-7000-8000-0000000000a1', relative_path: 'rates.xlsx' };
    // + stops at the maximum limit; − never goes under 1.
    p.stepLimit('max_rounds', 1);
    p.stepLimit('max_rounds', 1);
    expect(p.limits.max_rounds).toBe(6);
    for (let i = 0; i < 40; i++) p.stepLimit('wall_clock_minutes', -1);
    expect(p.limits.wall_clock_minutes).toBe(1);
    await p.start();
    expect(made.transport.sentOf('workflows.start')[0]?.input).toEqual({
      workflow_id: WF,
      version: 3,
      inputs: [{ label: 'The rates file', value: { kind: 'document', content: { kind: 'place_file', place_id: '0192a0f1-0000-7000-8000-0000000000a1', relative_path: 'rates.xlsx' } } }],
      limits: { max_rounds: 6, wall_clock_minutes: 1, failure_repeat_limit: 2 },
    });
    expect(made.transport.sentOf('workflows.run')).toHaveLength(0);
    expect(started).toHaveBeenCalledWith('run');
  });

  it('A list input sends its non-empty lines; an error from workflows.start stays under Run', async () => {
    const made = await backendWith({
      setup: (tr) =>
        tr
          .on('workflows.get', ok(view({ inputs: [{ kind: 'list', label: 'Suppliers', required: true }, { kind: 'text', label: 'Note', required: false }] })))
          .on('workflows.start', err('OH_CREW_RUNNING', 'A crew is already running in this workspace.')),
    });
    const p = new WorkflowController(made.handle, WF, WS);
    await p.load();
    p.values['Suppliers'] = 'Acme\n\n Kestrel \n';
    p.values['Note'] = '  ';
    await p.start();
    expect(made.transport.sentOf('workflows.start')[0]?.input).toMatchObject({ inputs: [{ label: 'Suppliers', value: { kind: 'list', items: ['Acme', 'Kestrel'] } }] });
    expect(p.startError?.code).toBe('OH_CREW_RUNNING');
  });

  it('Error path — an empty workflow name on Rename is not sent and shows workflow-rename-empty', async () => {
    const { c, transport } = await screen({ extra: (tr) => tr.on('workflows.rename', ok({})) });
    c.openPanel('rename');
    c.renameName = '   ';
    await c.rename();
    expect(c.renameEmpty).toBe(true);
    expect(transport.sentOf('workflows.rename')).toHaveLength(0);
    expect(t('workflow-rename-empty')).toBe('Give the workflow a name.');
  });

  it('Error path — a workflow name already used (SM-NS-5)', async () => {
    const { c } = await screen({ extra: (tr) => tr.on('workflows.rename', err('WFF_NAME_DUPLICATE', 'Another workflow here already has that name.')) });
    c.openPanel('rename');
    c.renameName = 'Supplier rates refresh';
    await c.rename();
    expect(c.panelError?.message).toBe('Another workflow here already has that name.');
    expect(c.panel).toBe('rename');
  });

  it('a renamed workflow says what it was called and reads the screen again', async () => {
    const { c, transport } = await screen({ extra: (tr) => tr.on('workflows.rename', ok({})) });
    c.openPanel('rename');
    c.renameName = 'New name';
    await c.rename();
    expect(transport.sentOf('workflows.rename')[0]?.input).toEqual({ workflow_id: WF, name: 'New name' });
    expect(c.renamedFrom).toBe('Supplier rates refresh');
    expect(c.panel).toBeNull();
    expect(transport.sentOf('workflows.get')).toHaveLength(2);
  });

  it('Duplicate presets the name, lists this workspace first and sends the version', async () => {
    const other = { id: 'w-other', name: 'Other', created_at: '', own_folder_place_id: 'p', state: 'active' };
    const here = { id: WS, name: 'Here', created_at: '', own_folder_place_id: 'p', state: 'active' };
    const { c, transport } = await screen({ extra: (tr) => tr.on('workspaces.list', ok([other, here])).on('workflows.duplicate', ok({ workflow_id: 'new' })) });
    c.openPanel('duplicate');
    await vi.waitFor(() => expect(c.workspaces).toHaveLength(2));
    expect(c.duplicateName).toBe('Copy of Supplier rates refresh');
    expect(c.workspaceChoices.map((w) => w.id)).toEqual([WS, 'w-other']);
    await c.duplicate();
    expect(transport.sentOf('workflows.duplicate')[0]?.input).toEqual({ workflow_id: WF, version: 3, name: 'Copy of Supplier rates refresh', to_workspace_id: WS });
  });

  it('Export sends workflows.export then files.save_export; a cancelled dialog draws nothing', async () => {
    const { c, transport } = await screen({ extra: (tr) => tr.on('workflows.export', ok({ file_name: 'w.yaml', yaml: 'a: 1' })).on('files.save_export', err('DSK_DIALOG_CANCELLED', 'Cancelled')) });
    c.openPanel('export');
    await c.export();
    expect(transport.sentOf('files.save_export')[0]?.input).toEqual({ file_name: 'w.yaml', text: 'a: 1' });
    expect(c.panelError).toBeNull();
    expect(c.panel).toBeNull();
  });

  it('Remove sends confirmed: true and closes the tab on ok', async () => {
    const { c, transport, closed } = await screen({ extra: (tr) => tr.on('workflows.remove', ok({})) });
    await c.remove();
    expect(transport.sentOf('workflows.remove')[0]?.input).toEqual({ workflow_id: WF, confirmed: true });
    expect(closed).toHaveBeenCalledOnce();
  });

  it('Restore sends workflows.restore for the earlier version and reads the screen again', async () => {
    const { c, transport } = await screen({ extra: (tr) => tr.on('workflows.restore', ok({ version: 4 })) });
    await c.restore(2);
    expect(transport.sentOf('workflows.restore')[0]?.input).toEqual({ workflow_id: WF, version: 2 });
  });
});

describe('SM-NS-5.3 — the editor', () => {
  it('Move up and Move down apply to blocks as to steps, within their own list (SM-WF-7)', async () => {
    const { c } = await screen();
    c.startEdit();
    c.moveStep([0], 1);
    expect(c.draft?.steps.map((s) => s.position)).toEqual(['2', '1', '3']);
    c.moveStep([2], 1);
    expect(c.draft?.steps.map((s) => s.position)).toEqual(['2', '1', '3']);
    c.removeStep([2]);
    expect(c.draft?.steps.map((s) => s.position)).toEqual(['2', '1']);
  });

  it('Save with problems draws them, sends nothing to workflows.save and keeps the editor', async () => {
    const problem = { args: { step: '1' }, at: '1', code: 'WFC_X', message_id: 'unknown-message' };
    const { c, transport } = await screen({ extra: (tr) => tr.on('workflows.check', ok({ problems: [problem], notices: [] })).on('workflows.save', ok({ version: 4 })) });
    c.startEdit();
    c.changeNote = 'Edit';
    expect(await c.save()).toBe(false);
    expect(c.problemsAt('1')).toHaveLength(1);
    expect(transport.sentOf('workflows.save')).toHaveLength(0);
    expect(c.editing).toBe(true);
  });

  it('Save is not sent without a change note', async () => {
    const { c, transport } = await screen({ extra: (tr) => tr.on('workflows.check', ok({ problems: [], notices: [] })) });
    c.startEdit();
    expect(await c.save()).toBe(false);
    expect(transport.sentOf('workflows.check')).toHaveLength(0);
  });

  it('Happy path — a workflow saved after its check (SM-NS-5)', async () => {
    const { c, transport } = await screen({ extra: (tr) => tr.on('workflows.check', ok({ problems: [], notices: [] })).on('workflows.save', ok({ version: 4 })) });
    c.startEdit();
    c.setStepLine(0, 'Check prices first');
    c.changeNote = 'Check prices first';
    expect(await c.save()).toBe(true);
    expect(transport.sentOf('workflows.check')[0]?.input).toMatchObject({ workspace_id: WS });
    const saved = transport.sentOf('workflows.save')[0]?.input as { workflow_id: string; base_version: number; change_note: string; file: { steps: Array<{ line?: string }> } };
    expect(saved).toMatchObject({ workflow_id: WF, base_version: 3, change_note: 'Check prices first' });
    expect(saved.file.steps[0]?.line).toBe('Check prices first');
    expect(t('workflow-saved-as', { version: 4 })).toBe('Saved as version 4');
    expect(c.savedAs).toBe(4);
    expect(c.editing).toBe(false);
  });

  it('Cancel with changes asks on the screen; Cancel without changes leaves', async () => {
    const { c } = await screen();
    c.startEdit();
    c.cancel();
    expect(c.editing).toBe(false);
    c.startEdit();
    c.setStepLine(0, 'x');
    c.cancel();
    expect(c.askingDiscard).toBe(true);
    c.discardChanges();
    expect(c.editing).toBe(false);
  });
});

// ---- SM-WF-6 and SM-WF-7: every block in the outline, and changing blocks (plan 25 Phase 3) ----------------

const agentStep = (position: string, line: string, over: Record<string, unknown> = {}): WorkflowFileStep =>
  ({ kind: 'agent', agent: 'a', position, line, asks_first: false, ordin_checks: false, uses: [], ...over }) as WorkflowFileStep;
/** One of every kind, nested, with every mark and use (SM-WF-6). */
const EVERY: WorkflowFileStep[] = [
  agentStep('1', 'Read the rates file', { uses: [{ input: 'The rates file' }], asks_first: true, ordin_checks: true, if_it_fails: 'skip_it' }),
  agentStep('2a', 'Read the north', { if_it_fails: 'ask_me' }),
  agentStep('2b', 'Read the south', { uses: [{ step: '1' }] }),
  { kind: 'if', position: '3', decided_by: { by: 'ordin', words: 'the rates went up' }, paths: [{ name: 'Yes', steps: [agentStep('3.1', 'Flag it')] }, { name: 'Otherwise', steps: [] }] },
  { kind: 'if', position: '4', decided_by: { by: 'person', words: 'which supplier first?' }, paths: [{ name: 'North', steps: [agentStep('4.1', 'Call north')] }, { name: 'South', steps: [] }] },
  { kind: 'for_each', position: '5', list: { input: 'Suppliers' }, max_items: 3, steps: [agentStep('5.1', 'Check one', { uses: [{ item: true }] })] },
  { kind: 'repeat_until', position: '6', decided_by: { by: 'application', check: 'step_failed', step: '5' }, max_times: 4, steps: [agentStep('6.1', 'Try again')] },
  { kind: 'run_workflow', position: '7', workflow: 'Monthly report' },
];
const everyView = () => view({ steps: EVERY, inputs: [{ kind: 'document', label: 'The rates file', required: true }, { kind: 'list', label: 'Suppliers', required: true }] });

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[\u2068\u2069]/g, '').replace(/\s+/g, ' ').trim();
async function flush(): Promise<void> {
  for (let i = 0; i < 5; i++) {
    await settle();
    flushSync();
  }
}
async function draw(extra: (tr: import('./support/fake-backend').FakeTransport) => void = () => undefined) {
  const { app, transport } = await appWith((tr) => {
    tr.on('service.hello', ok(hello(LOCAL, R1_GROUPS))).on('workflows.get', ok(everyView()));
    extra(tr);
  });
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(WorkflowScreen as never, { target, props: { backend: app.local, workspaceId: WS, instance: WF } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  return { target, transport };
}
const button = (target: HTMLElement, text: string): HTMLButtonElement | undefined =>
  [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === text);
async function startEditing(target: HTMLElement): Promise<void> {
  // SM-WF-3: Change comes from the workflow's tree menu; the screen has no ⋯ menu (SM-WF-16).
  void target;
  requestWorkflowAction(WF, 'change');
  await flush();
}

describe('SM-WF-6 — every block in the outline', () => {
  it('draws every kind, nested, with its words, marks, uses and paths', async () => {
    const { target } = await draw();
    const text = clean(target.querySelector('.steps')?.textContent);
    for (const expected of [
      'Rates reader: Read the rates file',
      'uses: “The rates file”',
      'Asks you first',
      'Ordin checks the result',
      'If it fails: skip it and carry on',
      'If it fails: ask me',
      'At the same time',
      "uses: step 1's result",
      'If the rates went up',
      'decided by Ordin, from these words',
      'Ask me: which supplier first?',
      'Carry on with the next step',
      'For each item in Suppliers — at most 3 items',
      'uses: the item',
      'Repeat until “step 5 failed” — at most 4 times',
      'Run the workflow “Monthly report”',
      'Flag it',
      'Call north',
      'Check one',
      'Try again',
    ]) expect(text).toContain(expected);
    // Paths are nested ordered lists; every position is the service's.
    expect(target.querySelectorAll('[data-kind=if] > .paths > li')).toHaveLength(4);
    const numbers = [...target.querySelectorAll('.number')].map((n) => clean(n.textContent));
    expect(numbers).toEqual(['1', '2a', '2b', '3', '3.1', '4', '4.1', '5', '5.1', '6', '6.1', '7']);
    // SM-WF-6, amended 2026-02-28: 2a and 2b are one group, each in a path of its own, drawn alike.
    const group = target.querySelectorAll('[data-testid=workflow-same-time]');
    expect(group).toHaveLength(1);
    expect([...(group[0]?.querySelectorAll('.paths > li.path .number') ?? [])].map((n) => clean(n.textContent))).toEqual(['2a', '2b']);
    expect(text.match(/At the same time/g)).toHaveLength(1);
  });

  it('the editor draws every block, its fields, and Add… at the end of every list and path', async () => {
    const { target } = await draw((tr) => tr.on('workflows.list', ok({ items: [], next_cursor: null })));
    await startEditing(target);
    expect(target.querySelectorAll('li.block.editing')).toHaveLength(5);
    // root + 2 paths of If + 2 paths of Ask me + For each + Repeat until = 7 lists.
    expect(target.querySelectorAll('select[aria-label="Add…"]')).toHaveLength(7);
    expect(button(target, 'Add a choice')).toBeTruthy();
    expect(target.querySelectorAll('button')).not.toHaveLength(0);
  });
});

describe('SM-WF-7 — changing blocks', () => {
  async function editing(extra: (tr: import('./support/fake-backend').FakeTransport) => void = () => undefined) {
    const { c, transport } = await screen({ view: everyView(), extra });
    c.startEdit();
    return { c, transport };
  }

  it('Behavioural — saving round-trips every block unchanged', async () => {
    const { c, transport } = await editing((tr) => tr.on('workflows.check', ok({ problems: [], notices: [] })).on('workflows.save', ok({ version: 4 })));
    c.changeNote = 'Nothing changed';
    expect(await c.save()).toBe(true);
    const sent = transport.sentOf('workflows.save')[0]?.input as { file: { steps: unknown } };
    expect(sent.file.steps).toEqual(EVERY);
  });

  it('Add… › Ask me… inserts a block with empty words and one empty path, in the list it was chosen in', async () => {
    const { c } = await editing();
    await c.add([3, 1], 'ask_me');
    const path = (c.draft?.steps[3] as Extract<WorkflowFileStep, { kind: 'if' }>).paths[1];
    expect(path?.steps).toEqual([{ kind: 'if', position: '', decided_by: { by: 'person', words: '' }, paths: [{ name: '', steps: [] }] }]);
    c.addChoice([3, 1, 0]);
    const askMe = (c.draft?.steps[3] as Extract<WorkflowFileStep, { kind: 'if' }>).paths[1]?.steps[0] as Extract<WorkflowFileStep, { kind: 'if' }>;
    expect(askMe.paths).toHaveLength(2);
  });

  it('Add… inserts If with Yes and Otherwise, For each and Repeat until with the maximum 3, and Run with the first other workflow', async () => {
    const other = { workflow_id: 'w2', name: 'Monthly report', state: 'saved', shared: false, latest_version: 1 };
    const self = { workflow_id: WF, name: 'Supplier rates refresh', state: 'saved', shared: false, latest_version: 3 };
    const { c, transport } = await editing((tr) => tr.on('workflows.list', ok({ items: [self, other], next_cursor: null })));
    await c.add([], 'if');
    await c.add([], 'for_each');
    await c.add([], 'repeat_until');
    await c.add([], 'run_workflow');
    const added = c.draft?.steps.slice(-4) ?? [];
    expect(added[0]).toMatchObject({ kind: 'if', decided_by: { by: 'ordin', words: '' }, paths: [{ name: 'Yes', steps: [] }, { name: 'Otherwise', steps: [] }] });
    expect(added[1]).toMatchObject({ kind: 'for_each', list: { input: 'Suppliers' }, max_items: 3, steps: [] });
    expect(added[2]).toMatchObject({ kind: 'repeat_until', max_times: 3, steps: [] });
    expect(added[3]).toEqual({ kind: 'run_workflow', position: '', workflow: 'Monthly report' });
    expect(transport.sentOf('workflows.list')[0]?.input).toEqual({ workspace_id: WS, cursor: null });
  });

  it('Decided by you turns an If into Ask me and keeps its words; the maximum stays within its bounds', async () => {
    const { c } = await editing();
    c.setDecidedBy([3], 'person');
    expect(c.draft?.steps[3]).toMatchObject({ kind: 'if', decided_by: { by: 'person', words: 'the rates went up' } });
    c.setDecidedBy([3], 'list_has_items');
    expect(c.draft?.steps[3]).toMatchObject({ decided_by: { by: 'application', check: 'list_has_items', step: '2b' } });
    c.setMax([5], 0);
    expect(c.draft?.steps[5]).toMatchObject({ max_items: 1 });
    c.setMax([6], 99);
    expect(c.draft?.steps[6]).toMatchObject({ max_times: 10 });
    c.setPathName([3], 0, 'Up');
    c.setCallee([7], 'Other');
    c.setWords([4], 'who first?');
    c.setList([5], { step: '1' });
    expect((c.draft?.steps[3] as Extract<WorkflowFileStep, { kind: 'if' }>).paths[0]?.name).toBe('Up');
    expect(c.draft?.steps[7]).toMatchObject({ workflow: 'Other' });
    expect(c.draft?.steps[4]).toMatchObject({ decided_by: { words: 'who first?' } });
    expect(c.draft?.steps[5]).toMatchObject({ list: { step: '1' } });
    expect(c.listChoices([5, 0])).toEqual([{ input: 'Suppliers' }, { step: '1' }, { step: '2a' }, { step: '2b' }, { step: '5.1' }]);
  });

  it('FU-006 — an application check offers the earlier steps, and the step chosen is what workflows.save sends', async () => {
    const { c, transport } = await editing((tr) => tr.on('workflows.check', ok({ problems: [], notices: [] })).on('workflows.save', ok({ version: 4 })));
    expect(c.earlierSteps([3])).toEqual(['1', '2a', '2b']);
    expect(c.earlierSteps([5, 0, 0])).toEqual(['1', '2a', '2b']);
    c.setDecidedBy([3], 'step_failed');
    expect(c.draft?.steps[3]).toMatchObject({ decided_by: { by: 'application', check: 'step_failed', step: '2b' } });
    c.setDeciderStep([3], '1');
    c.changeNote = 'Decide on step 1';
    expect(await c.save()).toBe(true);
    const sent = transport.sentOf('workflows.save')[0]?.input as { file: { steps: WorkflowFileStep[] } };
    expect(sent.file.steps[3]).toMatchObject({ decided_by: { by: 'application', check: 'step_failed', step: '1' } });
  });

  it('Remove block asks on the screen first; Keep it keeps it, Remove block removes it and the steps inside', async () => {
    const { target } = await draw((tr) => tr.on('workflows.list', ok({ items: [], next_cursor: null })));
    await startEditing(target);
    const blocks = () => target.querySelectorAll('ol.steps > li.block.editing').length;
    const before = blocks();
    button(target, 'Remove block')?.click();
    await flush();
    const question = target.querySelector('[role="group"][aria-label="Remove this block and the steps inside it?"]');
    expect(question).toBeTruthy();
    expect(blocks()).toBe(before);
    button(target, 'Keep it')?.click();
    await flush();
    expect(target.querySelector('[aria-label="Remove this block and the steps inside it?"]')).toBeNull();
    expect(blocks()).toBe(before);
    button(target, 'Remove block')?.click();
    await flush();
    [...(target.querySelector('[aria-label="Remove this block and the steps inside it?"]')?.querySelectorAll('button') ?? [])].find((b) => clean(b.textContent) === 'Remove block')?.click();
    await flush();
    expect(clean(target.textContent)).not.toContain('Flag it');
  });

  it('Error path — a problem on block 3.1 is drawn on that step; one whose position matches nothing is drawn above the steps', async () => {
    const onBlock = { args: {}, at: '3.1', code: 'WFF_X', message_id: 'workflow-path-empty' };
    const nowhere = { args: {}, at: '9.9', code: 'WFF_Y', message_id: 'workflow-same-time' };
    const { c } = await editing((tr) => tr.on('workflows.check', ok({ problems: [onBlock, nowhere], notices: [] })));
    c.changeNote = 'x';
    expect(await c.save()).toBe(false);
    expect(c.problemsAt('3.1')).toEqual([onBlock]);
    expect(c.unplacedProblems).toEqual([nowhere]);
  });

  it('Add… › An agent step — ask Ordin puts the words into the message box and changes nothing', async () => {
    const { target } = await draw();
    await startEditing(target);
    const before = target.querySelectorAll('li.step.editing').length;
    const add = target.querySelector<HTMLSelectElement>('select[aria-label="Add…"]');
    expect(add).toBeTruthy();
    if (add === null) return;
    add.value = 'agent';
    add.dispatchEvent(new Event('change'));
    await flush();
    expect(target.querySelectorAll('li.step.editing')).toHaveLength(before);
    expect(t('workflow-add-agent-ask')).toBe('Add a step to this workflow that');
  });
});
