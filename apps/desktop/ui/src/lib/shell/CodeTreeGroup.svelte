<script lang="ts">
  // The Code group under a workspace (closes G-SW-2): drawn after Documents while the workspace links a code
  // repository. Its row opens Changes waiting for the first repository; under it, one row per repository
  // opens to its folders and files. A file row opens the code editor. Actions live in each row's ⋯ menu and
  // on a right-click (11 §4, UX-A22).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CG-1
  // spec: ordin-desktop/components/ScreensModule#SM-CG-2
  // spec: ordin-desktop/components/ScreensModule#SM-CG-3
  // spec: ordin-desktop/components/ScreensModule#SM-CG-4
  // spec: ordin-desktop/components/ScreensModule#SM-CG-5
  // spec: ordin-desktop/components/ScreensModule#SM-CG-6
  // spec: ordin-desktop/components/ScreensModule#SM-CT-1
  // spec: ordin-desktop/components/ScreensModule#SM-CT-2
  // spec: ordin-desktop/components/ScreensModule#SM-CT-3
  // spec: ordin-desktop/components/ScreensModule#SM-TM-1
  // spec: ordin-desktop/components/ScreensModule#SM-RST-5
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-1
  import { onMount, tick, untrack } from 'svelte';

  import { answers } from '../backend/groups';
  import { askOrdin, canAsk } from '../blocks/ask';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import { codeFileIcon, codeFileTint } from '../icons/kinds';
  import type { IconName } from '../icons/sprite';
  import type { FileEntry, Ide, ServiceError, SourceLink } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import ConfirmDialog from '../views/ConfirmDialog.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { focusChangesOn } from '../views/engineering/changes-focus';
  import { ENGINEERING_SCREENS } from '../views/engineering/register';
  import { OpenInIdeModel } from '../views/engineering/open-in-ide.svelte';
  import { openCommitPane } from '../views/engineering/commit-pane.svelte';
  import { firstRepositoryOf } from '../views/engineering/terminal-run.svelte';
  import { appOrNull } from '../views/fixed/util';
  import NewCodingTaskDialog from './NewCodingTaskDialog.svelte';
  import { CodeTreeModel, GIT_COLOUR, GIT_LETTER, codeReveal, editedFiles, foldersAbove, gitState, type CodeRepository, type GitMark } from './code-tree.svelte';
  import { openScreen } from './open-item';
  import { makeKey, SCREEN_IDS } from './screens';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    model?: CodeTreeModel;
    ide?: OpenInIdeModel;
    initiallyOpen?: boolean;
  }
  let { backend, workspaceId, model: given, ide: givenIde, initiallyOpen = false }: Props = $props();

  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  const model = given ?? new CodeTreeModel(backend.handle, workspaceId);
  // svelte-ignore state_referenced_locally
  const ides = givenIde ?? new OpenInIdeModel(backend.handle);
  // svelte-ignore state_referenced_locally
  let open = $state(initiallyOpen);
  let menuFor = $state<string | null>(null);
  let startingTask = $state(false);
  const offersTask = $derived(answers(backend, 'ordin.send_message'));
  /** The repositories and folders unfolded, by `<place id>:<folder>`. */
  let unfolded = $state<string[]>([]);
  let ideError = $state<ServiceError | null>(null);
  let copyNotice = $state('');
  let removing = $state<SourceLink | null>(null);
  let actionError = $state<ServiceError | null>(null);
  const offersCheck = $derived(canAsk(backend));
  const offersRemove = $derived(answers(backend, 'workspaces.remove_link'));
  const offersIde = $derived(answers(backend, 'projects.ides') && answers(backend, 'projects.open_in_ide'));
  const revision = $derived(backend.workspaceRevision(workspaceId));

  onMount(() => {
    if (offersIde && givenIde === undefined) void ides.load();
  });
  $effect(() => {
    void revision;
    if (given === undefined) void model.load();
  });

  // SM-CT-3: the Git state is read again after a save or a commit elsewhere, and when the window regains focus.
  let seenGit = gitState.revision;
  $effect(() => {
    const now = gitState.revision;
    if (now === seenGit) return;
    seenGit = now;
    void model.refreshStatus();
  });
  // SM-FBR-1: a change on disk in a repository's place (a coding run writing, a save) reads the repository
  // again: the folders shown, the branch on its row, its marks.
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-1
  const seenPlace = new Map<string, number>();
  $effect(() => {
    for (const repo of model.repositories) {
      const placeId = repo.link.place_id ?? '';
      if (placeId === '') continue;
      const rev = backend.placeChanges.get(placeId)?.rev ?? 0;
      const seen = seenPlace.get(placeId);
      seenPlace.set(placeId, rev);
      if (seen === undefined || seen === rev) continue;
      const folders = backend.placeChanges.get(placeId)?.folders ?? [];
      void untrack(() => model.placeChanged(placeId, folders));
    }
  });
  // SM-TB-2: Show in Code unfolds the group, the repository and each folder above the file, then selects its row.
  let selected = $state<string | null>(null);
  let seenReveal = codeReveal.revision;
  $effect(() => {
    const now = codeReveal.revision;
    if (now === seenReveal) return;
    seenReveal = now;
    void reveal(codeReveal.placeId, codeReveal.path);
  });
  async function reveal(placeId: string, path: string): Promise<void> {
    if (!model.repositories.some((r) => r.link.place_id === placeId)) return;
    open = true;
    for (const folder of ['', ...foldersAbove(path)]) {
      const key = `${placeId}:${folder}`;
      if (!unfolded.includes(key)) unfolded = [...unfolded, key];
      await model.list(placeId, folder);
    }
    selected = `${placeId}:${path}`;
    await tick();
    const row = document.querySelector<HTMLElement>(`[data-code-row="${CSS.escape(selected)}"]`);
    row?.scrollIntoView?.({ block: 'nearest' });
    row?.focus();
  }
  // SM-CT-3: a file with unsaved edits in an open editor is drawn as changed, and so are its folders.
  function gitOf(repo: CodeRepository, placeId: string, path: string): GitMark | undefined {
    return repo.gitByFile.get(path) ?? (editedFiles.has(`${placeId}:${path}`) ? 'modified' : undefined);
  }
  function folderChanged(repo: CodeRepository, placeId: string, folder: string): boolean {
    if (repo.changedFolders.has(folder)) return true;
    const prefix = `${placeId}:${folder}/`;
    for (const key of editedFiles) if (key.startsWith(prefix)) return true;
    return false;
  }

  const first = $derived(model.repositories.find((r) => r.project !== null) ?? null);
  // SM-TM-3: Ctrl+` falls back to the first repository under Code when no repository's screen is in front.
  $effect(() => {
    const projectId = first?.project?.id ?? null;
    if (projectId === null) firstRepositoryOf.delete(workspaceId);
    else firstRepositoryOf.set(workspaceId, projectId);
  });

  function show(key: string): void {
    menuFor = null;
    if (app !== null) openScreen(app, backend.id, workspaceId, key);
  }
  const changesOf = (projectId: string): string => makeKey(ENGINEERING_SCREENS.changesWaiting, projectId);
  const terminalOf = (projectId: string): string => makeKey(ENGINEERING_SCREENS.terminal, projectId);
  const settingsOf = (projectId: string): string => makeKey(ENGINEERING_SCREENS.projectSettings, projectId);
  const editorOf = (projectId: string, path: string): string => makeKey(ENGINEERING_SCREENS.codeEditor, `${projectId}:${path}`);
  // SM-CG-5.2: a repository's Markdown file opens as a document, on its repository's place.
  const documentOf = (placeId: string, path: string): string => makeKey(SCREEN_IDS.document, `${placeId}:${path}`);
  const isMarkdown = (path: string): boolean => /\.md$/i.test(path);

  // SM-CP-9: Commit… after Review changes, in the Code group's and each repository row's menu; it opens the
  // Commit pane for the repository (SM-CP-1).
  // spec: ordin-desktop/components/ScreensModule#SM-CP-9
  function commitOn(projectId: string): void {
    menuFor = null;
    openCommitPane(backend.id, workspaceId, projectId);
  }

  // SM-CG-3: Review changes on a file opens Changes waiting at the file's first entry.
  function reviewFile(projectId: string, path: string): void {
    focusChangesOn(projectId, path);
    show(changesOf(projectId));
  }

  // SM-CG-6: the question goes to the open workspace's conversation as if typed; focus moves to the messages.
  async function checkAgainstDocuments(): Promise<void> {
    menuFor = null;
    if (app !== null) {
      app.shell.openWorkspaceTab(backend.id, workspaceId);
      if (app.shell.narrow) app.shell.conversationOverlayOpen = true;
    }
    const out = await askOrdin(backend, workspaceId, t('code-check-question'));
    actionError = out.kind === 'error' ? out.error : null;
    if (out.kind === 'error') return;
    await tick();
    const list = document.querySelector<HTMLElement>('.conversation-scroll');
    if (list !== null) {
      if (!list.hasAttribute('tabindex')) list.setAttribute('tabindex', '-1');
      list.focus();
    }
  }

  // SM-CG-1: Remove [repository] from this workspace…, after the confirmation (11 §5.5, UX-A57).
  function askRemove(link: SourceLink): void {
    menuFor = null;
    removing = link;
  }
  async function confirmRemove(): Promise<void> {
    const link = removing;
    removing = null;
    if (link === null) return;
    const out = await backend.handle.call('workspaces.remove_link', { source_link_id: link.id });
    if (out.kind === 'error') {
      actionError = out.error;
      return;
    }
    actionError = null;
    // 11 §4: removing the repository closes its engineering screens.
    const project = model.repositories.find((r) => r.link.id === link.id)?.project ?? null;
    if (project !== null) app?.screens.closeWhere((key) => key.endsWith(`:${project.id}`) || key.includes(`:${project.id}:`));
    app?.shell.announce(t('remove-link-done', { name: link.display_name }));
    await model.load();
  }

  // SM-CG-1: choosing Code opens Changes waiting for its first repository and unfolds the group.
  // SM-CG-10 (amends SM-CG-1): choosing Code folds and unfolds the group only; Changes waiting opens from
  // a repository's menu.
  // spec: ordin-desktop/components/ScreensModule#SM-CG-10
  function chooseCode(): void {
    open = !open;
  }

  async function toggle(placeId: string, folder: string): Promise<void> {
    const key = `${placeId}:${folder}`;
    if (unfolded.includes(key)) {
      unfolded = unfolded.filter((k) => k !== key);
      return;
    }
    unfolded = [...unfolded, key];
    await model.list(placeId, folder);
  }

  // SM-CG-4: nothing is written to the conversation; the notice or the refusal is a polite status line.
  async function openIn(choice: Ide, projectId: string, path: string | null, name: string): Promise<void> {
    menuFor = null;
    const notice = t('open-in-ide-opened', { name, ide: choice.name });
    const opened = await ides.open(choice, projectId, path, notice);
    ideError = opened ? null : ides.error;
    if (opened) app?.shell.announce(notice);
  }

  async function copyPath(text: string): Promise<void> {
    menuFor = null;
    try {
      await navigator.clipboard.writeText(text);
      copyNotice = text;
    } catch {
      copyNotice = '';
    }
  }

  function hostIcon(repo: CodeRepository): IconName {
    const where = repo.link.origin_location.toLowerCase();
    if (where.includes('github.com')) return 'gh';
    if (where.includes('gitlab')) return 'gl';
    return 'project';
  }
  const join = (root: string, path: string): string => (path === '' ? root : `${root.replace(/[\\/]+$/, '')}/${path}`);
  const indent = (depth: number): string => `padding-inline-start: calc(2px + 28px + ${23 + depth * 14}px)`;

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }
  function menuKey(event: KeyboardEvent): void {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    menuFor = null;
  }
  function contextMenu(event: MouseEvent, key: string): void {
    event.preventDefault();
    event.stopPropagation();
    menuFor = key;
  }
</script>

{#snippet ideItems(projectId: string, path: string | null, name: string)}
  {#if offersIde}
    {#each ides.ides as choice (choice.id)}
      <button type="button" role="menuitem" onclick={() => void openIn(choice, projectId, path, name)}><Icon name="open" />{t('open-in-ide', { ide: choice.name })}</button>
    {/each}
  {/if}
{/snippet}

{#snippet menuButton(key: string, name: string, terminalFor: string | null = null)}
  <span class="tree-actions" class:shown={menuFor === key}>
    <!-- SM-TM-1: a repository row's Open terminal beside its ⋯, shown with the row's actions. -->
    {#if terminalFor !== null}<button type="button" class="tree-action" data-testid="row-open-terminal" aria-label={t('code-open-terminal')} title={t('code-open-terminal')} onclick={() => show(terminalOf(terminalFor))}><Icon name="term" /></button>{/if}
    <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === key} aria-label={t('more-actions-for', { name })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === key ? null : key)}><Icon name="more" /></button>
  </span>
{/snippet}

{#snippet level(repo: CodeRepository, projectId: string, placeId: string, folder: string, depth: number)}
  {@const read = model.level(placeId, folder)}
  {#if read !== undefined && !read.ok}
    <ErrorLine error={read.error} onretry={() => void model.list(placeId, folder)} />
  {:else if read !== undefined}
    {#each read.items as item (item.path)}
      {@render entryRow(repo, projectId, placeId, item, depth)}
    {/each}
  {/if}
{/snippet}

{#snippet entryRow(repo: CodeRepository, projectId: string, placeId: string, item: FileEntry, depth: number)}
  {@const key = `${placeId}:${item.path}`}
  {#if item.is_folder}
    <!-- SM-CG-3: a folder row expands only; its menu holds no Open in item (SM-CG-4). -->
    <div role="treeitem" aria-selected="false" aria-expanded={unfolded.includes(key)} tabindex="-1" class="tree-leaf">
      <div class="tree-line">
        <!-- SM-CT-1: the name as it is; SM-CT-3: a folder holding a changed file in the changed colour, no mark. -->
        <button type="button" class="tree-row leaf" style={indent(depth)} onclick={() => void toggle(placeId, item.path)}><span class="icon-tile"><Icon name="folder" /></span><span class="tree-name" class:git-changed={folderChanged(repo, placeId, item.path.replace(/\/$/, ''))}>{item.name.replace(/\/$/, '')}</span></button>
      </div>
      {#if unfolded.includes(key)}{@render level(repo, projectId, placeId, item.path, depth + 1)}{/if}
    </div>
  {:else}
    {@const waiting = repo.pendingByFile.get(item.path) ?? 0}
    {@const icon = codeFileIcon(item.name)}
    {@const git = gitOf(repo, placeId, item.path)}
    <div role="treeitem" aria-selected={selected === key} tabindex="-1" class="tree-leaf">
      <div class="tree-line">
        <button type="button" class="tree-row leaf" class:selected={selected === key} data-code-row={key} style={indent(depth)} onclick={() => show(isMarkdown(item.path) ? documentOf(placeId, item.path) : editorOf(projectId, item.path))} oncontextmenu={(e) => contextMenu(e, key)}><span class="icon-tile" data-tint={codeFileTint(icon)}><Icon name={icon} /></span><span class={['tree-name', git !== undefined && GIT_COLOUR[git]]}>{item.name}</span>{#if git !== undefined}<span class={['git-mark', GIT_COLOUR[git]]} role="img" aria-label={t(`code-row-git-${git}`)} title={t(`code-row-git-${git}`)}>{GIT_LETTER[git]}</span>{/if}{#if waiting > 0}<span class="count" aria-label={t(repo.bothChanged.has(item.path) ? 'code-row-both-changed' : 'code-row-waiting', { count: waiting })}>{waiting}</span>{/if}</button>
        {@render menuButton(key, item.name)}
        {#if menuFor === key}
          <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: item.name })} onkeydown={menuKey} use:focusFirst>
            {#if isMarkdown(item.path)}<button type="button" role="menuitem" onclick={() => show(documentOf(placeId, item.path))}><Icon name="page" />{t('code-show-as-document')}</button>{/if}
            <button type="button" role="menuitem" onclick={() => show(editorOf(projectId, item.path))}><Icon name="edit" />{t('code-open-in-editor')}</button>
            {@render ideItems(projectId, item.path, item.name)}
            {#if waiting > 0}<button type="button" role="menuitem" onclick={() => reviewFile(projectId, item.path)}><Icon name="eye" />{t('code-open-changes')}</button>{/if}
            <button type="button" role="menuitem" onclick={() => void copyPath(join(repo.link.origin_location, item.path))}><Icon name="copy" />{t('code-copy-path')}</button>
          </div>
        {/if}
      </div>
    </div>
  {/if}
{/snippet}

<svelte:window onfocus={() => void model.refreshStatus()} />

{#if model.repositories.length > 0}
  <div role="treeitem" aria-selected="false" aria-expanded={open} tabindex="-1" class="tree-leaf" data-testid="tree-code">
    <div class="tree-line">
      <button type="button" class="tree-row" onclick={chooseCode} oncontextmenu={(e) => contextMenu(e, 'code')}><span class="icon-tile"><Icon name="code" /></span><span class="tree-name">{t('tree-code')}</span>{#if model.pending > 0}<span class="count" aria-label={t('code-row-waiting', { count: model.pending })}>{model.pending}</span>{/if}</button>
      {@render menuButton('code', t('tree-code'))}
      {#if menuFor === 'code'}
        <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: t('tree-code') })} onkeydown={menuKey} use:focusFirst>
          {#if first?.project != null}
            {@const project = first.project}
            <button type="button" role="menuitem" onclick={() => show(changesOf(project.id))}><Icon name="eye" />{t('code-open-changes')}</button>
            <button type="button" role="menuitem" onclick={() => commitOn(project.id)}><Icon name="check" />{t('commit-open')}</button>
            {@render ideItems(project.id, null, project.display_name)}
            <button type="button" role="menuitem" onclick={() => show(terminalOf(project.id))}><Icon name="term" />{t('code-open-terminal')}</button>
            <!-- SM-RST-5: New coding task… after Open terminal. -->
            {#if offersTask}<button type="button" role="menuitem" data-testid="code-new-task" onclick={() => { menuFor = null; startingTask = true; }}><Icon name="plus" />{t('code-task-new')}</button>{/if}
            {#if offersCheck}<button type="button" role="menuitem" onclick={() => void checkAgainstDocuments()}><Icon name="check" />{t('code-check-documents')}</button>{/if}
          {/if}
          <!-- SM-CG-RM-1: the group's Remove only when it holds one repository; with more, each row has its own. -->
          <!-- spec: ordin-desktop/components/ScreensModule#SM-CG-RM-1
          -->
          {#if offersRemove && model.repositories.length === 1 && model.repositories[0] !== undefined}
            {@const link = model.repositories[0].link}
            <span class="menu-sep" role="separator"></span>
            <button type="button" role="menuitem" onclick={() => askRemove(link)}><Icon name="remove" />{t('tree-remove-link')}</button>
          {/if}
        </div>
      {/if}
    </div>
    <ErrorLine error={ideError} />
    <ErrorLine error={actionError} />
    {#if copyNotice !== ''}<p class="visually-hidden" role="status">{copyNotice}</p>{/if}
    {#if open}
      <ErrorLine error={model.error} onretry={() => void model.load()} />
      {#each model.repositories as repo (repo.link.id)}
        {@const placeId = repo.link.place_id ?? ''}
        {@const key = `${placeId}:`}
        <div role="treeitem" aria-selected="false" aria-expanded={repo.project === null ? undefined : unfolded.includes(key)} tabindex="-1" class="tree-leaf">
          {#if repo.project === null}
            <ErrorLine error={repo.error} onretry={() => void model.load()} />
          {:else}
            {@const project = repo.project}
            <div class="tree-line">
              <!-- spec: ordin-desktop/components/ScreensModule#SM-CT-7
              -->
              <button type="button" class="tree-row leaf" style={indent(0)} onclick={() => void toggle(placeId, '')} oncontextmenu={(e) => contextMenu(e, key)}><span class="icon-tile"><Icon name={hostIcon(repo)} /></span><span class="tree-name">{project.display_name}{#if project.current_branch}<span class="branch">{project.current_branch}</span>{/if}</span>{#if repo.pending > 0}<span class="count" aria-label={t('code-row-waiting', { count: repo.pending })}>{repo.pending}</span>{/if}</button>
              {@render menuButton(key, project.display_name, project.id)}
              {#if menuFor === key}
                <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: project.display_name })} onkeydown={menuKey} use:focusFirst>
                  <button type="button" role="menuitem" onclick={() => show(changesOf(project.id))}><Icon name="eye" />{t('code-open-changes')}</button>
                  <button type="button" role="menuitem" onclick={() => commitOn(project.id)}><Icon name="check" />{t('commit-open')}</button>
                  {@render ideItems(project.id, null, project.display_name)}
                  <button type="button" role="menuitem" onclick={() => show(terminalOf(project.id))}><Icon name="term" />{t('code-open-terminal')}</button>
                  <button type="button" role="menuitem" onclick={() => show(settingsOf(project.id))}><Icon name="info" />{t('code-open-settings')}</button>
                  <button type="button" role="menuitem" onclick={() => void copyPath(repo.link.origin_location)}><Icon name="copy" />{t('code-copy-path')}</button>
                  {#if offersRemove}
                    <span class="menu-sep" role="separator"></span>
                    <button type="button" role="menuitem" data-testid="code-repo-remove" onclick={() => askRemove(repo.link)}><Icon name="remove" />{t('tree-remove-link')}</button>
                  {/if}
                </div>
              {/if}
            </div>
            {#if unfolded.includes(key)}{@render level(repo, project.id, placeId, '', 1)}{/if}
          {/if}
        </div>
      {/each}
    {/if}
  </div>
{/if}

{#if startingTask}
  <NewCodingTaskDialog {backend} {workspaceId} onclose={() => (startingTask = false)} />
{/if}

{#if removing !== null}
  <ConfirmDialog title={t('remove-link-title', { name: removing.display_name })} body={t('remove-link-body')} verb={t('remove-link-verb')} onconfirm={() => void confirmRemove()} oncancel={() => (removing = null)} />
{/if}

<style>
  .tree-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* SM-CG-2: the branch in the row's second, quieter text. */
  .branch {
    margin-inline-start: var(--space-06, 6px);
    color: var(--color-text-muted);
    font-size: 12px;
  }
  /* SM-CT-3, SM-CT-4: a row's Git state, by the name's colour and a letter mark before the waiting mark. */
  .git-changed {
    color: var(--color-git-changed);
  }
  .git-new {
    color: var(--color-git-new);
  }
  .git-conflict {
    color: var(--color-git-conflict);
  }
  .git-mark {
    flex-shrink: 0;
    font-size: 12px;
    font-weight: 600;
  }
  .menu-sep {
    display: block;
    block-size: 1px;
    margin-block: var(--space-04);
    background: var(--color-line-strong);
  }
  .visually-hidden {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
