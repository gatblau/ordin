<script lang="ts">
  // The person's workspaces as one WAI-ARIA tree, never folded behind a menu. A group appears under a
  // workspace only when the backend answers its commands (SM-UP-1). Each connected server is a group
  // below, under its display name.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-UP-1
  // spec: ordin-desktop/components/ScreensModule#SM-AW-1
  // spec: ordin-desktop/components/ScreensModule#SM-CG-1
  import { onMount } from 'svelte';

  import { answers, answersAll } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/sprite';
  import { registerActionHandler } from '../search/actions';
  import type { BackendState } from '../store/backend-state.svelte';
  import { ADD_TO_WORKSPACE_SCREEN } from '../views/add/add-model.svelte';
  import { lifecycleOf } from '../views/workspaces/lifecycle.svelte';
  import { autonomySwitchOf } from '../views/principles/autonomy-switch.svelte';
  import RenameWorkspace from '../views/workspaces/RenameWorkspace.svelte';
  import { REGISTER_READS } from '../views/register/register-model';
  import { getApp } from './context';
  import AgentsTreeGroup from './AgentsTreeGroup.svelte';
  import ArchitectureTreeGroup from './ArchitectureTreeGroup.svelte';
  import CodeTreeGroup from './CodeTreeGroup.svelte';
  import { workspacesWithCode } from './code-tree.svelte';
  import DashboardsTreeGroup from './DashboardsTreeGroup.svelte';
  import DocumentsTreeGroup from './DocumentsTreeGroup.svelte';
  import KnowledgeGroup from './KnowledgeGroup.svelte';
  import MinutesTreeGroup from './MinutesTreeGroup.svelte';
  import { openScreen } from './open-item';
  import { SCREEN_IDS } from './screens';
  import TeamActivityTreeRow from './TeamActivityTreeRow.svelte';
  import WorkflowsTreeGroup from './WorkflowsTreeGroup.svelte';
  import { importWorkflowFile, pickWorkflowFile } from './workflow-import';
  import ErrorLine from '../views/ErrorLine.svelte';
  import type { ServiceError, WorkspaceFunction } from '../service-api/types.gen';
  import WorkspaceFunctionsMenu from './WorkspaceFunctionsMenu.svelte';
  import { functionsOf, showsFunction } from './workspace-functions.svelte';
  import WorkspaceShareMark from './WorkspaceShareMark.svelte';
  import { sharingOffered, WorkspaceShare } from './workspace-share.svelte';

  interface Props {
    /** The stores to list: the local one first, then each server's. */
    backends: BackendState[];
  }
  let { backends }: Props = $props();

  const app = getApp();

  // The groups under a workspace, the commands each one needs (the rail never invents an entry) and the
  // icon each draws (cross-cutting/VisualDesign.md V8; Knowledge and What Ordin remembers in the memory tint).
  // Documents is drawn by DocumentsTreeGroup, before these (SM-RL-1).
  const GROUPS: ReadonlyArray<{ screen: string; label: string; commands: readonly string[]; icon: IconName; function?: WorkspaceFunction }> = [
    { screen: SCREEN_IDS.workflows, label: 'tree-workflows', commands: ['workflows.list'], icon: 'crew' },
    { screen: SCREEN_IDS.dashboards, label: 'tree-dashboards', commands: ['dashboards.list'], icon: 'chart' },
    { screen: SCREEN_IDS.email, label: 'tree-email', commands: ['mail.list_messages'], icon: 'mail', function: 'email' },
    { screen: SCREEN_IDS.telegram, label: 'tree-telegram', commands: ['telegram.links'], icon: 'chat', function: 'telegram' },
    { screen: SCREEN_IDS.slack, label: 'tree-slack', commands: ['slack.links'], icon: 'chat', function: 'slack' },
    { screen: SCREEN_IDS.running, label: 'tree-running', commands: ['workspaces.tree'], icon: 'run' },
  ];

  const offeredIn = (backend: BackendState, workspaceId: string, g: (typeof GROUPS)[number]): boolean =>
    answersAll(backend, g.commands) && (g.function === undefined || showsFunction(backend, workspaceId, g.function));

  // The workspace row's ⋯ menu (`tree-add`): the workspace whose menu is open.
  let menuFor = $state<string | null>(null);

  // SM-TW-1 and SM-TW-13 (amended January 2026, user decision; Approved by the user January 2026): actions
  // on a workspace live in its ⋯ menu (and on a right-click of its row), never as controls on the row. The
  // menu offers **Share with your team…** on a workspace that is not a team workspace, and **Shared with
  // your team** and **Leave the team workspace** on one that is; the row keeps only a team icon.
  // spec: ordin-desktop/components/ScreensModule#SM-TW-1
  // spec: ordin-desktop/components/ScreensModule#SM-TW-13
  function openMenu(backend: BackendState, workspaceId: string): void {
    const key = nodeKey(backend, workspaceId);
    menuFor = menuFor === key ? null : key;
    if (menuFor !== null) readCarrier(backend, workspaceId);
  }

  function contextMenu(event: MouseEvent, backend: BackendState, workspaceId: string): void {
    if (!hasMenu(backend)) return;
    event.preventDefault();
    event.stopPropagation();
    menuFor = nodeKey(backend, workspaceId);
    readCarrier(backend, workspaceId);
  }
  // SM-TSV-2: the menu's move and the card's line follow how the workspace is shared now.
  function readCarrier(backend: BackendState, workspaceId: string): void {
    if (sharingOffered(backend)) void shareOf(backend, workspaceId).loadCarrier(app.stores.all());
  }

  // One sharing state per row, kept while the tree is drawn so a dialog outlives the menu that opened it.
  const shares = new Map<string, WorkspaceShare>();
  function shareOf(backend: BackendState, workspaceId: string): WorkspaceShare {
    const key = nodeKey(backend, workspaceId);
    let share = shares.get(key);
    if (share === undefined) {
      share = new WorkspaceShare(backend, workspaceId);
      shares.set(key, share);
    }
    return share;
  }

  function pickShare(share: WorkspaceShare, what: 'sharing' | 'showing' | 'leaving'): void {
    menuFor = null;
    if (what === 'showing') share.showing = !share.showing;
    else share[what] = true;
  }

  // SM-WS-2: Rename…, Archive and Remove workspace… in the same menu, for the local backend's workspaces.
  // spec: ordin-desktop/components/ScreensModule#SM-WS-2
  const lifecycle = (backend: BackendState) => lifecycleOf(backend, app.shell);
  const hasMenu = (backend: BackendState): boolean => {
    const offered = lifecycle(backend).offered;
    return answers(backend, 'workspaces.add_link') || answers(backend, 'workflows.import') || offered.rename || offered.archive || offered.remove || sharingOffered(backend) || principlesOffered(backend) || backend.kind === 'local';
  };

  // SM-AU-2: **Principles…** after **Rename…**, in the ⋯ and right-click menus of a local backend's workspace,
  // only while the app's switch is on. The switch is read when the tree is drawn and follows every change
  // made in Settings › Autonomous decisions.
  // spec: ordin-desktop/components/ScreensModule#SM-AU-2
  const PRINCIPLES_COMMANDS = ['settings.get', 'workspaces.principles', 'workspaces.set_principles', 'workspaces.set_autonomy'] as const;
  const principlesOffered = (backend: BackendState): boolean =>
    backend.kind === 'local' && answersAll(backend, PRINCIPLES_COMMANDS) && autonomySwitchOf(backend.handle).enabled;
  $effect(() => {
    for (const backend of backends) if (backend.kind === 'local' && answersAll(backend, PRINCIPLES_COMMANDS)) void autonomySwitchOf(backend.handle).load();
  });

  // SM-FN-1, SM-FN-3: what each workspace shows, read when it is drawn and on each of its changes.
  // spec: ordin-desktop/components/ScreensModule#SM-FN-3
  $effect(() => {
    for (const backend of backends) for (const w of backend.workspaces) functionsOf(backend, w.id)?.follow(backend.workspaceRevision(w.id));
  });

  function openPrinciples(backend: BackendState, workspaceId: string, name: string): void {
    menuFor = null;
    openScreen(app, backend.id, workspaceId, `${SCREEN_IDS.principles}:${workspaceId}`, { title: t('principles-title', { workspace: name }) });
  }

  // SM-WF-4: **Import workflow…** in the workspace's menu, so a workspace with no workflow (no Workflows row)
  // can import one. A refusal is drawn under the workspace's row.
  // spec: ordin-desktop/components/ScreensModule#SM-WF-4
  // spec: ordin-desktop/components/ScreensModule#SM-WF-5
  let importRefusals = $state<Record<string, { error: ServiceError | null; tooLarge: string | null }>>({});
  function importInto(backend: BackendState, workspaceId: string): void {
    menuFor = null;
    const key = nodeKey(backend, workspaceId);
    pickWorkflowFile((file) => {
      void importWorkflowFile(app, backend, workspaceId, file).then((refusal) => {
        importRefusals[key] = {
          error: refusal !== null && 'error' in refusal ? refusal.error : null,
          tooLarge: refusal !== null && 'tooLarge' in refusal ? refusal.tooLarge : null,
        };
      });
    });
  }

  // SM-CG-8.1: the workspace's Code settings… screen; its instance is the workspace id.
  function openCodeSettings(backend: BackendState, workspaceId: string): void {
    openScreen(app, backend.id, workspaceId, `code-settings:${workspaceId}`);
  }

  function addTo(backend: BackendState, workspaceId: string): void {
    menuFor = null;
    openScreen(app, backend.id, workspaceId, ADD_TO_WORKSPACE_SCREEN);
  }

  // The Actions group of *Search or go to…*: Add documents opens *Add to this workspace* for the workspace in
  // front (step 9, `add_documents`).
  onMount(() => {
    registerActionHandler('add_documents', (workspaceId) => {
      if (workspaceId !== null) openScreen(app, app.shell.openBackend, workspaceId, ADD_TO_WORKSPACE_SCREEN);
    });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FN-1
  function moveInMenu(event: KeyboardEvent & { currentTarget: HTMLElement }): void {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const entries = [...event.currentTarget.querySelectorAll<HTMLElement>('[role^="menuitem"]:not(:disabled)')];
    const at = entries.indexOf(document.activeElement as HTMLElement);
    entries[(at + (event.key === 'ArrowDown' ? 1 : entries.length - 1)) % entries.length]?.focus();
  }

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }

  let expanded = $state<string[]>(app.prefs.expanded(app.shell.openWorkspace === null ? [] : [app.shell.openWorkspace]));
  const nodeKey = (backend: BackendState, workspaceId: string): string => `${backend.id}:${workspaceId}`;

  function toggle(backend: BackendState, workspaceId: string): void {
    const key = nodeKey(backend, workspaceId);
    expanded = expanded.includes(key) ? expanded.filter((k) => k !== key) : [...expanded, key];
    app.prefs.setExpanded(expanded);
    if (expanded.includes(key) && !backend.trees.has(workspaceId)) void backend.loadTree(workspaceId);
  }

  function onkeydown(event: KeyboardEvent, backend: BackendState, workspaceId: string): void {
    // Keys pressed in a control of the row (its ⋯ menu) are that control's own.
    if (event.target !== event.currentTarget) return;
    const open = expanded.includes(nodeKey(backend, workspaceId));
    if (event.key === 'ArrowRight' && !open) toggle(backend, workspaceId);
    else if (event.key === 'ArrowLeft' && open) toggle(backend, workspaceId);
    else if (event.key === 'Enter') app.shell.openWorkspaceTab(backend.id, workspaceId);
    else return;
    event.preventDefault();
  }

  const heading = (backend: BackendState): string =>
    backend.kind === 'local'
      ? ''
      : backend.connection === 'not_connected'
        ? t('rail-server-not-connected', { time: backend.asOf ?? '' })
        : t('rail-server-on', { server: backend.displayName });

  // The version sentence names the side to update (ServerView.older_side).
  const versionLine = (backend: BackendState): string | null =>
    backend.connection !== 'refused_for_version'
      ? backend.connection === 'disconnected'
        ? t('server-ended', { server: backend.displayName })
        : null
      : backend.olderSide === 'desktop'
        ? t('server-version-desktop-older', { server: backend.displayName })
        : t('server-version-server-older', { server: backend.displayName });
</script>

{#snippet groupRow(backend: BackendState, workspaceId: string, group: (typeof GROUPS)[number])}
  {#if group.screen === SCREEN_IDS.workflows}
    <!-- SM-WF-1: the Workflows row, drawn while the workspace has a workflow, unfolds to its workflows. -->
    <WorkflowsTreeGroup {backend} {workspaceId} />
  {:else if group.screen === SCREEN_IDS.dashboards}
    <!-- SM-DB-3: the Dashboards row lists the kept dashboards under it. -->
    {#if showsFunction(backend, workspaceId, 'dashboards')}<DashboardsTreeGroup {backend} {workspaceId} />{/if}
    <!-- SM-MIN-1: Minutes, after Dashboards, only when the backend answers the minutes group. -->
    {#if answers(backend, 'minutes.list') && showsFunction(backend, workspaceId, 'minutes')}<MinutesTreeGroup {backend} {workspaceId} />{/if}
  {:else}
  <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf">
    <button type="button" class="tree-row" onclick={() => openScreen(app, backend.id, workspaceId, group.screen)}><span class="icon-tile"><Icon name={group.icon} /></span>{t(group.label)}</button>
  </div>
  {/if}
{/snippet}

<div role="tree" aria-label={t('rail-workspaces')} class="workspace-tree">
  {#each backends as backend (backend.id)}
    {#if backend.kind === 'server'}
      <!-- A connected server's group draws `remote` before its words (V8, scene `srvTree`). -->
      <p class="server-heading"><span class="icon-tile"><Icon name="remote" /></span>{heading(backend)}</p>
      {@const line = versionLine(backend)}
      {#if line !== null}<p class="server-line">{line}</p>{/if}
    {/if}
    {#each backend.workspaces as workspace (workspace.id)}
      {@const open = expanded.includes(nodeKey(backend, workspace.id))}
      {@const waiting = backend.needsYouCountFor(workspace.id)}
      {@const current = app.shell.openWorkspace === workspace.id && app.shell.openBackend === backend.id}
      {@const share = shareOf(backend, workspace.id)}
      <div
        role="treeitem"
        aria-selected={current}
        aria-expanded={open}
        tabindex="0"
        class="tree-node"
        class:current
        class:on-server={backend.kind === 'server'}
        onkeydown={(e) => onkeydown(e, backend, workspace.id)}
        onclick={() => app.shell.openWorkspaceTab(backend.id, workspace.id)}
        oncontextmenu={(e) => contextMenu(e, backend, workspace.id)}
      >
        <button type="button" class="tree-toggle" class:open tabindex="-1" aria-label={open ? t('rail-collapse-all') : t('rail-expand')} title={open ? t('rail-collapse-all') : t('rail-expand')} onclick={(e) => { e.stopPropagation(); toggle(backend, workspace.id); }}>
          <Icon name="chev" size="twist" />
        </button>
        <span class="icon-tile"><Icon name="ws" /></span>
        <span class="tree-name">{workspace.name}</span>
        {#if waiting > 0}<span class="count" aria-label={t('card-waiting')}>{waiting}</span>{/if}
        <WorkspaceShareMark {backend} {share} workspaceName={workspace.name} part="mark" />
        {#if hasMenu(backend)}
          {@const key = nodeKey(backend, workspace.id)}
          {@const offered = lifecycle(backend).offered}
          <span class="tree-actions" class:shown={menuFor === key}>
            <button type="button" class="tree-action" tabindex="-1" aria-haspopup="menu" aria-expanded={menuFor === key} aria-label={t('more-actions-for', { name: workspace.name })} title={t('more-actions-tip')} onclick={(e) => { e.stopPropagation(); openMenu(backend, workspace.id); }}><Icon name="more" /></button>
          </span>
          {#if menuFor === key}
            <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: workspace.name })} use:focusFirst onclick={(e) => e.stopPropagation()} onkeydown={(e) => { e.stopPropagation(); if (e.key === 'Escape') menuFor = null; else moveInMenu(e); }}>
              {#if answers(backend, 'workspaces.add_link')}<button type="button" role="menuitem" onclick={() => addTo(backend, workspace.id)}><Icon name="plus" />{t('tree-add')}</button>{/if}
              {#if answers(backend, 'workflows.import')}<button type="button" role="menuitem" onclick={() => importInto(backend, workspace.id)}><Icon name="plus" />{t('workflow-import')}</button>{/if}
              {#if sharingOffered(backend) && share.known}
                {#if share.shared}
                  <button type="button" role="menuitem" aria-expanded={share.showing} onclick={() => pickShare(share, 'showing')}><Icon name="crew" />{t('tree-shared')}</button>
                  <!-- SM-TW-SY-3: Pause syncing or Resume syncing after Shared with your team; no confirmation. -->
                  <!-- spec: ordin-desktop/components/ScreensModule#SM-TW-SY-3
                  -->
                  <!-- SM-TW-SY-15: Sync with the team now, disabled with the status line's words as its reason. -->
                  <!-- spec: ordin-desktop/components/ScreensModule#SM-TW-SY-15
                  -->
                  {#if share.syncs && answers(backend, 'team_knowledge.sync_now')}
                    {@const blockedBy = share.syncNowBlockedBy}
                    <button type="button" role="menuitem" data-testid="ws-sync-now" disabled={blockedBy !== null} title={blockedBy !== null ? t(blockedBy) : undefined} onclick={() => { menuFor = null; void share.controller.syncNow(); }}><Icon name="sync" />{t('team-sync-now')}</button>
                  {/if}
                  {#if share.syncs && share.paused && answers(backend, 'team_knowledge.resume_sync')}
                    <button type="button" role="menuitem" onclick={() => { menuFor = null; void share.controller.resumeSync(); }}><Icon name="play" />{t('team-sync-resume')}</button>
                  {:else if share.syncs && answers(backend, 'team_knowledge.pause_sync')}
                    <button type="button" role="menuitem" onclick={() => { menuFor = null; void share.controller.pauseSync(); }}><Icon name="stop" />{t('team-sync-pause')}</button>
                  {/if}
                  <!-- SM-TSV-2: owners only. -->
                  <!-- spec: ordin-desktop/components/ScreensModule#SM-TSV-2
                  -->
                  {#if share.moveOffer !== null}
                    {@const to = share.moveOffer}
                    <button type="button" role="menuitem" onclick={() => { menuFor = null; share.moving = to; }}><Icon name="publish" />{t(to === 'to_server' ? 'team-ws-move-to-server' : 'team-ws-move-to-repository')}</button>
                  {/if}
                  <button type="button" role="menuitem" onclick={() => pickShare(share, 'leaving')}><Icon name="remove" />{t('team-ws-leave')}</button>
                {:else}
                  <button type="button" role="menuitem" onclick={() => pickShare(share, 'sharing')}><Icon name="publish" />{t('tree-share')}</button>
                {/if}
              {/if}
              <!-- SM-CG-8.1: Code settings… in a workspace that links a code repository. -->
              <!-- spec: ordin-desktop/components/ScreensModule#SM-CG-8
              -->
              {#if workspacesWithCode.has(workspace.id) && answersAll(backend, ['workspaces.code_settings', 'workspaces.set_workflow_commit'])}<button type="button" role="menuitem" onclick={() => { menuFor = null; openCodeSettings(backend, workspace.id); }}><Icon name="info" />{t('code-settings')}</button>{/if}
              {#if offered.rename}<button type="button" role="menuitem" onclick={() => { menuFor = null; lifecycle(backend).startRename(workspace.id); }}><Icon name="edit" />{t('ws-rename')}</button>{/if}
              {#if principlesOffered(backend)}<button type="button" role="menuitem" onclick={() => openPrinciples(backend, workspace.id, workspace.name)}><Icon name="info" />{t('tree-principles')}</button>{/if}
              {#if functionsOf(backend, workspace.id) !== null}<WorkspaceFunctionsMenu functions={functionsOf(backend, workspace.id)!} team={share.shared} />{/if}
              {#if offered.archive}<button type="button" role="menuitem" onclick={() => { menuFor = null; void lifecycle(backend).archive(workspace); }}><Icon name="fold" />{t('ws-archive')}</button>{/if}
              {#if offered.remove}<button type="button" role="menuitem" onclick={() => { menuFor = null; void lifecycle(backend).askBin(workspace, 'rail'); }}><Icon name="bin" />{t('ws-remove')}</button>{/if}
            </div>
          {/if}
        {/if}
      </div>
      <WorkspaceShareMark {backend} {share} workspaceName={workspace.name} part="panels" />
      {@const refusal = importRefusals[nodeKey(backend, workspace.id)]}
      {#if refusal !== undefined}
        <ErrorLine error={refusal.error} />
        {#if refusal.tooLarge !== null}<p class="import-problem" role="alert">{refusal.tooLarge}</p>{/if}
      {/if}
      {#if lifecycle(backend).renaming === workspace.id}<RenameWorkspace model={lifecycle(backend)} {workspace} />{/if}
      {#if open}
        <div role="group" class="tree-group" class:on-server={backend.kind === 'server'}>
          {#if answers(backend, 'files.list_folder')}<DocumentsTreeGroup {backend} workspaceId={workspace.id} />{/if}
          <!-- SM-CG-1: Code, after Documents, while the workspace links a code repository and Code is shown. -->
          {#if answersAll(backend, ['workspaces.links', 'projects.for_place', 'files.list_folder'])}<CodeTreeGroup {backend} workspaceId={workspace.id} />{/if}
          {#if answers(backend, 'agents.list') && showsFunction(backend, workspace.id, 'agents')}<AgentsTreeGroup {backend} workspaceId={workspace.id} />{/if}
          <!-- SM-RG-11: Architecture, after Agents, when the build has the register and the workspace shows it (SM-FN-3). -->
          {#if answersAll(backend, REGISTER_READS) && showsFunction(backend, workspace.id, 'architecture')}<ArchitectureTreeGroup {backend} workspaceId={workspace.id} />{/if}
          {#each GROUPS.filter((g) => offeredIn(backend, workspace.id, g)) as group (group.screen)}
            {@render groupRow(backend, workspace.id, group)}
          {/each}
          <!-- SM-TW-7: Team activity sits after Running now and before Knowledge. -->
          <TeamActivityTreeRow {backend} workspaceId={workspace.id} />
          <!-- SM-KG-1: Knowledge, last, with the wiki and the memory in it. -->
          {#if showsFunction(backend, workspace.id, 'knowledge')}<KnowledgeGroup {backend} workspaceId={workspace.id} />{/if}
        </div>
      {/if}
    {/each}
  {/each}
</div>

<style>
  /* The tree (cross-cutting/VisualDesign.md V6 "Tree row"; scenes `tree`, `catchup`, `srvTree`). */
  .workspace-tree {
    display: flex;
    flex-direction: column;
    font-size: 14px;
  }
  .tree-node {
    display: flex;
    align-items: center;
    gap: 5px;
    min-height: 30px;
    padding: 2px 6px 2px 2px;
    border-radius: var(--radius-row);
    border: 1px solid transparent;
    cursor: pointer;
    outline: none;
    position: relative;
  }
  .tree-node:hover {
    background: var(--color-chip);
  }
  .tree-node.current {
    border-color: var(--color-accent);
    background: var(--color-accent-soft);
    font-weight: 700;
  }
  .tree-node:focus-visible {
    outline: 3px solid var(--color-focus);
    outline-offset: -2px;
  }
  .tree-toggle {
    inline-size: 18px;
    block-size: 18px;
    min-height: 0;
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: none;
    color: var(--color-text-muted);
    border-radius: var(--radius-sm);
    padding: 0;
    font-size: 14px;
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
  .import-problem {
    color: var(--color-danger);
    font-size: 13px;
    margin: 2px 0 2px calc(2px + 18px + 5px);
  }
  /* A server is a row of the tree at the workspaces' level, its workspaces one level in (scene `srvTree`). */
  .server-heading {
    display: flex;
    align-items: center;
    gap: 5px;
    min-height: 30px;
    padding: 2px 6px 2px calc(2px + 18px + 5px);
    font-size: 14px;
    color: var(--color-text);
  }
  .tree-node.on-server {
    padding-inline-start: calc(2px + 14px);
  }
  .tree-group.on-server :global(.tree-row) {
    padding-inline-start: calc(2px + 28px + 23px);
  }
  .server-line {
    font-size: 12px;
    color: var(--color-text-muted);
  }
</style>
