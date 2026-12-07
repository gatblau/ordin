// @vitest-environment happy-dom
// A coding run on a feature branch, watched live and finished from Changes waiting (ScreensModule.md
// amendment 2026-12-07, SM-FBR-1 to SM-FBR-8; ADR-136): the tree following the run, an editor whose file
// changed on disk, Undo this change, Merge and Discard, a run that waits, the approval card's place line and
// the Commit pane's heading.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import ApprovalScreen from '../src/lib/approval/ApprovalScreen.svelte';
import { codingPlaceOf } from '../src/lib/approval/command-place';
import AgentRuns from '../src/lib/shell/AgentRuns.svelte';
import CodeTreeGroup from '../src/lib/shell/CodeTreeGroup.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import type { ApprovalCard, SourceLink } from '../src/lib/service-api/types.gen';
import ChangedOnDiskLine from '../src/lib/views/engineering/ChangedOnDiskLine.svelte';
import ChangesWaiting from '../src/lib/views/engineering/ChangesWaiting.svelte';
import CommitPane from '../src/lib/views/engineering/CommitPane.svelte';
import { closeCommitPane } from '../src/lib/views/engineering/commit-pane.svelte';
import { folderOfPath, onDiskText } from '../src/lib/views/engineering/disk-change';
import { forgetProjects, rememberProject } from '../src/lib/views/engineering/projects';
import { firstRepositoryOf } from '../src/lib/views/engineering/terminal-run.svelte';
import { approvalCard, event, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const drawn: Array<ReturnType<typeof mount>> = [];
afterEach(() => {
  for (const d of drawn.splice(0)) void unmount(d);
  document.body.innerHTML = '';
  firstRepositoryOf.clear();
  closeCommitPane();
  forgetProjects();
});

const WS = uid('ws');
const PLACE = uid('place');
const PROJECT = uid('project');
const TASK = uid('task');
const AHEAD = uid('ahead');
const RUN = uid('run');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const repoLink = (): SourceLink =>
  ({ id: uid('link'), workspace_id: WS, kind: 'git_repository_folder', origin_location: '/code/ping', display_name: 'ping', state: 'active', added_at: '2026-12-07T10:00:00.000Z', place_id: PLACE, filed_in: '' }) as SourceLink;
const projectOn = (branch: string) => ({ id: PROJECT, display_name: 'ping', current_branch: branch, place_id: PLACE, check_commands: [], is_git_repository: true, language_servers_in_use: [], opened_at: '2026-12-07T10:00:00Z', state: 'open' });
const codingTask = (over: Record<string, unknown> = {}) => ({
  id: TASK, agent_instance_id: uid('agent'), base_branch: 'main', base_commit: 'c0ffee', branch: 'ordin/ping-pong', new_problems: 0,
  origin: { kind: 'task', task_id: uid('t') }, project_id: PROJECT, request: 'Ping pong', state: 'ready_for_review', ...over,
});
const readyRun = (over: Record<string, unknown> = {}) => ({ task: codingTask(), files: [{ path: 'main.go', status: 'new', diff: '+package main' }], new_problems: [], ...over });
const entry = (name: string) => ({ name, path: name, is_folder: false, kind: 'go', place_id: PLACE, size_bytes: 1, changed_at: '2026-12-07T10:00:00Z', has_versions: false });

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}
async function click(el: Element | null | undefined): Promise<void> {
  expect(el).toBeTruthy();
  (el as HTMLElement).click();
  await flush();
}

/** One mutable world the fake backend answers from, so a test can move the run along. */
interface World {
  branch: string;
  review: unknown[];
  status: Array<{ path: string; status: string }>;
  files: string[];
  merge: unknown;
}

async function start(world: World) {
  const { app, transport } = await appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('workspaces.links', ok([repoLink()]))
      .on('projects.for_place', () => ok(projectOn(world.branch)))
      .on('projects.get', () => ok(projectOn(world.branch)))
      .on('projects.review', () => ok(world.review))
      .on('projects.status', () => ok(world.status))
      .on('projects.workflow_branches', ok([]))
      .on('projects.ides', ok([]))
      .on('projects.undo_change', () => ok(codingTask()))
      .on('projects.merge_run', () => ok(world.merge))
      .on('projects.discard_run', () => ok(codingTask({ state: 'settled' })))
      .on('home.view', ok({ new_count: 0, waiting: [], running: [], since_last_looked: [] }))
      .on('files.list_folder', () => ok({ items: world.files.map(entry), next_cursor: null }));
    return t;
  });
  rememberProject(app.local.handle.id, projectOn(world.branch) as never);
  app.shell.openWorkspaceTab(LOCAL, WS);
  return { app, transport };
}

function draw(app: Awaited<ReturnType<typeof start>>['app'], component: unknown, props: Record<string, unknown>): HTMLElement {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn.push(mount(component as never, { target, props: props as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) }));
  return target;
}

const world = (over: Partial<World> = {}): World => ({ branch: 'main', review: [readyRun()], status: [], files: [], merge: { kind: 'merged', commit: 'abc', fast_forward: true }, ...over });
async function changes(w: World) {
  const started = await start(w);
  const target = draw(started.app, ChangesWaiting, { backend: started.app.local, workspaceId: WS, instance: PROJECT });
  await flush();
  return { ...started, target };
}
const button = (root: ParentNode, label: string): HTMLButtonElement | undefined => [...root.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === label);

describe('SM-FBR-3, SM-FBR-4 — Changes waiting for a run', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-3
  it('Happy path — the group names the branch and its base, and each file has Undo this change', async () => {
    const { target } = await changes(world());
    expect(clean(target.querySelector('[data-task-id] .branch')?.textContent)).toBe('On ordin/ping-pong, from main');
    expect(target.querySelector('[data-entry-file="main.go"]')).not.toBeNull();
    expect(button(target.querySelector('[data-entry-file="main.go"]')!, 'Undo this change')).toBeDefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FBR-3
  it('an interrupted run says what it did so far is kept', async () => {
    const { target } = await changes(world({ review: [readyRun({ task: codingTask({ interrupted: true }) })] }));
    expect(clean(target.textContent)).toContain('Interrupted — what it did so far is kept.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FBR-4
  it('Undo this change sends projects.undo_change for the run and the file', async () => {
    const { target, transport } = await changes(world());
    await click(button(target, 'Undo this change'));
    expect(transport.sentOf('projects.undo_change').map((s) => s.input)).toEqual([{ task: TASK, path: 'main.go' }]);
  });

  // Scenario: Merge from Changes waiting (SM-FBR-4)
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-4
  it('Merge into main sends projects.merge_run and the group leaves Changes waiting', async () => {
    const w = world();
    const { target, transport } = await changes(w);
    const merge = target.querySelector<HTMLButtonElement>('[data-testid=changes-merge]')!;
    expect(clean(merge.textContent)).toBe('Merge into main');
    w.review = [];
    await click(merge);
    expect(transport.sentOf('projects.merge_run').map((s) => s.input)).toEqual([{ task: TASK }]);
    expect(target.querySelector('[data-task-id]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FBR-4
  it('Discard asks first, naming the branch and the person\'s own edits, then sends projects.discard_run', async () => {
    const { target, transport } = await changes(world({ review: [readyRun({ both_changed: ['main.go'] })] }));
    await click(target.querySelector('[data-testid=changes-discard]'));
    const dialog = document.querySelector('[role=dialog]')!;
    expect(clean(dialog.querySelector('h2')?.textContent)).toBe("Discard everything on ordin/ping-pong? This can't be undone.");
    expect(clean(dialog.querySelector('.dialog-body')?.textContent)).toBe('Your edits to main.go go too.');
    expect(transport.sentOf('projects.discard_run')).toHaveLength(0);
    await click(button(dialog, 'Discard'));
    expect(transport.sentOf('projects.discard_run').map((s) => s.input)).toEqual([{ task: TASK }]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FBR-4
  it('Error — a merge conflict draws the files to resolve, and the group offers Discard only', async () => {
    const { target } = await changes(world({ merge: { kind: 'conflict', files: ['main.go', 'go.mod'] } }));
    await click(target.querySelector('[data-testid=changes-merge]'));
    expect(clean(target.querySelector('.conflict-line')?.textContent)).toBe('These files changed on both sides. Resolve them, then commit from the Commit pane.');
    expect([...target.querySelectorAll('[data-conflict-file]')].map((li) => li.getAttribute('data-conflict-file'))).toEqual(['main.go', 'go.mod']);
    expect(target.querySelector('[data-testid=changes-merge]')).toBeNull();
    expect(target.querySelector('[data-testid=changes-discard]')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FBR-4
  it('Edge — while another run of the repository works, the actions are disabled with the wait hint', async () => {
    const working = { task: codingTask({ id: AHEAD, request: 'Log rates', state: 'working' }), files: [], new_problems: [] };
    const { target } = await changes(world({ review: [readyRun(), working] }));
    expect(target.querySelectorAll('[data-task-id]')).toHaveLength(1);
    expect(target.querySelector<HTMLButtonElement>('[data-testid=changes-merge]')!.disabled).toBe(true);
    expect(target.querySelector<HTMLButtonElement>('[data-testid=changes-discard]')!.disabled).toBe(true);
    expect(button(target, 'Undo this change')!.disabled).toBe(true);
    expect(clean(target.querySelector('.wait')?.textContent)).toBe('Waits until Log rates finishes.');
  });
});

describe('SM-FBR-5 — a run that waits', () => {
  // Scenario: A second run waits (SM-FBR-5)
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-5
  it('the second line reads "Starts when Ping pong finishes"', async () => {
    const waiting = { task: codingTask({ id: uid('second'), request: 'Log rates\nwith a counter', state: 'waiting', queued_behind: AHEAD }), files: [], new_problems: [] };
    const working = { task: codingTask({ id: AHEAD, request: 'Ping pong', state: 'working' }), files: [], new_problems: [] };
    const { app } = await start(world({ review: [working, waiting] }));
    const target = draw(app, AgentRuns, { app, backend: app.local, workspaceId: WS, hasCode: true, agentLayout: true });
    await flush();
    const line = target.querySelector('[data-testid=agent-run-waiting]');
    expect(clean(line?.querySelector('.line')?.textContent)).toBe('Log rates');
    expect(clean(line?.querySelector('.state')?.textContent)).toBe('Starts when Ping pong finishes');
  });
});

describe('SM-FBR-2 — changed on disk', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-2
  it('an editor with no unsaved edits takes the new text; with unsaved edits it keeps them; the same text is no change', () => {
    expect(onDiskText('new', 'old', false)).toBe('reload');
    expect(onDiskText('new', 'old', true)).toBe('keep-edits');
    expect(onDiskText('old', 'old', true)).toBe('same');
    expect(folderOfPath('cmd/ping/main.go')).toBe('cmd/ping');
    expect(folderOfPath('main.go')).toBe('');
  });

  // Scenario: An editor with unsaved edits keeps them (SM-FBR-2)
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-2
  it('the line says "This file changed on disk."; Keep mine hides it, Reload asks first', async () => {
    const { app } = await start(world());
    const calls: string[] = [];
    const target = draw(app, ChangedOnDiskLine, { onreload: () => calls.push('reload'), onkeep: () => calls.push('keep') });
    await flush();
    expect(clean(target.querySelector('[data-testid=editor-changed-on-disk] span')?.textContent)).toBe('This file changed on disk.');
    expect(clean(target.querySelector('[data-testid=editor-keep-mine]')?.textContent)).toBe('Keep mine');
    await click(target.querySelector('[data-testid=editor-reload]'));
    expect(calls).toEqual([]);
    const dialog = document.querySelector('[role=dialog]')!;
    expect(clean(dialog.querySelector('h2')?.textContent)).toBe('Reload the file? Your unsaved edits are lost.');
    await click(button(dialog, 'Reload'));
    expect(calls).toEqual(['reload']);
    await click(target.querySelector('[data-testid=editor-keep-mine]'));
    expect(calls).toEqual(['reload', 'keep']);
  });
});

describe('SM-FBR-6 — the approval card names the repository', () => {
  const card = (): ApprovalCard =>
    approvalCard({ workspace_id: WS, asked_by: { kind: 'run', run_id: RUN }, content: { kind: 'command', label: 'See the command', command: 'go test ./...', runs_in: '/Users/me/code/ping' } }) as ApprovalCard;

  // spec: ordin-desktop/components/ScreensModule#SM-FBR-6
  it('a coding run\'s command reads "ping (branch ordin/ping-pong)" instead of the folder', async () => {
    const { app, transport } = await start(world());
    transport.on('runs.get', ok({ coding_task_id: TASK, run: {}, workspace_id: WS })).on('projects.coding_task', ok(codingTask({ state: 'working' })));
    const shown = card();
    app.local.pendingApprovals.set(shown.approval_id, shown);
    const target = draw(app, ApprovalScreen, { backend: app.local, workspaceId: WS, instance: shown.approval_id });
    await flush();
    expect(clean(target.querySelector('[data-testid=approval-runs-in]')?.textContent)).toBe('ping (branch ordin/ping-pong)');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FBR-6
  it('a run with no coding task keeps the folder', async () => {
    const { app, transport } = await start(world());
    transport.on('runs.get', ok({ coding_task_id: null, run: {}, workspace_id: WS }));
    expect(await codingPlaceOf(app.local.handle, card())).toBeNull();
    expect(transport.sentOf('projects.coding_task')).toHaveLength(0);
  });
});

describe('SM-FBR-8 — the Commit pane names the branch', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-8
  it('the heading reads "Commit on main", then "Commit on ordin/ping-pong" once the run\'s branch is checked out', async () => {
    const w = world();
    const { app } = await start(w);
    const target = draw(app, CommitPane, { backend: app.local, workspaceId: WS, projectId: PROJECT, onclose: () => undefined });
    await flush();
    expect(clean(target.querySelector('[data-testid=commit-pane-heading]')?.textContent)).toBe('Commit on main');
    w.branch = 'ordin/ping-pong';
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'place_changed', place_id: PLACE, folders: [''] }));
    await flush();
    expect(clean(target.querySelector('[data-testid=commit-pane-heading]')?.textContent)).toBe('Commit on ordin/ping-pong');
  });
});

describe('SM-FBR-1 — the tree follows the run, then Merge', () => {
  const rows = (target: HTMLElement): HTMLButtonElement[] => [...target.querySelectorAll<HTMLButtonElement>('.tree-row')];
  const row = (target: HTMLElement, name: string): HTMLButtonElement | undefined => rows(target).find((b) => clean(b.querySelector('.tree-name')?.textContent).startsWith(name));

  // Scenario: A file the agent writes appears in the tree (SM-FBR-1), then Merge from Changes waiting (SM-FBR-4)
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-1
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-4
  it('start → main.go appears with the new-file mark on ordin/ping-pong → Merge → the repository row reads main', async () => {
    const w = world({ review: [], files: ['go.mod'] });
    const { app, transport } = await start(w);
    const tree = draw(app, CodeTreeGroup, { backend: app.local, workspaceId: WS });
    await flush();
    await click(row(tree, 'Code'));
    await click(row(tree, 'ping'));
    expect(clean(row(tree, 'ping')?.querySelector('.branch')?.textContent)).toBe('main');
    expect(row(tree, 'main.go')).toBeUndefined();

    // The run starts on its branch and the agent creates main.go: the File Service says the place changed.
    w.branch = 'ordin/ping-pong';
    w.review = [{ task: codingTask({ state: 'working' }), files: [], new_problems: [] }];
    w.files = ['go.mod', 'main.go'];
    w.status = [{ path: 'main.go', status: 'new' }];
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'place_changed', place_id: PLACE, folders: [''] }));
    await flush();
    expect(clean(row(tree, 'ping')?.querySelector('.branch')?.textContent)).toBe('ordin/ping-pong');
    const file = row(tree, 'main.go');
    expect(file).toBeDefined();
    expect(clean(file?.querySelector('.git-mark')?.textContent)).toBe('A');

    // The run finishes; the person merges it from Changes waiting.
    w.review = [readyRun()];
    w.status = [];
    const screen = draw(app, ChangesWaiting, { backend: app.local, workspaceId: WS, instance: PROJECT });
    await flush();
    w.review = [];
    w.branch = 'main';
    await click(screen.querySelector('[data-testid=changes-merge]'));
    expect(transport.sentOf('projects.merge_run').map((s) => s.input)).toEqual([{ task: TASK }]);
    expect(screen.querySelector('[data-task-id]')).toBeNull();
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'place_changed', place_id: PLACE, folders: ['*'] }));
    await flush();
    expect(clean(row(tree, 'ping')?.querySelector('.branch')?.textContent)).toBe('main');
  });
});
