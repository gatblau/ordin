// Several coding runs and workflows that commit (ScreensModule.md SM-CG-7 to SM-CG-9): overlap marks and
// workflow branches in Changes waiting, Code settings…, the workflow's Commit when it finishes, and
// Needs you grouped by coding run.
//
// spec: ordin-desktop/components/ScreensModule#SM-CG-7
// spec: ordin-desktop/components/ScreensModule#SM-CG-8
// spec: ordin-desktop/components/ScreensModule#SM-CG-9
import { beforeAll, describe, expect, it } from 'vitest';

import type { HomeRow, WorkflowFile } from '../src/lib/service-api/types.gen';
import { ChangesController } from '../src/lib/views/engineering/changes.svelte';
import { CodeSettingsModel } from '../src/lib/views/engineering/code-settings.svelte';
import { WorkflowController } from '../src/lib/views/authoring/workflow.svelte';
import { splitByRun } from '../src/lib/views/home-model.svelte';
import { err, ok } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';
import { backendWith, PROJECT, WS } from './fixed-support';
import { uid } from './support/ids';

beforeAll(loadWindowCatalogue);

const task = (id: string, request: string) => ({ id, request, branch: `ordin/${id}`, new_problems: 0, state: 'ready_for_review' });
const entry = (id: string, file: string) => ({ id, file, hunk: '@@ -1 +1 @@', state: 'pending' });
const branch = (over: Record<string, unknown> = {}) => ({
  branch: 'workflow/nightly-fixes/2026-12-06',
  coding_task_id: uid('t'),
  created_at: '2026-12-06T10:00:00Z',
  crew_run_id: uid('c'),
  project_id: PROJECT,
  state: 'waiting',
  workflow_name: 'Nightly fixes',
  ...over,
});

describe('Changes waiting — overlap marks (SM-CG-7.4)', () => {
  it('names the other run on an entry another run also changes', async () => {
    const a = uid('ta');
    const b = uid('tb');
    const { handle } = await backendWith({
      setup: (t) =>
        t
          .on('projects.review', ok([
            { task: task(a, 'Retry rate fetches'), new_problems: [], change_set: { entries: [entry(uid('ea'), 'src/lib.rs')] }, overlaps: [{ entry_id: uid('ea'), also_changed_by: [b], conflicts_with_accepted: false }] },
            { task: task(b, 'Log rate fetches'), new_problems: [], change_set: { entries: [entry(uid('eb'), 'src/lib.rs')] }, overlaps: [{ entry_id: uid('eb'), also_changed_by: [a], conflicts_with_accepted: false }] },
          ]))
          .on('projects.status', ok([]))
          .on('projects.workflow_branches', ok([])),
    });
    const c = new ChangesController(handle, PROJECT);
    await c.load();
    const first = c.tasks[0]!;
    expect(c.overlapOf(first, uid('ea'))?.also_changed_by).toEqual([b]);
    expect(c.requestOf(b)).toBe('Log rate fetches');
    expect(c.overlapOf(first, uid('none'))).toBeNull();
  });

  it('Keep the accepted one rejects this entry; Use this one accepts it', async () => {
    const { handle, transport } = await backendWith({
      setup: (t) => t.on('projects.decide_entry', ok({ kind: 'applied', file_version_id: 'v1' })).on('projects.review', ok([])).on('projects.status', ok([])).on('projects.workflow_branches', ok([])),
    });
    const c = new ChangesController(handle, PROJECT);
    await c.decide(uid('e1'), { kind: 'reject' });
    await c.decide(uid('e1'), { kind: 'accept' });
    expect(transport.sentOf('projects.decide_entry').map((s) => s.input)).toEqual([
      { decision: { kind: 'reject' }, entry: uid('e1') },
      { decision: { kind: 'accept' }, entry: uid('e1') },
    ]);
  });
});

describe('Changes waiting — a workflow run\'s branch (SM-CG-9)', () => {
  const setup = (extra: (t: import('./support/fake-backend').FakeTransport) => void = () => undefined) =>
    backendWith({
      setup: (t) => {
        t.on('projects.review', ok([])).on('projects.status', ok([])).on('projects.workflow_branches', ok([branch(), branch({ branch: 'workflow/old/2026-12-01', state: 'pushed' })]));
        extra(t);
      },
    });

  it('lists the branches still waiting, not the pushed ones', async () => {
    const { handle, transport } = await setup();
    const c = new ChangesController(handle, PROJECT);
    await c.load();
    expect(transport.sentOf('projects.workflow_branches')[0]?.input).toEqual({ project_id: PROJECT });
    expect(c.branches.map((b) => b.branch)).toEqual(['workflow/nightly-fixes/2026-12-06']);
  });

  it('Bring in, Push… and Remove branch… send their commands; remove is confirmed', async () => {
    const { handle, transport } = await setup((t) =>
      t.on('projects.bring_in_branch', ok({ task: task(uid('t'), 'x'), new_problems: [] })).on('projects.push_branch', ok({ approval_id: uid('ap') })).on('projects.remove_branch', ok({})),
    );
    const c = new ChangesController(handle, PROJECT);
    await c.load();
    const b = c.branches[0]!;
    expect(await c.bringIn(b)).toBe(true);
    expect(await c.pushBranch(b)).toBe(true);
    expect(await c.removeBranch(b)).toBe(true);
    expect(transport.sentOf('projects.bring_in_branch')[0]?.input).toEqual({ project_id: PROJECT, branch: b.branch });
    expect(transport.sentOf('projects.push_branch')[0]?.input).toEqual({ project_id: PROJECT, branch: b.branch });
    expect(transport.sentOf('projects.remove_branch')[0]?.input).toEqual({ project_id: PROJECT, branch: b.branch, confirmed: true });
  });

  it('Error — the branch is already gone: its sentence is kept and the lines are read again', async () => {
    const { handle, transport } = await setup((t) => t.on('projects.bring_in_branch', err('PROJ_WORKFLOW_BRANCH_NOT_FOUND', 'That branch is no longer there.')));
    const c = new ChangesController(handle, PROJECT);
    await c.load();
    transport.sent.length = 0;
    expect(await c.bringIn(c.branches[0]!)).toBe(false);
    expect(c.branchErrors['workflow/nightly-fixes/2026-12-06']?.code).toBe('PROJ_WORKFLOW_BRANCH_NOT_FOUND');
    expect(transport.commandsSent()).toContain('projects.workflow_branches');
  });

  it('Error — the branch is checked out: the branch stays with its sentence', async () => {
    const { handle } = await setup((t) => t.on('projects.remove_branch', err('PROJ_BRANCH_IN_USE', 'That branch is checked out.')));
    const c = new ChangesController(handle, PROJECT);
    await c.load();
    expect(await c.removeBranch(c.branches[0]!)).toBe(false);
    expect(c.branches).toHaveLength(1);
    expect(c.branchErrors['workflow/nightly-fixes/2026-12-06']?.code).toBe('PROJ_BRANCH_IN_USE');
  });
});

describe('Code settings… (SM-CG-8.1)', () => {
  const place = uid('place');
  const setting = (on: boolean) => ({ place_id: place, workflows_may_commit: on, workspace_id: WS });
  const setup = (on: boolean) =>
    backendWith({
      setup: (t) =>
        t
          .on('workspaces.code_settings', ok([setting(on)]))
          .on('workspaces.links', ok([{ id: uid('l'), kind: 'git_repository_folder', place_id: place, display_name: 'rates-service' }]))
          .on('workspaces.set_workflow_commit', (input) => ok(setting((input as { on: boolean }).on))),
    });

  it('reads one switch per repository, named by its link', async () => {
    const { handle } = await setup(false);
    const m = new CodeSettingsModel(handle, WS);
    await m.load();
    expect(m.rows).toEqual([{ setting: setting(false), name: 'rates-service' }]);
  });

  it('turning one on asks first; Cancel sends nothing and the switch stays off', async () => {
    const { handle, transport } = await setup(false);
    const m = new CodeSettingsModel(handle, WS);
    await m.load();
    m.toggle(m.rows[0]!);
    expect(m.asking?.name).toBe('rates-service');
    m.cancel();
    expect(transport.sentOf('workspaces.set_workflow_commit')).toHaveLength(0);
    expect(m.rows[0]?.setting.workflows_may_commit).toBe(false);
  });

  it('the confirmation\'s verb sends on with confirmed', async () => {
    const { handle, transport } = await setup(false);
    const m = new CodeSettingsModel(handle, WS);
    await m.load();
    m.toggle(m.rows[0]!);
    await m.confirm();
    expect(transport.sentOf('workspaces.set_workflow_commit')[0]?.input).toEqual({ workspace_id: WS, place_id: place, on: true, confirmed: true });
    expect(m.rows[0]?.setting.workflows_may_commit).toBe(true);
  });

  it('turning one off acts at once and says so', async () => {
    const { handle, transport } = await setup(true);
    const m = new CodeSettingsModel(handle, WS);
    await m.load();
    m.toggle(m.rows[0]!);
    await Promise.resolve();
    await new Promise((r) => setTimeout(r, 0));
    expect(transport.sentOf('workspaces.set_workflow_commit')[0]?.input).toEqual({ workspace_id: WS, place_id: place, on: false, confirmed: false });
    expect(m.status).toBe('rates-service');
  });
});

describe('A workflow\'s Commit when it finishes (SM-CG-8.2, SM-CG-8.3)', () => {
  const place = uid('repo');
  const file = (commit = false): WorkflowFile =>
    ({
      format: 3,
      name: 'Nightly Fixes!',
      purpose: '',
      origin: '',
      inputs: [],
      agents: [],
      limits: { max_rounds: 1, wall_clock_minutes: 1, failure_repeat_limit: 1 },
      commit_when_finishes: commit,
      steps: [{ kind: 'agent', agent: 'a', line: 'Fix it', position: '1', uses: [], asks_first: false, ordin_checks: false, ordin_checks_result: false, if_it_fails: 'ordin_takes_over', code_in: place }],
    }) as unknown as WorkflowFile;

  it('finds the coding steps\' repositories and names the branch it would commit to', async () => {
    const { handle } = await backendWith();
    const c = new WorkflowController(handle, uid('wf'), WS);
    expect(c.codingPlaces(file())).toEqual([place]);
    expect(c.branchFor('Nightly Fixes!', new Date('2026-12-06T09:00:00Z'))).toBe('workflow/nightly-fixes/2026-12-06');
  });

  it('the switch is allowed only where the workspace allows it for the step\'s repository', async () => {
    const { handle } = await backendWith({
      setup: (t) => t.on('workspaces.code_settings', ok([{ place_id: place, workflows_may_commit: false, workspace_id: WS }])).on('workspaces.links', ok([])),
    });
    const c = new WorkflowController(handle, uid('wf'), WS);
    c.editing = true;
    c.draft = file();
    await c.loadCodeSettings();
    expect(c.commitAllowed).toBe(false);
    c.setCommitWhenFinishes(true);
    expect(c.draft?.commit_when_finishes).toBe(false);
    c.codeSettings = { [place]: true };
    c.setCommitWhenFinishes(true);
    expect(c.draft?.commit_when_finishes).toBe(true);
  });
});

describe('A step\'s repository (SM-CG-8.4)', () => {
  const place = uid('repo');
  const other = uid('docs');
  const base = (code_in?: string, commit = false): WorkflowFile =>
    ({
      format: 3,
      name: 'Nightly',
      purpose: '',
      origin: '',
      inputs: [],
      agents: [],
      limits: { max_rounds: 1, wall_clock_minutes: 1, failure_repeat_limit: 1 },
      commit_when_finishes: commit,
      steps: [{ kind: 'agent', agent: 'a', line: 'Fix it', position: '1', uses: [], asks_first: false, ordin_checks: false, ordin_checks_result: false, if_it_fails: 'ordin_takes_over', ...(code_in ? { code_in } : {}) }],
    }) as unknown as WorkflowFile;

  it('offers the active repositories open as projects, not other links', async () => {
    const { handle } = await backendWith({
      setup: (t) =>
        t
          .on('workspaces.code_settings', ok([]))
          .on('workspaces.links', ok([
            { id: uid('l1'), kind: 'git_repository_folder', state: 'active', place_id: place, display_name: 'rates-service' },
            { id: uid('l2'), kind: 'local_folder', state: 'active', place_id: other, display_name: 'Notes' },
          ]))
          .on('projects.for_place', ok({ id: PROJECT })),
    });
    const c = new WorkflowController(handle, uid('wf'), WS);
    await c.loadCodeSettings();
    expect(c.codingRepositories).toEqual([place]);
    expect(c.repositoryNames[place]).toBe('rates-service');
  });

  it('choosing a repository makes the step a coding step there', async () => {
    const { handle } = await backendWith();
    const c = new WorkflowController(handle, uid('wf'), WS);
    c.editing = true;
    c.draft = base();
    c.setStepCodeIn(0, place);
    expect((c.draft?.steps[0] as { code_in?: string }).code_in).toBe(place);
    expect(c.codingPlaces()).toEqual([place]);
  });

  it('None takes the repository away and turns Commit when it finishes off', async () => {
    const { handle } = await backendWith();
    const c = new WorkflowController(handle, uid('wf'), WS);
    c.editing = true;
    c.draft = base(place, true);
    c.codeSettings = { [place]: true };
    c.setStepCodeIn(0, null);
    expect((c.draft?.steps[0] as { code_in?: string }).code_in).toBeUndefined();
    expect(c.draft?.commit_when_finishes).toBe(false);
  });
});

describe('Needs you by run (SM-CG-7.3)', () => {
  const row = (line: string, run?: { run_id: string; request: string }): HomeRow =>
    ({ workspace_id: WS, workspace_name: 'Rates', line, at: '2026-12-06T10:00:00Z', is_new: false, opens: { kind: 'workspace', workspace_id: WS }, run_again: false, ...(run ? { run } : {}) }) as HomeRow;

  it('groups a coding run\'s items under its request, below the other items', () => {
    const r1 = { run_id: uid('r1'), request: 'Retry failed rate fetches with backoff' };
    const split = splitByRun([row('Approve the push', r1), row('Answer Ordin'), row('Allow the test command', r1)]);
    expect(split.plain.map((r) => r.line)).toEqual(['Answer Ordin']);
    expect(split.runs).toHaveLength(1);
    expect(split.runs[0]?.request).toBe('Retry failed rate fetches with backoff');
    expect(split.runs[0]?.rows.map((r) => r.line)).toEqual(['Approve the push', 'Allow the test command']);
  });

  it('a row with no run is not grouped', () => {
    expect(splitByRun([row('Answer Ordin')]).runs).toEqual([]);
  });
});
