<script lang="ts">
  // The Knowledge row under a workspace (ScreensModule.md SM-KT-1 to SM-KT-3). Choosing its label opens the
  // Knowledge screen, as before; its arrow, and Right/Left on the row, unfold and fold it. Unfolded, it
  // lists the team folders by name with their pages, then the workspace's own pages, each level by title,
  // the 10 most recently changed first when a level holds more, with **Show all…**. A page row opens
  // `knowledge:<page id>`. The list is read when the row unfolds and again whenever the workspace's
  // revision changes (`knowledge_pages_changed`, SM-KT-3). Which rows are unfolded is kept between starts.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-KT-1
  // spec: ordin-desktop/components/ScreensModule#SM-KT-2
  // spec: ordin-desktop/components/ScreensModule#SM-KT-3
  //
  // The own pages are drawn by their folder below `knowledge/`, empty folders too (SM-FO-8). The Knowledge row's
  // ⋯ menu holds **New page…** and **New folder…**; an own knowledge folder's menu holds **New page…**,
  // **New folder…** (not at 4 levels), Show in Finder, **Rename…** and **Move to Bin…** (SM-FO-9, SM-FO-10). An
  // own page or folder can be dragged onto another own folder or the Knowledge row, and nowhere else. The tree
  // is read again on `knowledge_pages_changed` and on `place_changed` under the own folder's `knowledge/`.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FO-8
  // spec: ordin-desktop/components/ScreensModule#SM-FO-9
  // spec: ordin-desktop/components/ScreensModule#SM-FO-10
  import { SvelteSet } from 'svelte/reactivity';

  import { answers } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { PageListing, PageSummary, ServiceError } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import ConfirmDialog from '../views/ConfirmDialog.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { appOrNull } from '../views/fixed/util';
  import { FolderActions } from './folder-actions.svelte';
  import FolderDialogs from './FolderDialogs.svelte';
  import FolderLine from './FolderLine.svelte';
  import { bare, changedHere, joined, type FolderTarget } from './folders.svelte';
  import { KNOWLEDGE_FOLDER_LEVELS, knowledgeTree, shownAtLevel, type OwnFolder } from './knowledge-tree';
  import { dragging, dragOver, endDrag, MoveAttempt, showInFolderText, startDrag, type MoveSource, type MoveTarget } from './move.svelte';
  import NewPageDialog from './NewPageDialog.svelte';
  import { openScreen } from './open-item';
  import { KNOWLEDGE_FOLDER } from './own-folder';
  import { makeKey, SCREEN_IDS } from './screens';

  interface Props {
    backend: BackendState;
    workspaceId: string;
  }
  let { backend, workspaceId }: Props = $props();

  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  const key = `${backend.id}:${workspaceId}`;
  let open = $state(app?.prefs.knowledgeUnfolded().includes(key) ?? false);
  let listing = $state.raw<PageListing | null>(null);
  let error = $state<ServiceError | null>(null);
  // Levels whose **Show all…** was chosen: '' is the top level, otherwise a folder's name.
  let showingAll = $state<string[]>([]);
  // Team folders unfolded under the row (not kept between starts).
  let openFolders = $state<string[]>([]);
  /** SM-FO-8: the own folders unfolded, by path below `knowledge/`, kept between starts with the row's own state. */
  const ownKey = (path: string): string => `${key}#${path}`;
  let ownOpen = $state<string[]>(
    (app?.prefs.knowledgeUnfolded() ?? []).filter((k) => k.startsWith(`${key}#`)).map((k) => k.slice(key.length + 1)),
  );
  /** Folders below `knowledge/` read from disk, so empty ones are drawn too. */
  const emptyFolders = new SvelteSet<string>();

  const ownPlace = $derived((backend.trees.get(workspaceId)?.places ?? []).find((p) => p.kind === 'workspace_folder') ?? null);
  const tree = $derived(listing === null ? null : knowledgeTree(listing, emptyFolders));
  const revision = $derived(backend.workspaceRevision(workspaceId));

  /** The own folder's path of a folder below `knowledge/` ("" is `knowledge/` itself). */
  const inKnowledge = (path: string): string => joined(KNOWLEDGE_FOLDER, path);
  const belowKnowledge = (folder: string): string => {
    const clean = bare(folder);
    return clean === KNOWLEDGE_FOLDER ? '' : clean.slice(KNOWLEDGE_FOLDER.length + 1);
  };

  async function readFolders(paths: string[]): Promise<string[]> {
    const place = ownPlace;
    if (place === null || !answers(backend, 'files.list_folder')) return [];
    const found: string[] = [];
    for (const path of paths) {
      const out = await backend.handle.call('files.list_folder', { place_id: place.id, folder: `${inKnowledge(path)}/`, sort: 'name_asc' });
      if (out.kind !== 'ok') continue;
      for (const e of out.result.items) if (e.is_folder) found.push(belowKnowledge(e.path));
    }
    return found;
  }

  async function load(): Promise<void> {
    const out = await backend.handle.call('knowledge.list', { workspace_id: workspaceId });
    if (out.kind === 'ok') {
      listing = out.result;
      error = null;
    } else {
      error = out.error;
    }
    const found = await readFolders(['', ...ownOpen]);
    emptyFolders.clear();
    for (const f of found) emptyFolders.add(f);
  }

  // Read when unfolded, and again on each revision while unfolded (SM-KT-3).
  $effect(() => {
    void revision;
    if (open) void load();
  });

  // SM-FO-10, SM-FO-11: a change under the own folder's `knowledge/` reads the tree again.
  // svelte-ignore state_referenced_locally
  let seenChange = ownPlace === null ? 0 : (backend.placeChanges.get(ownPlace.id)?.rev ?? 0);
  $effect(() => {
    if (ownPlace === null) return;
    const change = backend.placeChanges.get(ownPlace.id);
    if (change === undefined || change.rev === seenChange) return;
    seenChange = change.rev;
    const touches = change.folders.some((f) => f === '*' || f === '' || bare(f) === KNOWLEDGE_FOLDER || bare(f).startsWith(`${KNOWLEDGE_FOLDER}/`));
    if (open && touches) void load();
  });

  function keep(): void {
    if (app === null) return;
    const kept = app.prefs.knowledgeUnfolded().filter((k) => k !== key && !k.startsWith(`${key}#`));
    app.prefs.setKnowledgeUnfolded([...kept, ...(open ? [key] : []), ...ownOpen.map(ownKey)]);
  }

  function toggle(): void {
    open = !open;
    keep();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'ArrowRight' && !open) {
      event.preventDefault();
      toggle();
    } else if (event.key === 'ArrowLeft' && open) {
      event.preventDefault();
      toggle();
    }
  }

  function openKnowledge(): void {
    if (app !== null) openScreen(app, backend.id, workspaceId, SCREEN_IDS.knowledge);
  }

  function openPage(page: PageSummary): void {
    if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.knowledge, page.id), { title: page.title });
  }

  const toggleFolder = (name: string): void => {
    openFolders = openFolders.includes(name) ? openFolders.filter((n) => n !== name) : [...openFolders, name];
  };

  function setOwnOpen(path: string, on: boolean): void {
    if (on === ownOpen.includes(path)) return;
    ownOpen = on ? [...ownOpen, path] : ownOpen.filter((p) => p !== path);
    keep();
    if (on) void readFolders([path]).then((found) => found.forEach((f) => emptyFolders.add(f)));
  }

  function ownKeydown(event: KeyboardEvent, path: string): void {
    const unfolded = ownOpen.includes(path);
    if (event.key === 'ArrowRight' && !unfolded) {
      event.preventDefault();
      event.stopPropagation();
      setOwnOpen(path, true);
    } else if (event.key === 'ArrowLeft' && unfolded) {
      event.preventDefault();
      event.stopPropagation();
      setOwnOpen(path, false);
    }
  }

  // ---- actions (SM-FO-9, SM-FO-10) --------------------------------------------------------------------
  // svelte-ignore state_referenced_locally
  const folders = new FolderActions(backend, app, workspaceId, (_placeId, folder) => {
    const path = belowKnowledge(folder);
    if (path === '') {
      if (!open) toggle();
    } else setOwnOpen(path, true);
  });
  const canNewPage = $derived(ownPlace !== null && answers(backend, 'knowledge.write'));
  const canShow = $derived(answers(backend, 'files.show_in_folder'));
  const rootMenu = $derived(ownPlace !== null && (canNewPage || folders.canCreate));
  let menuFor = $state<string | null>(null);
  /** The folder below `knowledge/` of the New page dialog, while it is open. */
  let newPageIn = $state<string | null>(null);
  let showFailed = $state<ServiceError | null>(null);

  const targetOf = (folder: OwnFolder | null): FolderTarget => ({
    placeId: ownPlace?.id ?? '',
    folder: inKnowledge(folder?.path ?? ''),
    name: folder === null ? t('tree-knowledge') : folder.name,
  });

  function act(run: () => void): void {
    menuFor = null;
    run();
  }

  async function showFolder(folder: OwnFolder): Promise<void> {
    menuFor = null;
    if (ownPlace === null) return;
    const out = await backend.handle.call('files.show_in_folder', { place_id: ownPlace.id, path: inKnowledge(folder.path) });
    showFailed = out.kind === 'error' ? out.error : null;
  }

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }

  function menuKey(event: KeyboardEvent): void {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    menuFor = null;
  }

  // ---- dragging inside `knowledge/` (SM-FO-10) -----------------------------------------------------------
  // svelte-ignore state_referenced_locally
  const dropAttempt = new MoveAttempt(backend, app, workspaceId);
  let dropOn = $state<string | null>(null);
  /** SM-DND-4: the row a drop was made on, under which its refusal is drawn ('' is the Knowledge row). */
  let droppedOn = $state<string | null>(null);
  // SM-DND-3: no own row is dragged while the workspace's own folder place is unknown.
  // spec: ordin-desktop/components/ScreensModule#SM-DND-3
  const canDrag = $derived(ownPlace !== null && answers(backend, 'files.move'));
  // SM-DND-2: a page carries its folder from the start, so the folder it is in takes no drop; its exact file
  // path is still read with `knowledge.get` at the drop.
  // spec: ordin-desktop/components/ScreensModule#SM-DND-2
  const pageSource = (page: PageSummary): MoveSource => ({ placeId: ownPlace?.id ?? '', path: `${inKnowledge(page.own_folder ?? '')}/${page.id}`, name: page.title, isFolder: false, knowledge: true, pageId: page.id });
  const folderSource = (folder: OwnFolder): MoveSource => ({ placeId: ownPlace?.id ?? '', path: inKnowledge(folder.path), name: folder.name, isFolder: true, knowledge: true });
  const dropTarget = (folder: OwnFolder | null): MoveTarget => ({ placeId: ownPlace?.id ?? '', folder: inKnowledge(folder?.path ?? ''), name: folder === null ? t('tree-knowledge') : folder.name });

  function onDragOver(event: DragEvent, folder: OwnFolder | null): void {
    if (dragging.source?.knowledge !== true || !canDrag) return;
    if (dragOver(event, dropTarget(folder))) dropOn = folder?.path ?? '';
  }

  async function onDrop(event: DragEvent, folder: OwnFolder | null): Promise<void> {
    const source = dragging.source;
    dropOn = null;
    if (source === null || source.knowledge !== true || !canDrag || !dragOver(event, dropTarget(folder))) return;
    event.preventDefault();
    endDrag();
    // SM-DND-4: a refusal from knowledge.get or files.move is drawn under the row dropped on, and announced.
    // spec: ordin-desktop/components/ScreensModule#SM-DND-4
    droppedOn = folder?.path ?? '';
    let moving = source;
    if (source.pageId !== undefined) {
      const page = await backend.handle.call('knowledge.get', { page_id: source.pageId });
      if (page.kind === 'error') {
        dropAttempt.error = page.error;
        return;
      }
      moving = { ...source, path: page.result.relative_path };
    }
    await dropAttempt.send(moving, dropTarget(folder));
  }
</script>

{#snippet pageRows(pages: PageSummary[], level: string, depth: number, own: boolean)}
  {@const { shown, more } = shownAtLevel(pages, showingAll.includes(level))}
  {#each shown as page (page.id)}
    <!-- spec: ordin-desktop/components/ScreensModule#SM-DND-1
    -->
    <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf" data-testid="knowledge-tree-page" draggable={own && canDrag} ondragstart={(e) => { e.stopPropagation(); if (own && canDrag) startDrag(e, pageSource(page)); }} ondragend={(e) => { e.stopPropagation(); endDrag(); }}>
      <button type="button" class="tree-row leaf" style={`padding-inline-start: calc(2px + 28px + ${23 + depth * 14}px)`} onclick={() => openPage(page)}><span class="icon-tile"><Icon name="page" /></span><span class="tree-name">{page.title}</span></button>
    </div>
  {/each}
  {#if more}
    <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf">
      <button type="button" class="tree-row leaf" data-testid="knowledge-tree-show-all" style={`padding-inline-start: calc(2px + 28px + ${23 + depth * 14}px)`} onclick={() => (showingAll = [...showingAll, level])}>{t('tree-show-all')}</button>
    </div>
  {/if}
{/snippet}

{#snippet ownLevel(level: OwnFolder, depth: number)}
  {#each level.folders as folder (folder.path)}
    {@const unfolded = ownOpen.includes(folder.path)}
    {@const levels = folder.path.split('/').length}
    <div role="treeitem" aria-selected="false" aria-expanded={unfolded} tabindex="-1" class="tree-leaf" data-testid="knowledge-own-folder" onkeydown={(e) => ownKeydown(e, folder.path)} draggable={canDrag} ondragstart={(e) => { e.stopPropagation(); if (canDrag) startDrag(e, folderSource(folder)); }} ondragend={(e) => { e.stopPropagation(); endDrag(); }}>
      <div class="tree-line">
        <button
          type="button"
          class="tree-row leaf"
          class:drop-target={dropOn === folder.path}
          style={`padding-inline-start: calc(2px + 28px + ${23 + depth * 14}px)`}
          ondragover={(e) => onDragOver(e, folder)}
          ondragleave={() => { if (dropOn === folder.path) dropOn = null; }}
          ondrop={(e) => void onDrop(e, folder)}
          onclick={() => setOwnOpen(folder.path, !unfolded)}
          oncontextmenu={(e) => { e.preventDefault(); menuFor = folder.path; }}
        ><span class="icon-tile"><Icon name="folder" /></span><span class="tree-name">{folder.name}</span></button>
        <span class="tree-actions" class:shown={menuFor === folder.path}>
          <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === folder.path} aria-label={t('more-actions-for', { name: folder.name })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === folder.path ? null : folder.path)}><Icon name="more" /></button>
        </span>
        {#if menuFor === folder.path}
          <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: folder.name })} onkeydown={menuKey} use:focusFirst>
            {#if canNewPage}<button type="button" role="menuitem" onclick={() => act(() => (newPageIn = folder.path))}><Icon name="page" />{t('knowledge-new-page')}</button>{/if}
            {#if folders.canCreate && levels < KNOWLEDGE_FOLDER_LEVELS}<button type="button" role="menuitem" onclick={() => act(() => folders.startNew(targetOf(folder)))}><Icon name="folder" />{t('folder-new')}</button>{/if}
            {#if canShow}<button type="button" role="menuitem" onclick={() => void showFolder(folder)}><Icon name="folder" />{showInFolderText()}</button>{/if}
            {#if folders.canRename}<button type="button" role="menuitem" onclick={() => act(() => folders.startRename(targetOf(folder)))}><Icon name="edit" />{t('folder-rename-item')}</button>{/if}
            {#if folders.canBin}<button type="button" role="menuitem" class="danger" onclick={() => act(() => folders.startBin(targetOf(folder)))}><Icon name="remove" />{t('folder-bin')}</button>{/if}
          </div>
        {/if}
      </div>
      {#if droppedOn === folder.path}<ErrorLine error={dropAttempt.error} />{/if}
      <FolderLine actions={folders} placeId={ownPlace?.id ?? ''} folder={inKnowledge(folder.path)} />
      {#if unfolded}
        <div role="group" class="tree-group">
          {@render ownLevel(folder, depth + 1)}
        </div>
      {/if}
    </div>
  {/each}
  {@render pageRows(level.pages, level.path === '' ? '' : `own:${level.path}`, depth, true)}
{/snippet}

<div role="treeitem" aria-selected="false" aria-expanded={open} tabindex="-1" class="tree-leaf" data-testid="knowledge-tree" {onkeydown}>
  <div class="tree-line">
    <button type="button" class="tree-toggle" class:open tabindex="-1" data-testid="knowledge-tree-toggle" aria-label={open ? t('tree-knowledge-hide') : t('tree-knowledge-show')} title={open ? t('tree-knowledge-hide') : t('tree-knowledge-show')} onclick={toggle}>
      <Icon name="chev" size="twist" />
    </button>
    <button
      type="button"
      class="tree-row leaf"
      class:drop-target={dropOn === ''}
      ondragover={(e) => onDragOver(e, null)}
      ondragleave={() => { if (dropOn === '') dropOn = null; }}
      ondrop={(e) => void onDrop(e, null)}
      onclick={openKnowledge}
      oncontextmenu={(e) => { if (!rootMenu) return; e.preventDefault(); menuFor = '\u0000root'; }}
    ><span class="icon-tile" data-tint="memory"><Icon name="know" /></span>{t('tree-knowledge')}</button>
    {#if rootMenu}
      <span class="tree-actions" class:shown={menuFor === '\u0000root'}>
        <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === '\u0000root'} aria-label={t('more-actions-for', { name: t('tree-knowledge') })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === '\u0000root' ? null : '\u0000root')}><Icon name="more" /></button>
      </span>
      {#if menuFor === '\u0000root'}
        <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: t('tree-knowledge') })} onkeydown={menuKey} use:focusFirst>
          {#if canNewPage}<button type="button" role="menuitem" onclick={() => act(() => (newPageIn = ''))}><Icon name="page" />{t('knowledge-new-page')}</button>{/if}
          {#if folders.canCreate}<button type="button" role="menuitem" onclick={() => act(() => folders.startNew(targetOf(null)))}><Icon name="folder" />{t('folder-new')}</button>{/if}
        </div>
      {/if}
    {/if}
  </div>
  <ErrorLine error={showFailed} />
  {#if droppedOn === ''}<ErrorLine error={dropAttempt.error} />{/if}
  {#if dropAttempt.done !== null}<p class="visually-hidden" role="status">{dropAttempt.done}</p>{/if}
  {#if ownPlace !== null}<FolderLine actions={folders} placeId={ownPlace.id} folder={KNOWLEDGE_FOLDER} />{/if}
  {#if open}
    <ErrorLine {error} onretry={() => void load()} />
    {#if tree !== null}
      <div role="group" class="tree-group">
        {#if tree.folders.length === 0 && tree.own.folders.length === 0 && tree.pages.length === 0}
          <p class="none" data-testid="knowledge-tree-none">{t('tree-knowledge-none')}</p>
        {/if}
        {#each tree.folders as folder (folder.name)}
          {@const folderOpen = openFolders.includes(folder.name)}
          <div role="treeitem" aria-selected="false" aria-expanded={folderOpen} tabindex="-1" class="tree-leaf" data-testid="knowledge-tree-folder">
            <button type="button" class="tree-row leaf" style="padding-inline-start: calc(2px + 28px + 23px)" title={folder.description ?? undefined} onclick={() => toggleFolder(folder.name)}><span class="icon-tile"><Icon name="folder" /></span><span class="tree-name">{folder.name}</span></button>
            {#if folderOpen}
              <div role="group" class="tree-group">{@render pageRows(folder.pages, folder.name, 1, false)}</div>
            {/if}
          </div>
        {/each}
        {@render ownLevel(tree.own, 0)}
      </div>
    {/if}
  {/if}
</div>

<FolderDialogs {backend} {workspaceId} actions={folders} />
{#if newPageIn !== null && ownPlace !== null}
  <NewPageDialog {backend} {workspaceId} ownPlaceId={ownPlace.id} folder={newPageIn} onclose={() => (newPageIn = null)} />
{/if}
{#if dropAttempt.clash !== null}
  <ConfirmDialog title={t('move-clash', { name: dropAttempt.clash })} verb={t('move-keep-both')} destructive={false} onconfirm={() => void dropAttempt.keepBoth()} oncancel={() => dropAttempt.cancel()} />
{/if}

<style>
  /* The arrow sits in the space the row's padding leaves before its icon (tokens.css `.tree-row`). */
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
  .none {
    margin: 0;
    padding: 2px 6px 2px calc(2px + 28px + 23px);
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .drop-target {
    outline: 2px solid var(--color-focus, currentColor);
    outline-offset: -2px;
  }
</style>
