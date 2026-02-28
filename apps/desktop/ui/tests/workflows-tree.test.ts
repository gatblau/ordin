// @vitest-environment happy-dom
// Workflows in the tree (ScreensModule.md SM-WF-1 to SM-WF-5; plan 25 Phase 1). The user's report: workflows
// did not show as items in the tree, as the UI prototype draws them.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import { SCREEN_IDS } from '../src/lib/shell/screens';
import WorkflowsTreeGroup from '../src/lib/shell/WorkflowsTreeGroup.svelte';
import WorkspaceTree from '../src/lib/shell/WorkspaceTree.svelte';
import { takeWorkflowAction } from '../src/lib/views/authoring/workflow.svelte';
import type { WorkflowSummary } from '../src/lib/service-api/types.gen';
import { err, event, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

const WS = uid('ws');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const summary = (name: string, extra: Partial<WorkflowSummary> = {}): WorkflowSummary =>
  ({ workflow_id: uid(`wf-${name}`), name, state: 'saved', latest_version: 1, shared: null, ...extra }) as WorkflowSummary;
const SUPPLIER = summary('Supplier rates refresh');
const CONTRACT = summary('Contract review');

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

function mountWith(component: unknown, props: Record<string, unknown>, app: AppContext): HTMLElement {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(component as never, { target, props: props as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  return target;
}

/** Mounts the Workflows row; `lists` answers `workflows.list` in turn, the last one repeated. */
async function draw(lists: Array<WorkflowSummary[] | 'fail'>) {
  let call = 0;
  const reply = () => {
    const next = lists[Math.min(call++, lists.length - 1)];
    return next === 'fail' ? err('OH_STORE_UNAVAILABLE', 'The workflows cannot be read.', { action: 'try_again' }) : ok({ items: next, next_cursor: null });
  };
  const { app, transport } = await appWith((t) =>
    t
      .on('service.hello', ok(hello(LOCAL, R1_GROUPS)))
      .on('workflows.list', reply as never)
      .on('workflows.import', ok({ workflow_id: uid('wf-imported'), check: { problems: [], notices: [] } })),
  );
  const target = mountWith(WorkflowsTreeGroup, { backend: app.local, workspaceId: WS }, app);
  await flush();
  return { app, target, transport };
}

const rows = (target: HTMLElement): string[] => [...target.querySelectorAll('[data-testid=workflows-tree-row] .tree-name')].map((r) => clean(r.textContent));
const items = (): string[] => [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));
async function unfold(target: HTMLElement): Promise<void> {
  (target.querySelector('[data-testid=workflows-tree-toggle]') as HTMLButtonElement).click();
  await flush();
}

/** Makes the file input answer `file` when the picker opens. */
function pickerAnswers(file: File): void {
  vi.spyOn(HTMLInputElement.prototype, 'click').mockImplementation(function (this: HTMLInputElement) {
    if (this.type !== 'file') return;
    Object.defineProperty(this, 'files', { value: [file], configurable: true });
    this.dispatchEvent(new Event('change'));
  });
}

describe('The Workflows row unfolds to its workflows (SM-WF-1, SM-WF-2)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WF-1
  // spec: ordin-desktop/components/ScreensModule#SM-WF-2
  it('Happy path — the row shows no count and lists the workflows by name', async () => {
    const { app, target } = await draw([[SUPPLIER, CONTRACT]]);
    // SM-WF-1, amended 2026-02-28: no count, as no other group row shows one.
    expect(target.querySelector('[data-testid=workflows-tree-count]')).toBeNull();
    expect(clean(target.querySelector('[data-testid=workflows-tree] .tree-row')?.textContent)).toBe('Workflows');
    await unfold(target);
    expect(rows(target)).toEqual(['Contract review', 'Supplier rates refresh']);
    const row = target.querySelector<HTMLButtonElement>('.tree-workflow') as HTMLButtonElement;
    expect(clean(row.getAttribute('aria-label'))).toBe('Contract review, workflow');
    row.click();
    await flush();
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, WS))).toBe(`workflow:${CONTRACT.workflow_id}`);
  });

  it('Choosing the label opens the Workflows screen and does not unfold', async () => {
    const { app, target } = await draw([[SUPPLIER]]);
    ([...target.querySelectorAll<HTMLButtonElement>('.tree-row')].find((b) => clean(b.textContent).startsWith('Workflows')) as HTMLButtonElement).click();
    await flush();
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, WS))).toBe(SCREEN_IDS.workflows);
    expect(rows(target)).toEqual([]);
  });

  it('No workflows, no row', async () => {
    const { target } = await draw([[]]);
    expect(target.querySelector('[data-testid=workflows-tree]')).toBeNull();
  });

  // SM-WF-2, amended 2026-02-28: the smoke test found that drafts Ordin wrote drew no row at all.
  it('A workflow not saved yet is listed with a mark', async () => {
    const { target } = await draw([[SUPPLIER, summary('Draft', { state: 'not_saved_yet', latest_version: null })]]);
    await unfold(target);
    expect(rows(target)).toEqual(['Draft', 'Supplier rates refresh']);
    expect(target.querySelectorAll('[data-testid=workflows-tree-draft]')).toHaveLength(1);
    expect(clean(target.querySelector('[data-testid=workflows-tree-draft]')?.textContent)).toBe('not saved yet');
    const draft = target.querySelector('.tree-workflow') as HTMLElement;
    expect(clean(draft.getAttribute('aria-label'))).toBe('Draft, workflow, not saved yet');
  });

  it('A workspace whose only workflows are drafts still draws the row; a draft menu holds only Open', async () => {
    const { target } = await draw([[summary('New design review', { state: 'not_saved_yet', latest_version: null })]]);
    expect(target.querySelector('[data-testid=workflows-tree]')).not.toBeNull();
    await unfold(target);
    const row = target.querySelector('.tree-workflow') as HTMLElement;
    row.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    await flush();
    const items = [...target.querySelectorAll('[role=menu] [role=menuitem]')].map((b) => clean(b.textContent));
    expect(items).toEqual(['Open']);
  });

  it('A shared workflow is named for screen readers with where it is shared', async () => {
    const shared = summary('Contract review', {
      shared: { host: 'github', repository: 'acme/portal', folder: 'workflows', file_name: 'Contract review.workflow.yaml', followed_by: 'Sam Lee', followed_commit: 'abc', followed_date: '2026-02-10T10:00:00Z', newer_in_repository: false, changed_here_not_sent: false },
    });
    const { target } = await draw([[shared]]);
    await unfold(target);
    const row = target.querySelector('.tree-workflow') as HTMLElement;
    expect(clean(row.getAttribute('aria-label'))).toBe('Contract review, workflow, shared in GitHub');
    expect(clean(row.getAttribute('title'))).toBe('Shared in GitHub — acme/portal › workflows');
  });

  it('Right and Left on the row unfold and fold it, and it is kept', async () => {
    const { app, target } = await draw([[SUPPLIER]]);
    const node = target.querySelector('[data-testid=workflows-tree]') as HTMLElement;
    node.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    await flush();
    expect(node.getAttribute('aria-expanded')).toBe('true');
    expect(app.prefs.workflowsUnfolded()).toEqual([`${LOCAL}:${WS}`]);
    node.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
    await flush();
    expect(node.getAttribute('aria-expanded')).toBe('false');
    expect(app.prefs.workflowsUnfolded()).toEqual([]);
  });

  it('The tree keeps up: a workspace_changed reads the list again and draws the new name', async () => {
    const renamed = { ...CONTRACT, name: 'Contract check' };
    const { app, target, transport } = await draw([[CONTRACT], [renamed]]);
    await unfold(target);
    expect(rows(target)).toEqual(['Contract review']);
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'workspace_changed', workspace_id: WS }));
    await flush();
    expect(transport.sentOf('workflows.list').length).toBeGreaterThanOrEqual(2);
    expect(rows(target)).toEqual(['Contract check']);
  });

  it('Error — the list cannot be read: the row shows an error line with Try again', async () => {
    const { target, transport } = await draw(['fail', [SUPPLIER]]);
    expect(target.querySelector('[data-testid=workflows-tree]')).not.toBeNull();
    const retry = [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Try again');
    expect(retry).toBeDefined();
    (retry as HTMLButtonElement).click();
    await flush();
    expect(transport.sentOf('workflows.list')).toHaveLength(2);
    await unfold(target);
    expect(rows(target)).toEqual(['Supplier rates refresh']);
  });

  it('Error — a failed re-read keeps the rows already drawn', async () => {
    const { app, target } = await draw([[SUPPLIER], 'fail']);
    await unfold(target);
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'workspace_changed', workspace_id: WS }));
    await flush();
    expect(rows(target)).toEqual(['Supplier rates refresh']);
  });
});

describe("A workflow row's menu (SM-WF-3)", () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WF-3
  it('lists Run…, Open, Change, Duplicate…, Export…, Share…, Rename…, Remove… in that order', async () => {
    const { target } = await draw([[CONTRACT]]);
    await unfold(target);
    (target.querySelector('[data-testid=workflows-tree-row] .tree-action') as HTMLButtonElement).click();
    await flush();
    expect(items()).toEqual(['Run…', 'Open', 'Change', 'Duplicate…', 'Export…', 'Share…', 'Rename…', 'Remove…']);
  });

  it('an item opens the screen and hands it the action to start', async () => {
    const { app, target } = await draw([[CONTRACT]]);
    await unfold(target);
    (target.querySelector('[data-testid=workflows-tree-row] .tree-action') as HTMLButtonElement).click();
    await flush();
    ([...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === 'Rename…') as HTMLButtonElement).click();
    await flush();
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, WS))).toBe(`workflow:${CONTRACT.workflow_id}`);
    expect(takeWorkflowAction(CONTRACT.workflow_id)).toBe('rename');
  });
});

describe('Every workflow at once (SM-WF-21, SM-WF-22)', () => {
  async function groupMenu(target: HTMLElement): Promise<void> {
    (target.querySelector('[data-testid=workflows-tree] > .tree-line .tree-action') as HTMLButtonElement).click();
    await flush();
  }
  const menuItem = (name: string) => [...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === name);

  // spec: ordin-desktop/components/ScreensModule#SM-WF-21
  it('Export all workflows… exports each saved workflow and saves them into one folder', async () => {
    const draft = summary('Imported plan', { state: 'not_saved_yet', latest_version: null });
    const { app, target, transport } = await draw([[CONTRACT, SUPPLIER, draft]]);
    transport
      .on('workflows.export', ((input: { workflow_id: string }) => ok({ file_name: `${input.workflow_id}.workflow.yaml`, yaml: `id: ${input.workflow_id}\n` })) as never)
      .on('files.save_exports', ok({ folder: '/Users/me/Exports', saved: 2 }));
    void app;
    await groupMenu(target);
    menuItem('Export all workflows…')?.click();
    await flush();
    expect(transport.sentOf('workflows.export').map((c) => c.input)).toEqual([
      { workflow_id: CONTRACT.workflow_id, version: 1 },
      { workflow_id: SUPPLIER.workflow_id, version: 1 },
    ]);
    expect(transport.sentOf('files.save_exports')[0]?.input).toEqual({
      files: [
        { file_name: `${CONTRACT.workflow_id}.workflow.yaml`, text: `id: ${CONTRACT.workflow_id}\n` },
        { file_name: `${SUPPLIER.workflow_id}.workflow.yaml`, text: `id: ${SUPPLIER.workflow_id}\n` },
      ],
    });
    expect(clean(target.querySelector('.all-status')?.textContent)).toBe('Exported 2 workflows to /Users/me/Exports.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-WF-21
  it('Edge — a cancelled folder picker draws nothing', async () => {
    const { target, transport } = await draw([[SUPPLIER]]);
    transport
      .on('workflows.export', ok({ file_name: 'S.workflow.yaml', yaml: 'x' }))
      .on('files.save_exports', err('DSK_DIALOG_CANCELLED', 'Cancelled.'));
    await groupMenu(target);
    menuItem('Export all workflows…')?.click();
    await flush();
    expect(target.querySelector('.all-status')).toBeNull();
    expect(target.querySelector('.error-line')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-WF-22
  it('Remove all workflows… asks first with the count, Cancel in focus, then removes each', async () => {
    const { target, transport } = await draw([[CONTRACT, SUPPLIER], []]);
    transport.on('workflows.remove', ok({}));
    await groupMenu(target);
    menuItem('Remove all workflows…')?.click();
    await flush();
    const dialog = document.querySelector('[role=dialog], dialog') as HTMLElement;
    expect(clean(dialog.textContent)).toContain('Remove all 2 workflows from this workspace?');
    expect(clean(dialog.textContent)).toContain('Shared workflows stay in their repositories.');
    expect(transport.sentOf('workflows.remove')).toHaveLength(0);
    const confirm = [...dialog.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Remove all');
    confirm?.click();
    await flush();
    expect(transport.sentOf('workflows.remove').map((c) => c.input)).toEqual([
      { workflow_id: CONTRACT.workflow_id, confirmed: true },
      { workflow_id: SUPPLIER.workflow_id, confirmed: true },
    ]);
    expect(document.querySelector('[role=dialog], dialog')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-WF-22
  it('Error — a workflow that cannot be removed is left and counted', async () => {
    const { target, transport } = await draw([[CONTRACT, SUPPLIER], [SUPPLIER]]);
    transport.on('workflows.remove', ((input: { workflow_id: string }) =>
      input.workflow_id === SUPPLIER.workflow_id ? err('OH_WORKFLOW_RUNNING', 'This workflow is running.') : ok({})) as never);
    await groupMenu(target);
    menuItem('Remove all workflows…')?.click();
    await flush();
    const dialog = document.querySelector('[role=dialog], dialog') as HTMLElement;
    [...dialog.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Remove all')?.click();
    await flush();
    expect(clean(target.querySelector('.all-status')?.textContent)).toBe('1 workflow was not removed.');
    expect(clean(target.querySelector('.error-line')?.textContent)).toContain('This workflow is running.');
  });
});

describe('Importing a workflow file (SM-WF-4, SM-WF-5)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WF-4
  // spec: ordin-desktop/components/ScreensModule#SM-WF-5
  it("the group's menu offers Import workflow…, which sends the file's text and opens the imported workflow", async () => {
    const { app, target, transport } = await draw([[SUPPLIER]]);
    (target.querySelector('[data-testid=workflows-tree] > .tree-line .tree-action') as HTMLButtonElement).click();
    await flush();
    expect(items()).toEqual(['Import workflow…', 'Workflows in linked repositories…', 'Export all workflows…', 'Remove all workflows…']);
    pickerAnswers(new File(['format: 3\nname: Team plan\n'], 'Team plan.workflow.yaml'));
    (document.querySelector('[role=menuitem]') as HTMLButtonElement).click();
    await flush();
    expect(transport.sentOf('workflows.import').map((c) => c.input)).toEqual([{ workspace_id: WS, file_name: 'Team plan.workflow.yaml', yaml: 'format: 3\nname: Team plan\n' }]);
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, WS))).toBe(`workflow:${uid('wf-imported')}`);
  });

  it('Error — a file too large is not read and nothing is sent', async () => {
    const { target, transport } = await draw([[SUPPLIER]]);
    (target.querySelector('[data-testid=workflows-tree] > .tree-line .tree-action') as HTMLButtonElement).click();
    await flush();
    pickerAnswers(new File([new Uint8Array(1_048_577)], 'big.workflow.yaml'));
    (document.querySelector('[role=menuitem]') as HTMLButtonElement).click();
    await flush();
    expect(transport.sentOf('workflows.import')).toHaveLength(0);
    expect(clean(target.querySelector('[role=alert]')?.textContent)).toBe('This file is too large to be a workflow.');
  });

  it("No workflows: no Workflows row, and the workspace's ⋯ menu offers Import workflow…", async () => {
    const { app } = await appWith((t) =>
      t
        .on('service.hello', ok(hello(LOCAL, R1_GROUPS)))
        .on('workspaces.list', ok([{ id: WS, name: 'Q3 supplier review', created_at: '2026-01-20T09:30:02.114Z', own_folder_place_id: uid('p'), state: 'active' }]))
        .on('workflows.list', ok({ items: [], next_cursor: null })),
    );
    const target = mountWith(WorkspaceTree, { backends: [app.local] }, app);
    await flush();
    (target.querySelector('.tree-toggle') as HTMLButtonElement).click();
    await flush();
    expect(target.querySelector('[data-testid=workflows-tree]')).toBeNull();
    (target.querySelector('.tree-node .tree-action') as HTMLButtonElement).click();
    await flush();
    expect(items()).toContain('Import workflow…');
  });
});
