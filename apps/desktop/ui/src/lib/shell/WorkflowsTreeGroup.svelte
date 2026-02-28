<script lang="ts">
  // The Workflows row under a workspace (ScreensModule.md SM-WF-1 to SM-WF-5). It is drawn only while the
  // workspace has a saved workflow. Choosing its label opens the Workflows screen; its arrow, and Right/Left
  // on the row, unfold and fold it, kept between starts as the Knowledge row is. Unfolded, it lists one row per
  // saved workflow by name; a row opens `workflow:<workflow id>`. The list is read when the tree draws the
  // workspace and again whenever the workspace's revision changes (`workspace_changed`). A workflow row's ⋯
  // and right-click menu starts the screen's own actions; the group's menu holds **Import workflow…** and
  // **Workflows in linked repositories…**.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-WF-1
  // spec: ordin-desktop/components/ScreensModule#SM-WF-2
  // spec: ordin-desktop/components/ScreensModule#SM-WF-3
  // spec: ordin-desktop/components/ScreensModule#SM-WF-4
  import type { CommandOutcome, ResultOf } from '../backend/backend';
  import { answers } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/sprite';
  import type { ServiceError, WorkflowSummary } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import { requestWorkflowAction, type WorkflowAction } from '../views/authoring/workflow.svelte';
  import ConfirmDialog from '../views/ConfirmDialog.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { appOrNull } from '../views/fixed/util';
  import { openScreen } from './open-item';
  import { ScreenAreaState } from './screen-area.svelte';
  import { makeKey, SCREEN_IDS } from './screens';
  import { importWorkflowFile, pickWorkflowFile } from './workflow-import';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    /** The workflow whose ⋯ menu is open when drawn (a preview or a test); `''` is the group's own menu. */
    initialMenu?: string | null;
  }
  let { backend, workspaceId, initialMenu = null }: Props = $props();

  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  const key = `${backend.id}:${workspaceId}`;
  let open = $state(app?.prefs.workflowsUnfolded().includes(key) ?? false);
  let workflows = $state.raw<WorkflowSummary[]>([]);
  let error = $state<ServiceError | null>(null);
  let importError = $state<ServiceError | null>(null);
  let importTooLarge = $state<string | null>(null);
  // svelte-ignore state_referenced_locally
  let menuFor = $state<string | null>(initialMenu);
  const revision = $derived(backend.workspaceRevision(workspaceId));
  const canImport = $derived(answers(backend, 'workflows.import'));
  // **Workflows in linked repositories…** opens the screen of SM-WF-12.
  const canFind = $derived(answers(backend, 'workflows.list_in_repositories'));
  const local = $derived(backend.kind === 'local');

  /** Every page of `workflows.list`; a workflow not saved yet is listed with a mark (SM-WF-2, amended 2026-02-28). */
  async function load(): Promise<void> {
    const all: WorkflowSummary[] = [];
    let cursor: string | null = null;
    do {
      const out: CommandOutcome<ResultOf<'workflows.list'>> = await backend.handle.call('workflows.list', { workspace_id: workspaceId, cursor });
      if (out.kind === 'error') {
        error = out.error;
        return;
      }
      all.push(...out.result.items);
      cursor = out.result.next_cursor ?? null;
    } while (cursor !== null);
    error = null;
    workflows = all.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }));
    // SM-OS-3: a workflow removed elsewhere closes its tabs once the complete list no longer has it.
    app?.screens.closeMissing(ScreenAreaState.scope(backend.id, workspaceId), 'workflow', all.map((w) => w.workflow_id));
  }

  // Read when the workspace is drawn, and again on each revision (SM-WF-2).
  $effect(() => {
    void revision;
    void load();
  });

  function toggle(): void {
    open = !open;
    if (app === null) return;
    const kept = app.prefs.workflowsUnfolded().filter((k) => k !== key);
    app.prefs.setWorkflowsUnfolded(open ? [...kept, key] : kept);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.target !== event.currentTarget) return;
    if ((event.key === 'ArrowRight' && !open) || (event.key === 'ArrowLeft' && open)) {
      event.preventDefault();
      toggle();
    }
  }

  function openGroup(): void {
    if (app !== null) openScreen(app, backend.id, workspaceId, SCREEN_IDS.workflows);
  }

  function openWorkflow(w: WorkflowSummary, action: WorkflowAction | null = null): void {
    menuFor = null;
    if (action !== null) requestWorkflowAction(w.workflow_id, action);
    if (app !== null) openScreen(app, backend.id, workspaceId, makeKey('workflow', w.workflow_id), { title: w.name });
  }

  function startImport(): void {
    menuFor = null;
    pickWorkflowFile((file) => {
      void importWorkflowFile(app, backend, workspaceId, file).then((refusal) => {
        importError = refusal !== null && 'error' in refusal ? refusal.error : null;
        importTooLarge = refusal !== null && 'tooLarge' in refusal ? refusal.tooLarge : null;
      });
    });
  }

  function openFound(): void {
    menuFor = null;
    if (app !== null) openScreen(app, backend.id, workspaceId, makeKey('workflows-found', workspaceId));
  }

  const origin = (w: WorkflowSummary): string => (w.shared ? t(`signin-kind-${w.shared.host}`) : '');
  const isDraft = (w: WorkflowSummary): boolean => w.state === 'not_saved_yet';
  const rowName = (w: WorkflowSummary): string =>
    isDraft(w) ? t('tree-workflow-draft', { name: w.name }) : w.shared ? t('tree-workflow-shared', { name: w.name, origin: origin(w) }) : t('tree-workflow', { name: w.name });

  // SM-WF-3: the row menu, in the screen's order; each item drawn only when the backend answers its command.
  // A draft has no saved version, so its menu holds only Open (SM-WF-2, amended 2026-02-28).
  const rowItems = (w: WorkflowSummary): Array<{ action: WorkflowAction | null; label: string; icon: IconName; danger?: boolean; separator?: boolean }> =>
    isDraft(w)
      ? [{ action: null, label: 'card-open', icon: 'eye' as const }]
      : [
      answers(backend, 'workflows.start') ? { action: 'run' as const, label: 'workflow-run', icon: 'play' as const } : null,
      { action: null, label: 'card-open', icon: 'eye' as const },
      answers(backend, 'workflows.save') ? { action: 'change' as const, label: 'workflow-change', icon: 'edit' as const } : null,
      answers(backend, 'workflows.duplicate') ? { action: 'duplicate' as const, label: 'workflow-duplicate', icon: 'copy' as const } : null,
      local && answers(backend, 'workflows.export') ? { action: 'export' as const, label: 'workflow-export', icon: 'open' as const } : null,
      // SM-WF-3, amended 2026-02-28: Share… is here too, since the screen has no ⋯ menu (SM-WF-16).
      !w.shared && w.state === 'saved' && answers(backend, 'workflows.share') ? { action: 'share' as const, label: 'workflow-share', icon: 'publish' as const } : null,
      answers(backend, 'workflows.rename') ? { action: 'rename' as const, label: 'workflow-rename', icon: 'edit' as const } : null,
      answers(backend, 'workflows.remove') ? { action: 'remove' as const, label: 'workflow-remove', icon: 'remove' as const, danger: true, separator: true } : null,
    ].filter((x) => x !== null);

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }

  function menuKey(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.key !== 'Escape') return;
    event.preventDefault();
    menuFor = null;
  }

  // SM-WF-21, SM-WF-22: every workflow at once, from the group's own menu.
  // spec: ordin-desktop/components/ScreensModule#SM-WF-21
  // spec: ordin-desktop/components/ScreensModule#SM-WF-22
  const exportable = $derived(workflows.filter((w) => !isDraft(w) && w.latest_version != null));
  const canExportAll = $derived(local && exportable.length > 0 && answers(backend, 'workflows.export') && answers(backend, 'files.save_exports'));
  const canRemoveAll = $derived(workflows.length > 0 && answers(backend, 'workflows.remove'));
  let allStatus = $state<string | null>(null);
  let allError = $state<ServiceError | null>(null);
  let confirmRemoveAll = $state(false);
  let busyAll = $state(false);

  async function exportAll(): Promise<void> {
    menuFor = null;
    allStatus = null;
    allError = null;
    const files: Array<{ file_name: string; text: string }> = [];
    for (const w of exportable) {
      const out = await backend.handle.call('workflows.export', { workflow_id: w.workflow_id, version: w.latest_version as number });
      if (out.kind === 'error') return void (allError = out.error);
      files.push({ file_name: out.result.file_name, text: out.result.yaml });
    }
    const saved = await backend.handle.call('files.save_exports', { files });
    if (saved.kind === 'error') {
      if (saved.error.code !== 'DSK_DIALOG_CANCELLED') allError = saved.error;
      return;
    }
    allStatus = t('workflow-export-all-done', { count: saved.result.saved, folder: saved.result.folder });
  }

  async function removeAll(): Promise<void> {
    if (busyAll) return;
    busyAll = true;
    allStatus = null;
    allError = null;
    let left = 0;
    for (const w of [...workflows]) {
      const out = await backend.handle.call('workflows.remove', { workflow_id: w.workflow_id, confirmed: true });
      if (out.kind === 'error') {
        left++;
        allError ??= out.error;
      }
    }
    busyAll = false;
    confirmRemoveAll = false;
    if (left > 0) allStatus = t('workflow-remove-all-left', { left });
    await load();
  }

  const groupMenu = $derived(canImport || canFind || canExportAll || canRemoveAll);
</script>

<!-- Drawn while the workspace has a workflow, and when the list could not be read, so the error shows. -->
{#if workflows.length > 0 || error !== null}
  <div role="treeitem" aria-selected="false" aria-expanded={open} tabindex="-1" class="tree-leaf" data-testid="workflows-tree" {onkeydown}>
    <div class="tree-line">
      <button type="button" class="tree-toggle" class:open tabindex="-1" data-testid="workflows-tree-toggle" aria-label={open ? t('rail-collapse-all') : t('rail-expand')} title={open ? t('rail-collapse-all') : t('rail-expand')} onclick={toggle}>
        <Icon name="chev" size="twist" />
      </button>
      <button type="button" class="tree-row leaf" onclick={openGroup} oncontextmenu={(e) => { if (!groupMenu) return; e.preventDefault(); menuFor = ''; }}><span class="icon-tile"><Icon name="crew" /></span><span class="tree-name">{t('tree-workflows')}</span></button>
      {#if groupMenu}
        <span class="tree-actions" class:shown={menuFor === ''}>
          <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === ''} aria-label={t('more-actions-for', { name: t('tree-workflows') })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === '' ? null : '')}><Icon name="more" /></button>
        </span>
        {#if menuFor === ''}
          <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: t('tree-workflows') })} onkeydown={menuKey} use:focusFirst>
            {#if canImport}<button type="button" role="menuitem" onclick={startImport}><Icon name="plus" />{t('workflow-import')}</button>{/if}
            {#if canFind}<button type="button" role="menuitem" onclick={openFound}><Icon name="search" />{t('workflow-found')}</button>{/if}
            {#if canExportAll}<button type="button" role="menuitem" onclick={() => void exportAll()}><Icon name="open" />{t('workflow-export-all')}</button>{/if}
            {#if canRemoveAll}<hr /><button type="button" role="menuitem" class="danger" onclick={() => { menuFor = null; confirmRemoveAll = true; }}><Icon name="remove" />{t('workflow-remove-all')}</button>{/if}
          </div>
        {/if}
      {/if}
    </div>
    <ErrorLine {error} onretry={() => void load()} />
    <ErrorLine error={importError} />
    {#if allStatus !== null}<p class="all-status" role="status">{allStatus}</p>{/if}
    <ErrorLine error={allError} />
    {#if importTooLarge !== null}<p class="problem" role="alert">{importTooLarge}</p>{/if}
    {#if open}
      <div role="group" class="tree-group">
        {#each workflows as w (w.workflow_id)}
          <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf" data-testid="workflows-tree-row">
            <div class="tree-line">
              <button type="button" class="tree-row leaf tree-workflow" aria-label={rowName(w)} title={w.shared ? t('workflow-shared-in', { origin: origin(w), repository: w.shared.repository, folder: w.shared.folder }) : undefined} onclick={() => openWorkflow(w)} oncontextmenu={(e) => { e.preventDefault(); menuFor = w.workflow_id; }}><span class="icon-tile" data-tint="crew"><Icon name="keptcrew" /></span><span class="tree-name">{w.name}</span>{#if isDraft(w)}<span class="draft-mark" data-testid="workflows-tree-draft">{t('tree-workflow-draft-mark')}</span>{/if}</button>
              <span class="tree-actions" class:shown={menuFor === w.workflow_id}>
                <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === w.workflow_id} aria-label={t('more-actions-for', { name: w.name })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === w.workflow_id ? null : w.workflow_id)}><Icon name="more" /></button>
              </span>
              {#if menuFor === w.workflow_id}
                <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: w.name })} onkeydown={menuKey} use:focusFirst>
                  {#each rowItems(w) as item (item.label)}
                    {#if item.separator}<hr />{/if}
                    <button type="button" role="menuitem" class:danger={item.danger} onclick={() => openWorkflow(w, item.action)}><Icon name={item.icon} />{t(item.label)}</button>
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

{#if confirmRemoveAll}
  <ConfirmDialog
    title={t('workflow-remove-all-title', { count: workflows.length })}
    body={t('workflow-remove-all-body')}
    verb={t('workflow-remove-all-confirm')}
    initialFocus="cancel"
    onconfirm={() => void removeAll()}
    oncancel={() => (confirmRemoveAll = false)}
  />
{/if}

<style>
  .all-status {
    font-size: 13px;
    margin: 2px 0 2px calc(2px + 28px + 23px);
  }
  /* The arrow sits in the space the row's padding leaves before its icon, as on the Knowledge row. */
  .tree-toggle {
    position: absolute;
    inset-inline-start: 16px;
    z-index: 1;
    inline-size: 18px;
    block-size: 18px;
    min-height: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: none;
    color: var(--color-text-muted);
    border-radius: var(--radius-sm);
    padding: 0;
  }
  .tree-toggle:hover {
    background: var(--color-line);
  }
  .tree-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tree-group {
    display: flex;
    flex-direction: column;
  }
  .tree-workflow {
    padding-inline-start: calc(2px + 28px + 23px);
  }
  .draft-mark {
    margin-inline-start: 6px;
    color: var(--color-text-muted);
    font-size: 12px;
    white-space: nowrap;
  }
  .problem {
    color: var(--color-danger);
    font-size: 13px;
    margin: 2px 0 2px calc(2px + 28px + 23px);
  }
</style>
