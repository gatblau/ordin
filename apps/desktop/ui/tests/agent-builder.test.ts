// @vitest-environment happy-dom
// Talking to the agent builder (SM-AB-1 to SM-AB-3) and a builder run's screen (SM-AB-5, SM-AB-6).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import ConversationPanel from '../src/lib/shell/ConversationPanel.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import { BuilderRunModel, mainAction, stopMessage } from '../src/lib/views/authoring/builder-run.svelte';
import { err, event, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';
import { backendWith } from './fixed-support';

beforeAll(loadWindowCatalogue);
const t = (id: string, args?: Record<string, string | number>) => stripIsolates(rawT(id, args));

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = uid('ws');
const RUN = uid('run-1');
const text = (el: Element | null): string => (el?.textContent ?? '').replace(/[⁨⁩]/g, '').trim();

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

async function draw(held: string | null = null) {
  const { app, transport } = await appWith((tr) =>
    tr
      .on('ordin.list_conversations', ok({ items: [], next_cursor: null }))
      .on('ordin.return_to_ordin', ok({}))
      .on('ordin.held_conversation', ok(held === null ? {} : { agent_name: held })),
  );
  app.shell.openWorkspaceTab(LOCAL, WS);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(ConversationPanel as never, { target, props: {} as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await settle(30);
  let n = 0;
  return { target, transport, seq: () => ++n };
}

describe('Talking to an agent (SM-AB-1 to SM-AB-3)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AB-2
  // spec: ordin-desktop/components/ScreensModule#SM-AB-3
  it('the held bar comes with the agent, Back to Ordin returns, and the bar goes on the next event', async () => {
    const { target, transport, seq } = await draw();
    expect(target.querySelector('.held-bar')).toBeNull();
    transport.emit(event(LOCAL, seq(), { kind: 'conversation_held_changed', workspace_id: WS, agent_name: 'Agent builder' } as never));
    await flush();
    expect(text(target.querySelector('.held-bar span'))).toBe('Talking to Agent builder');
    expect(target.querySelector('textarea')?.getAttribute('placeholder')?.replace(/[⁨⁩]/g, '')).toBe('Answer Agent builder…');
    (target.querySelector('.held-bar button') as HTMLButtonElement).click();
    await flush();
    expect(transport.sentOf('ordin.return_to_ordin')[0]?.input).toEqual({ workspace_id: WS });
    transport.emit(event(LOCAL, seq(), { kind: 'conversation_held_changed', workspace_id: WS } as never));
    await flush();
    expect(target.querySelector('.held-bar')).toBeNull();
    expect(target.querySelector('textarea')?.getAttribute('placeholder')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-7
  // spec: ordin-desktop/components/ServiceApi#SVC-AB-5
  it('the held bar shows after a reload, read from ordin.held_conversation, before any event', async () => {
    const { target, transport } = await draw('Agent builder');
    await flush();
    expect(transport.sentOf('ordin.held_conversation')[0]?.input).toEqual({ workspace_id: WS });
    expect(text(target.querySelector('.held-bar span'))).toBe('Talking to Agent builder');
  });

  it('nothing held after a reload draws no bar', async () => {
    const { target, transport } = await draw();
    await flush();
    expect(transport.sentOf('ordin.held_conversation')).toHaveLength(1);
    expect(target.querySelector('.held-bar')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-1
  it("an agent's message shows the agent's name above it", async () => {
    const { target, transport, seq } = await draw();
    transport.emit(event(LOCAL, seq(), { kind: 'conversation_held_changed', workspace_id: WS, agent_name: 'Agent builder' } as never));
    transport.emit(
      event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('b-1'), block: { kind: 'message', text: 'What is the role called?', attachments: [] }, author: 'agent' } as never),
    );
    await flush();
    expect(text(target.querySelector('.speaker'))).toBe('Agent builder');
  });
});

const view = (over: Record<string, unknown> = {}) =>
  ({
    id: RUN,
    operation: 'build',
    status: 'stopped',
    stop_reason: 'round_cap',
    round: 3,
    round_cap: 3,
    verdicts: [
      { part: 'agent', criterion: 'voice', pass: false, feedback: 'Too formal.' },
      { part: 'agent', criterion: 'scope', pass: true, feedback: '' },
    ],
    open_failures: [{ part: 'agent', criterion: 'voice', pass: false, feedback: 'Too formal.' }],
    waivers: [],
    proposals: [],
    report: '# Run report',
    ...over,
  }) as never;

describe('A builder run (SM-AB-5, SM-AB-6)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AB-5
  it('reads the run, and waives a failing check only after the confirmation', async () => {
    const { handle, transport } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) => tr.on('authoring.builder_run', ok(view())).on('authoring.waive', ok(view({ status: 'passed', stop_reason: null }))),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    expect(transport.sentOf('authoring.builder_run')[0]?.input).toBe(RUN);
    expect(t('builder-run-round', { round: 3, cap: 3 })).toBe('Round 3 of 3');
    expect(t(stopMessage('round_cap'))).toBe('Every round is used and some checks still fail.');
    expect(mainAction(c.view!)).toBe('report');
    await c.waive();
    expect(transport.sentOf('authoring.waive')).toHaveLength(0);
    c.askWaive({ part: 'agent', criterion: 'voice', pass: false, feedback: 'Too formal.' });
    await c.waive();
    expect(transport.sentOf('authoring.waive')[0]?.input).toEqual({ run: RUN, part: 'agent', criterion: 'voice' });
    expect(c.view!.status).toBe('passed');
    expect(c.asking).toBeNull();
    expect(t('builder-waive-title')).toBe('Waive this check?');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-6
  it('applies only the ticked entries of a proposal', async () => {
    const proposals = [
      { entry: 1, feedback: 'Shorter answers', part: 'voice' },
      { entry: 2, feedback: 'Add a check', part: 'rules' },
      { entry: 3, feedback: 'Use the old system', reason: 'It is gone' },
    ];
    const { handle, transport } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) => tr.on('authoring.builder_run', ok(view({ operation: 'improve', status: 'passed', stop_reason: null, proposals }))).on('authoring.accept_proposal', ok(view())),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    expect(mainAction(c.view!)).toBe('apply');
    c.toggle(2);
    c.toggle(1);
    c.toggle(2);
    c.toggle(2);
    await c.applyTicked();
    expect(transport.sentOf('authoring.accept_proposal')[0]?.input).toEqual({ run: RUN, entries: [1, 2] });
    expect(c.ticked.size).toBe(0);
  });
});

describe('A passed run is added to My agents (SM-AB-11)', () => {
  const passed = (over: Record<string, unknown> = {}) => view({ status: 'passed', stop_reason: null, open_failures: [], ...over });
  const AGENT = uid('part-1');
  const INSTANCE = uid('inst-1');
  const library = ok({ from: 'My agents', offered: true, state_label: 'current', summary: '', part: { id: AGENT, name: 'Deep Research', identifier: 'urn:ordin:local:workspaces:deep-research' } });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-11
  it('a passed build or fix has Add to my agents as its main action; anything else does not', () => {
    expect(mainAction(passed())).toBe('add');
    expect(mainAction(passed({ operation: 'fix' }))).toBe('add');
    expect(mainAction(passed({ operation: 'review' }))).toBe('report');
    expect(mainAction(view({ status: 'drafting', stop_reason: null }))).toBe('report');
    expect(t('builder-add-to-my-agents')).toBe('Add to my agents');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-11
  it('adds the run, and says the agent is in My agents and in the workspace', async () => {
    const { handle, transport } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) =>
        tr
          .on('authoring.builder_run', ok(passed()))
          .on('authoring.add_to_my_agents', ok({ agent: AGENT, instance: INSTANCE }))
          .on('catalogue.part', library),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    await c.addToMyAgents(WS);
    expect(transport.sentOf('authoring.add_to_my_agents')[0]?.input).toEqual({ workspace_id: WS, run_id: RUN });
    expect(c.added).toEqual({ name: 'Deep Research', identifier: 'urn:ordin:local:workspaces:deep-research', instance: INSTANCE });
    expect(c.adding).toBe(false);
    expect(t('builder-added', { agent: 'Deep Research' })).toBe('Deep Research is in My agents and in this workspace.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-11
  it('an add the person finishes on the agent\'s page says so', async () => {
    const { handle } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) => tr.on('authoring.builder_run', ok(passed())).on('authoring.add_to_my_agents', ok({ agent: AGENT })).on('catalogue.part', library),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    await c.addToMyAgents(WS);
    expect(c.added?.instance).toBeNull();
    expect(t('builder-added-finish', { agent: 'Deep Research' })).toBe('Deep Research is in My agents. Finish adding it on its page.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-11
  it('a refusal is kept for the line under the button and nothing is added', async () => {
    const { handle, transport } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) =>
        tr
          .on('authoring.builder_run', ok(passed()))
          .on('authoring.add_to_my_agents', err('AUTHR_RUN_NOT_SETTLED', 'Not finished.')),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    await c.addToMyAgents(WS);
    expect(c.added).toBeNull();
    expect(c.addError?.code).toBe('AUTHR_RUN_NOT_SETTLED');
    expect(transport.sentOf('catalogue.part')).toHaveLength(0);
  });
});

describe('Only the newest passed run offers Add to my agents (SM-AB-16)', () => {
  const passed = (over: Record<string, unknown> = {}) => view({ status: 'passed', stop_reason: null, open_failures: [], ...over });
  const DESC = uid('desc-1');
  const NEWER_RUN = uid('run-2');
  const summary = (id: string, updated_at: string) => ({ id, description: DESC, operation: id === RUN ? 'build' : 'fix', status: 'passed', round: 1, updated_at });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-16
  it('an older passed run reads the report as its main action and names the newer run', async () => {
    const { handle, transport } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) =>
        tr
          .on('authoring.builder_run', ok(passed()))
          .on('authoring.builder_runs', ok([summary(RUN, '2026-12-16T09:00:00Z'), summary(NEWER_RUN, '2026-12-17T09:00:00Z')])),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    await c.readNewer(WS);
    expect(transport.sentOf('authoring.builder_runs')[0]?.input).toEqual(WS);
    expect(c.newer?.id).toBe(NEWER_RUN);
    expect(mainAction(c.view!, c.newer)).toBe('report');
    expect(t('builder-run-newer', { run: NEWER_RUN.slice(0, 8) })).toBe(`A newer run, ${NEWER_RUN.slice(0, 8)}, has passed. Add the agent from that run.`);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-16
  it('the newest passed run keeps Add to my agents', async () => {
    const { handle } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) =>
        tr
          .on('authoring.builder_run', ok(passed()))
          .on('authoring.builder_runs', ok([summary(RUN, '2026-12-17T09:00:00Z'), summary(NEWER_RUN, '2026-12-16T09:00:00Z')])),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    await c.readNewer(WS);
    expect(c.newer).toBeNull();
    expect(mainAction(c.view!, c.newer)).toBe('add');
  });
});

describe('Show in folder on any run (SM-AB-14)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AB-14
  it('asks for the run folder of the workspace\'s run', async () => {
    const { handle, transport } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) => tr.on('authoring.builder_run', ok(view({ status: 'drafting', stop_reason: null }))).on('authoring.show_run_folder', ok({})),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    await c.showInFolder(WS);
    expect(transport.sentOf('authoring.show_run_folder')[0]?.input).toEqual({ workspace_id: WS, run_id: RUN });
    expect(c.folderError).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-14
  it('a folder not on disk yet is kept for the line under the actions', async () => {
    const { handle } = await backendWith({
      groups: [...R1_GROUPS, 'authoring'],
      setup: (tr) => tr.on('authoring.builder_run', ok(view({ status: 'drafting', stop_reason: null }))).on('authoring.show_run_folder', err('AUTHR_FIELDS_INVALID', 'No folder.')),
    });
    const c = new BuilderRunModel(handle, RUN);
    await c.load();
    await c.showInFolder(WS);
    expect(c.folderError?.code).toBe('AUTHR_FIELDS_INVALID');
    expect(t('builder-run-folder-missing')).toContain("This run's folder isn't there yet");
  });
});
