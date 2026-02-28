// @vitest-environment happy-dom
// Shared workflows, Share… and Workflows in linked repositories (ScreensModule.md SM-WF-10 to SM-WF-12; plan 25
// Phase 4).
import { requestWorkflowAction } from '../src/lib/views/authoring/workflow.svelte';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import { WorkflowController } from '../src/lib/views/authoring/workflow.svelte';
import WorkflowScreen from '../src/lib/views/authoring/WorkflowScreen.svelte';
import WorkflowsFound from '../src/lib/views/authoring/WorkflowsFound.svelte';
import { err, hello, LOCAL, ok, R1_GROUPS, settle, type FakeTransport } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';
import { backendWith, WS } from './fixed-support';

beforeAll(loadWindowCatalogue);

const WF = '0192f400-0000-7000-8000-000000000001';
const FOLDER = { host: 'github', repository: 'team/flows', folder: 'workflows' } as const;
const OTHER = { host: 'gitlab', repository: 'co/shared', folder: 'flows' } as const;
const share = (over: Record<string, unknown> = {}) => ({
  ...FOLDER,
  file_name: 'rates.workflow.yaml',
  followed_by: 'Sam',
  followed_commit: 'abc',
  followed_date: '2026-02-20T10:00:00Z',
  newer_in_repository: false,
  changed_here_not_sent: false,
  ...over,
});
const view = (shared: Record<string, unknown> | null = null) => ({
  agents: [],
  file: {
    agents: [],
    format: 3,
    inputs: [],
    limits: { agents_at_once: 2, external_action_agents: [], failure_repeat_limit: 2, max_rounds: 5, wall_clock_minutes: 30 },
    name: 'Supplier rates refresh',
    origin: 'Written in this workspace',
    purpose: 'Refresh the rates',
    steps: [{ kind: 'agent', agent: 'a', position: '1', line: 'Read', asks_first: false, ordin_checks: false, uses: [] }],
  },
  version: 3,
  versions: [{ version: 3, saved_at: '2026-02-08T10:00:00Z', change_note: 'Third' }],
  workflow: { id: WF, name: 'Supplier rates refresh', origin: { kind: 'drafted_by_ordin' }, state: 'saved', workspace_id: WS, created_at: '2026-02-06T10:00:00Z', ...(shared ? { shared } : {}) },
});
const file = (folder: typeof FOLDER | typeof OTHER, name: string, company = false) => ({
  company,
  file_name: name,
  folder,
  last_changed_at: '2026-02-21T10:00:00Z',
  last_changed_by: 'Sam',
});

async function controller(v: unknown, extra: (tr: FakeTransport) => void = () => undefined) {
  const changed = vi.fn();
  const made = await backendWith({ setup: (tr) => { tr.on('workflows.get', ok(v)); extra(tr); } });
  const c = new WorkflowController(made.handle, WF, WS, () => undefined, changed);
  await c.load();
  return { ...made, c, changed };
}

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
async function flush(): Promise<void> {
  for (let i = 0; i < 5; i++) {
    await settle();
    flushSync();
  }
}
async function draw(component: unknown, instance: string, setup: (tr: FakeTransport) => void) {
  const { app, transport } = await appWith((tr) => {
    tr.on('service.hello', ok(hello(LOCAL, R1_GROUPS)));
    setup(tr);
  });
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(component as never, { target, props: { backend: app.local, workspaceId: WS, instance } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  return { app, target, transport };
}
const button = (target: HTMLElement, text: string): HTMLButtonElement | undefined =>
  [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === text);

describe('SM-WF-10 — a shared workflow', () => {
  it('changed here: the band offers Send back…, which sends workflows.send_back, says so and re-reads screen and tree', async () => {
    const { target, transport } = await draw(WorkflowScreen, WF, (tr) =>
      tr.on('workflows.get', ok(view(share({ changed_here_not_sent: true })))).on('workflows.send_back', ok({ submission_id: 's1' })),
    );
    const text = clean(target.textContent);
    expect(text).toContain('Shared in GitHub — team/flows › workflows');
    expect(text).toContain('by Sam');
    expect(text).toContain('Changed here — not yet sent back.');
    expect(button(target, 'Keep it as my own')).toBeTruthy();
    button(target, 'Send back…')?.click();
    await flush();
    expect(transport.sentOf('workflows.send_back').map((s) => s.input)).toEqual([{ workflow_id: WF }]);
    expect(clean(target.textContent)).toContain('Sent for your approval.');
    expect(transport.sentOf('workflows.get')).toHaveLength(2);
  });

  it('Keep it as my own sends workflows.keep_as_own and reads the workflow again', async () => {
    const { c, transport, changed } = await controller(view(share({ changed_here_not_sent: true })), (tr) => tr.on('workflows.keep_as_own', ok({})));
    await c.keepAsOwn();
    expect(transport.sentOf('workflows.keep_as_own')[0]?.input).toEqual({ workflow_id: WF });
    expect(transport.sentOf('workflows.get')).toHaveLength(2);
    expect(changed).toHaveBeenCalledOnce();
  });

  it('a newer version: Use the newer version sends workflows.use_newer and announces the saved version; both changed says so', async () => {
    const { target, transport } = await draw(WorkflowScreen, WF, (tr) =>
      tr.on('workflows.get', ok(view(share({ newer_in_repository: true, changed_here_not_sent: true })))).on('workflows.use_newer', ok({ version: 4 })),
    );
    expect(clean(target.textContent)).toContain('A newer version is in GitHub.');
    expect(clean(target.textContent)).toContain('You changed it here too. Using the newer version replaces your change.');
    button(target, 'Use the newer version')?.click();
    await flush();
    expect(transport.sentOf('workflows.use_newer')[0]?.input).toEqual({ workflow_id: WF });
    expect(clean(target.textContent)).toContain('Saved as version 4');
  });

  it('Share… is not offered on a shared workflow, nor on one not saved yet', async () => {
    expect((await controller(view(share()))).c.canShare).toBe(false);
    const draft = view();
    (draft.workflow as { state: string }).state = 'not_saved_yet';
    expect((await controller(draft)).c.canShare).toBe(false);
    expect((await controller(view())).c.canShare).toBe(true);
  });
});

describe('SM-WF-11 — Share…', () => {
  it('Behavioural — Share… asks first, then sends the folder exactly as list_in_repositories returned it and the version shown', async () => {
    const { target, transport } = await draw(WorkflowScreen, WF, (tr) =>
      tr
        .on('workflows.get', ok(view()))
        .on('workflows.list_in_repositories', ok([file(FOLDER, 'a.workflow.yaml'), file(FOLDER, 'b.workflow.yaml'), file(OTHER, 'c.workflow.yaml')]))
        .on('workflows.share', ok({ submission_id: 's2' })),
    );
    // SM-WF-3: Share… comes from the workflow's tree menu (SM-WF-16: no ⋯ menu on the screen).
    requestWorkflowAction(WF, 'share');
    await flush();
    const panel = target.querySelector('[role="group"][aria-label="Share…"]') as HTMLElement;
    expect(clean(panel.textContent)).toContain('Sharing asks for your approval first.');
    expect(transport.sentOf('workflows.share')).toHaveLength(0);
    // Two distinct folders, the first chosen.
    expect([...panel.querySelectorAll('option')].map((o) => clean(o.textContent))).toEqual(['GitHub — team/flows › workflows', 'GitLab — co/shared › flows']);
    button(panel, 'Share…')?.click();
    await flush();
    expect(transport.sentOf('workflows.share').map((s) => s.input)).toEqual([{ workflow_id: WF, version: 3, folder: FOLDER }]);
    expect(clean(target.textContent)).toContain('Sent for your approval.');
  });

  it('No folder: the select is replaced by workflow-share-no-folder and Share… is unavailable', async () => {
    const { c, transport } = await controller(view(), (tr) => tr.on('workflows.list_in_repositories', ok([])));
    c.openPanel('share');
    await vi.waitFor(() => expect(c.shareFoldersRead).toBe(true));
    expect(c.shareFolders).toEqual([]);
    expect(c.shareFolder).toBe('');
    await c.share();
    expect(transport.sentOf('workflows.share')).toHaveLength(0);
  });

  it('Error path — the repositories cannot be read: the error is drawn in the panel and nothing is shared', async () => {
    const { c, transport } = await controller(view(), (tr) => tr.on('workflows.list_in_repositories', err('WFF_REPOSITORY_INVALID', 'The repository could not be read.', { action: 'try_again' })));
    c.openPanel('share');
    await vi.waitFor(() => expect(c.panelError?.message).toBe('The repository could not be read.'));
    await c.share();
    expect(transport.sentOf('workflows.share')).toHaveLength(0);
  });
});

describe('SM-WF-12 — Workflows in linked repositories', () => {
  it('lists each file; Add… sends workflows.add_from_repository and opens the workflow; a followed file shows Open', async () => {
    const followed = { workflow_id: 'wf-mine', name: 'Mine', state: 'saved', shared: share({ file_name: 'mine.workflow.yaml' }) };
    const { target, transport } = await draw(WorkflowsFound, WS, (tr) =>
      tr
        .on('workflows.list_in_repositories', ok([file(FOLDER, 'mine.workflow.yaml'), file(OTHER, 'new.workflow.yaml', true)]))
        .on('workflows.list', ok({ items: [followed], next_cursor: null }))
        .on('workflows.add_from_repository', ok({ workflow_id: 'wf-new', check: { problems: [], notices: [] } })),
    );
    const text = clean(target.textContent);
    expect(text).toContain('Workflows in linked repositories');
    expect(text).toContain('GitHub — team/flows › workflows');
    expect(text).toContain('Company workflows');
    expect(text).toContain('Changed by Sam');
    expect(button(target, 'Open')).toBeTruthy();
    button(target, 'Add…')?.click();
    await flush();
    expect(transport.sentOf('workflows.add_from_repository').map((s) => s.input)).toEqual([
      { workspace_id: WS, host: 'gitlab', repository: 'co/shared', folder: 'flows', file_name: 'new.workflow.yaml' },
    ]);
  });

  it('no file: workflow-found-none', async () => {
    const { target } = await draw(WorkflowsFound, WS, (tr) => tr.on('workflows.list_in_repositories', ok([])).on('workflows.list', ok({ items: [], next_cursor: null })));
    expect(clean(target.textContent)).toContain('No workflow files in the linked repositories.');
  });

  it('Error path — a failed read draws the error line with Try again', async () => {
    const { target } = await draw(WorkflowsFound, WS, (tr) => tr.on('workflows.list_in_repositories', err('WFF_REPOSITORY_INVALID', 'The repository could not be read.', { action: 'try_again' })));
    expect(clean(target.textContent)).toContain('The repository could not be read.');
    expect(button(target, 'Try again')).toBeTruthy();
  });
});
