<script lang="ts">
  // The inside of a linked location in the tree: its sub-folders and documents, read with `files.list_folder`
  // when the row is opened, a folder one level at a time (SM-RL-3). A folder row opens or closes its own
  // contents; a document row opens the document page.
  //
  // A document's actions live in its ⋯ menu and on a right-click of its row (amended January 2026, user
  // decision; Approved by the user January 2026; 11-ux-guidelines.md "Actions in menus, content in panes"):
  // **Ask Ordin about this** (the same message and attachment as SM-ASK-1), **Open in its app**
  // (`craft.open`, then the `no_editor` question under the row as SM-NS-4.2 asks it) and **Move to Bin…**
  // (SM-RL-4). The document page shows the document only.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-ASK-1
  // spec: ordin-desktop/components/ScreensModule#SM-NS-4
  // spec: ordin-desktop/components/ScreensModule#SM-RL-3
  // spec: ordin-desktop/components/ScreensModule#SM-RL-4
  //
  // The document menu also holds **Publish to…** with the destinations the workspace is connected to
  // (SM-PUB-1, SM-PUB-2), and a folder of the person's own folders holds **Publish this folder
  // automatically…** (SM-FP-1) (amended January 2026; user decision; Approved by the user January 2026).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-PUB-1
  // spec: ordin-desktop/components/ScreensModule#SM-FP-1
  //
  // Both menus also hold **Show in Finder** (**Show in folder** off macOS) and, in a place that may be moved
  // into and out of, **Move to…**; such a row can be dragged onto a folder row (SM-MV-1 to SM-MV-7).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-MV-1
  // spec: ordin-desktop/components/ScreensModule#SM-MV-2
  // spec: ordin-desktop/components/ScreensModule#SM-MV-4
  //
  // A folder row of a place that may be moved into and out of also holds **Open** (the Documents screen at that
  // folder), **New folder…**, **Add files…**, **Rename…** and **Move to Bin…** (SM-FO-1 to SM-FO-7). An unfolded
  // level is read again when its folder changes on disk or through Ordin, never two reads at once, keeping
  // focus on its row (SM-FO-11).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FO-1
  // spec: ordin-desktop/components/ScreensModule#SM-FO-11
  //
  // In the own folder, a level draws its folders, then the links filed there (drawn by the Documents row's
  // `links` snippet), then its files (SM-LF-2). A folder row takes a dragged link (SM-LF-5) and holds
  // **Add link…** after **Add files…** (SM-LF-6).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-LF-2
  // spec: ordin-desktop/components/ScreensModule#SM-LF-5
  // spec: ordin-desktop/components/ScreensModule#SM-LF-6
  //
  // The folder rows of the own folder are groups: a level draws its folders and the groups with no folder on
  // disk (`workspaces.groups`), sorted together by name, read again on `workspace_changed` (the workspace's
  // revision) and on `place_changed` (SM-GR-1, SM-GR-7). A group with no folder draws no **Show in Finder**
  // (SM-GR-4), nor Move to… or Publish this folder automatically…, and cannot be dragged (SM-GR-4, user
  // decision 2026-02-28). The own folder's `.ordin` listing folder is never drawn (SM-GR-6).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-GR-1
  // spec: ordin-desktop/components/ScreensModule#SM-GR-4
  // spec: ordin-desktop/components/ScreensModule#SM-GR-7
  import type { Snippet } from 'svelte';
  import { answers, answersAll } from '../backend/groups';
  import { askOrdin, isWaitingForServer, menuOf, type MenuText } from '../blocks/ask';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import { fileKindIcon, fileKindTint } from '../icons/kinds';
  import type { IconName } from '../icons/sprite';
  import type { BinTicket, FileEntry, GroupEntry, ServiceError } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import ConfirmDialog from '../views/ConfirmDialog.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { appOrNull } from '../views/fixed/util';
  import { loadDestinations, type PublishSystem } from '../views/publish/destinations';
  import PublishFolderDialog from '../views/publish/PublishFolderDialog.svelte';
  import PublishToDialog from '../views/publish/PublishToDialog.svelte';
  import PublishToItems from '../views/publish/PublishToItems.svelte';
  import TreeFolder from './TreeFolder.svelte';
  import MoveDialog from './MoveDialog.svelte';
  import { FolderActions } from './folder-actions.svelte';
  import FolderDialogs from './FolderDialogs.svelte';
  import FolderLine from './FolderLine.svelte';
  import NewDocumentRow from './NewDocumentRow.svelte';
  import { bare, changedHere, focusKey, focusNext, isUnfolded, newDocumentIn, newDocumentScope, openFolder, setUnfolded, type FolderTarget } from './folders.svelte';
  import { dragOver, endDrag, dragging, MoveAttempt, showInFolderText, startDrag, type MoveSource } from './move.svelte';
  import { openScreen } from './open-item';
  import { itemOfTab, ScreenAreaState } from './screen-area.svelte';
  import { makeKey, SCREEN_IDS } from './screens';
  import { foldersWithGroups, groupsIn, isGroupFolder, isOwnFolder, withoutKnowledge } from './own-folder';
  import { linkDrag, linkDragOver } from './filing.svelte';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    placeId: string;
    /** The folder's path inside the place, `/`-separated, empty for the place itself. */
    folder?: string;
    /** How deep the rows sit, for their indent. */
    depth?: number;
    /** The place may be moved into and out of (SM-MV-1): the own folder or a This computer folder that is not a code repository. */
    movable?: boolean;
    /** SM-LF-2: draws the links filed in a folder of the own folder (its path, "" for the top) at a depth. */
    links?: Snippet<[string, number]>;
    /** SM-LF-2: how many links `links` draws in a folder, so an empty level with links is not "empty". */
    linkCount?: (folder: string) => number;
    /** SM-LF-5: a dragged link dropped on a folder row; the error to draw under the row, or `null`. */
    onlinkdrop?: (folder: string) => Promise<ServiceError | null>;
    /** SM-LF-6: **Add link…** on a folder row. */
    onaddlink?: (folder: string) => void;
    /** SM-LF-2: a level was read; the folders it holds (paths without `/`). */
    onlisted?: (folder: string, folders: string[]) => void;
  }
  // SM-IC-5: a file's tree row shows its kind's icon and tint, as its screen tab does; a kind with none is `page`.
  // spec: ordin-desktop/components/ScreensModule#SM-IC-5
  const fileIcon = (name: string): IconName => fileKindIcon(name) ?? 'page';

  let { backend, workspaceId, placeId, folder = '', depth = 1, movable = false, links, linkCount, onlinkdrop, onaddlink, onlisted }: Props = $props();

  const app = appOrNull();
  let entries = $state<FileEntry[]>([]);
  let error = $state<ServiceError | null>(null);
  let loaded = $state(false);
  let next = $state<string | null>(null);
  /** SM-GR-1: the groups of this level with no folder on disk, when the place is the own folder. */
  let groups = $state.raw<GroupEntry[]>([]);
  let groupError = $state<ServiceError | null>(null);
  /** The folder rows of this level: its folders, with the own folder's groups among them by name (SM-GR-1). */
  const folderRows = $derived(foldersWithGroups(entries.filter((e) => e.is_folder), groups, placeId));
  /** SM-GR-4: the groups drawn here that have no folder on disk. */
  const folderless = $derived(new Set(groups.map((g) => `${g.path}/`)));

  async function read(cursor: string | null): Promise<void> {
    const grouped = cursor === null && isGroupFolder(backend, placeId, folder);
    const [out, inGroups] = await Promise.all([
      backend.handle.call('files.list_folder', {
        place_id: placeId,
        folder,
        sort: 'name_asc',
        ...(cursor === null ? {} : { cursor }),
      }),
      grouped ? groupsIn(backend, workspaceId, folder) : Promise.resolve(null),
    ]);
    loaded = true;
    if (inGroups !== null) {
      groups = inGroups.groups;
      groupError = inGroups.error;
    } else if (cursor === null) {
      groups = [];
      groupError = null;
    }
    // SM-GR-4: a group with no folder on disk has no folder to list; it holds no files.
    if (out.kind === 'error' && grouped && bare(folder) !== '' && out.error.code === 'FILE_NOT_FOUND') {
      error = null;
      entries = [];
      next = null;
      onlisted?.(bare(folder), folderRows.map((e) => bare(e.path)));
      takeFocus();
      return;
    }
    if (out.kind === 'error') {
      error = out.error;
      return;
    }
    error = null;
    // The own folder's knowledge pages are shown under Knowledge only (`own-folder.ts`).
    const items = withoutKnowledge(out.result.items, isOwnFolder(backend, placeId));
    entries = cursor === null ? items : [...entries, ...items];
    next = out.result.next_cursor ?? null;
    if (next === null) onlisted?.(bare(folder), folderRows.map((e) => bare(e.path)));
    // SM-OS-3: once the folder is read whole, a tab on a document of this folder that is gone closes.
    if (next === null) closeGoneDocuments();
    takeFocus();
  }

  $effect(() => {
    void backend.workspaceRevision(workspaceId);
    void read(null);
  });

  // SM-FO-11: one read at a time; a change during a read reads once more after it.
  let reading = false;
  let readAgain = false;
  async function reread(): Promise<void> {
    if (reading) {
      readAgain = true;
      return;
    }
    reading = true;
    try {
      do {
        readAgain = false;
        await read(null);
      } while (readAgain);
    } finally {
      reading = false;
    }
  }
  // svelte-ignore state_referenced_locally
  let seenChange = backend.placeChanges.get(placeId)?.rev ?? 0;
  $effect(() => {
    const change = backend.placeChanges.get(placeId);
    if (change === undefined || change.rev === seenChange) return;
    seenChange = change.rev;
    if (changedHere(change.folders, folder)) void reread();
  });

  /** SM-FO-3: the new folder's row takes focus once this level draws it. */
  function takeFocus(): void {
    const key = focusNext.key;
    if (key === null || ![...entries, ...folderRows].some((e) => focusKey(placeId, e.path) === key)) return;
    focusNext.key = null;
    queueMicrotask(() => document.querySelector<HTMLElement>(`[data-row-key="${CSS.escape(key)}"]`)?.focus());
  }

  function closeGoneDocuments(): void {
    const prefix = `${placeId}:`;
    const here = new Set(entries.map((e) => `${placeId}:${e.path}`));
    const inThisFolder = (item: string): boolean => {
      if (!item.startsWith(prefix)) return false;
      const path = item.slice(prefix.length);
      const at = path.lastIndexOf('/');
      return (at < 0 ? '' : path.slice(0, at)) === folder.replace(/\/+$/, '');
    };
    app?.screens.closeWhere((key) => {
      const item = itemOfTab('document', key);
      return item !== null && inThisFolder(item) && !here.has(item);
    }, ScreenAreaState.scope(backend.id, workspaceId));
  }

  const indent = $derived(`padding-inline-start: calc(2px + 28px + ${23 + depth * 14}px)`);

  function openFile(entry: FileEntry): void {
    if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.document, `${placeId}:${entry.path}`), { title: entry.name });
  }

  // A document's ⋯ menu: Move to Bin… asks first, then `files.move_to_bin` (SM-RL-3), and closes the
  // document's tab if it is open, as the document page's Move to Bin did (SM-NS-4.7).
  const canBin = $derived(answers(backend, 'files.move_to_bin'));
  const canAsk = $derived(backend.groups.has('ordin') && answers(backend, 'ordin.send_message'));
  const canOpen = $derived(answers(backend, 'craft.open'));
  const canShow = $derived(answers(backend, 'files.show_in_folder'));
  const canMove = $derived(movable && answers(backend, 'files.move'));
  // svelte-ignore state_referenced_locally
  const folders = new FolderActions(backend, app, workspaceId);
  // SM-ND-1: on a folder row, and on a file row for the folder the file is in.
  // spec: ordin-desktop/components/ScreensModule#SM-ND-1
  const canNewBeside = $derived(movable && folders.canCreateDocumentIn(placeId, folder));
  const hasMenu = $derived(canBin || canAsk || canOpen || canShow || canMove || canNewBeside);
  /** A document whose Open in its app answered `no_editor`: the question is asked under its row. */
  let noEditor = $state<string | null>(null);
  let actionError = $state<ServiceError | null>(null);

  // Add to knowledge and Add to memory (amended January 2026, user decision; Approved by the user January
  // 2026): no command makes a knowledge page or memory from a document (`knowledge.write` takes a finished
  // body, `memory.*` keeps what is already remembered), so each asks Ordin in the workspace's conversation
  // with the entry attached, the same path as Ask Ordin about this; the conversation is brought into view.
  type AskText = MenuText;
  async function ask(entry: FileEntry, text: AskText = 'block-ask-text-this'): Promise<void> {
    menuFor = null;
    if (text !== 'block-ask-text-this' && app !== null) {
      app.shell.openWorkspaceTab(backend.id, workspaceId);
      if (app.shell.narrow) app.shell.conversationOverlayOpen = true;
    }
    const out = await askOrdin(backend, workspaceId, t(text, { title: entry.name }), [{ kind: 'place_file', place_id: placeId, relative_path: entry.path }], menuOf(text));
    actionError = out.kind === 'error' ? out.error : null;
  }

  async function openInApp(entry: FileEntry): Promise<void> {
    menuFor = null;
    const out = await backend.handle.call('craft.open', { place_id: placeId, path: entry.path });
    if (out.kind === 'error') return void (actionError = out.error);
    actionError = null;
    noEditor = out.result.kind === 'no_editor' ? entry.path : null;
  }

  async function openUsualApp(path: string): Promise<void> {
    const out = await backend.handle.call('craft.open_with_system_default', { place_id: placeId, path });
    if (out.kind === 'error') return void (actionError = out.error);
    actionError = null;
    noEditor = null;
  }

  // SM-PUB-1: the destinations of the document whose menu is open, read when it opens.
  let destinations = $state.raw<PublishSystem[]>([]);
  let publishing = $state<{ entry: FileEntry; system: PublishSystem } | null>(null);
  // SM-FP-1: only the person's own folders publish (WorkspaceService.md), and a folder already linked
  // offers no second link.
  const ownPlace = $derived((backend.trees.get(workspaceId)?.places ?? []).some((p) => p.id === placeId && (p.kind === 'persons_folder' || p.kind === 'workspace_folder')));
  const canPublishFolder = $derived(ownPlace && answersAll(backend, ['confluence.find', 'workspaces.propose_confluence_link']));
  const targetOfFolder = (entry: FileEntry): FolderTarget => ({ placeId, folder: bare(entry.path), name: entry.name });
  /** SM-FO-1: the new items are drawn on folder rows of a place that may be moved into and out of. */
  const canNewFolder = (entry: FileEntry): boolean => movable && folders.canCreateIn(placeId, entry.path);
  const canAddFiles = $derived(movable && folders.canAdd);
  const canRename = (entry: FileEntry): boolean => movable && folders.canRenameIn(placeId, entry.path);
  const canBinFolder = (entry: FileEntry): boolean => movable && folders.canBinIn(placeId, entry.path);
  const folderMenu = $derived(movable || canAsk || canPublishFolder || canShow || canMove);
  const thisFolder = (): FolderTarget => ({
    placeId,
    folder: bare(folder),
    name: bare(folder).split('/').pop() || (isOwnFolder(backend, placeId) ? t('tree-documents-root') : ((backend.trees.get(workspaceId)?.places ?? []).find((p) => p.id === placeId)?.friendly_name ?? t('tree-documents'))),
  });
  const drafting = $derived(newDocumentIn('tree', newDocumentScope(backend.id, workspaceId), placeId, folder));
  const focusRow = (key: string): void => queueMicrotask(() => document.querySelector<HTMLElement>(`[data-row-key="${CSS.escape(key)}"]`)?.focus());
  function openHere(entry: FileEntry): void {
    menuFor = null;
    if (app !== null) openFolder(app, backend.id, workspaceId, targetOfFolder(entry), entry.name);
  }
  let linkedFolders = $state.raw<string[]>([]);
  let folderPublishing = $state<FileEntry | null>(null);
  const folderPath = (entry: FileEntry): string => entry.path.replace(/\/+$/, '');

  $effect(() => {
    const path = menuFor;
    const entry = [...entries, ...folderRows].find((e) => e.path === path);
    if (entry === undefined) return;
    if (!entry.is_folder) {
      destinations = [];
      void loadDestinations(backend, workspaceId, placeId, entry.name).then((d) => {
        if (menuFor === entry.path) destinations = d;
      });
    } else if (canPublishFolder && answers(backend, 'workspaces.confluence_links')) {
      void backend.handle.call('workspaces.confluence_links', { workspace_id: workspaceId }).then((out) => {
        if (out.kind === 'ok') linkedFolders = out.result.filter((l) => l.place_id === placeId).map((l) => l.folder);
      });
    }
  });

  function publishedFolder(approvalId: string | null): void {
    const entry = folderPublishing;
    folderPublishing = null;
    if (approvalId === null || entry === null) return;
    app?.shell.announce(t('publish-folder-sent', { name: entry.name }));
    if (approvalId !== '' && app !== null) openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.approval, approvalId));
  }

  function contextMenu(event: MouseEvent, entry: FileEntry): void {
    if (entry.is_folder ? !folderMenu : !hasMenu) return;
    event.preventDefault();
    event.stopPropagation();
    menuFor = entry.path;
  }
  let menuFor = $state<string | null>(null);
  let binning = $state<FileEntry | null>(null);
  let binError = $state<ServiceError | null>(null);
  /** The last move to the Bin, kept so **Undo** can send `files.restore_from_bin` with its ticket (SM-RL-4). */
  let moved = $state<{ ticket: BinTicket; name: string } | null>(null);

  function askBin(entry: FileEntry): void {
    menuFor = null;
    binError = null;
    binning = entry;
  }

  async function confirmBin(): Promise<void> {
    const entry = binning;
    if (entry === null) return;
    const out = await backend.handle.call('files.move_to_bin', { place_id: placeId, path: entry.path });
    if (out.kind === 'error') {
      binError = out.error;
      return;
    }
    binning = null;
    moved = { ticket: out.result, name: entry.name };
    app?.screens.closeScreensFor('document', `${placeId}:${entry.path}`);
    app?.shell.announce(t('tree-bin-done', { name: entry.name }));
    await read(null);
  }

  async function undoBin(): Promise<void> {
    if (moved === null) return;
    const out = await backend.handle.call('files.restore_from_bin', { ticket: moved.ticket });
    if (out.kind === 'error') {
      error = out.error;
      return;
    }
    moved = null;
    await read(null);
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

  // SM-MV-2: Show in Finder; a refusal is drawn under the row, with Try again for FILE_REVEAL_FAILED.
  let showFailed = $state<{ path: string; error: ServiceError } | null>(null);
  async function showInFolder(entry: FileEntry): Promise<void> {
    menuFor = null;
    const out = await backend.handle.call('files.show_in_folder', { place_id: placeId, path: entry.path.replace(/\/+$/, '') });
    showFailed = out.kind === 'error' ? { path: entry.path, error: out.error } : null;
  }

  const sourceOf = (entry: FileEntry): MoveSource => ({ placeId, path: entry.path.replace(/\/+$/, ''), name: entry.name, isFolder: entry.is_folder });
  /** SM-MV-3: the item whose Move dialog is open. */
  let moving = $state<MoveSource | null>(null);
  let movedLine = $state<string | null>(null);
  function askMove(entry: FileEntry): void {
    menuFor = null;
    moving = sourceOf(entry);
  }

  // SM-MV-4: a drop on a folder row sends the move; its question, error and done line are drawn under that row.
  // svelte-ignore state_referenced_locally
  const dropAttempt = new MoveAttempt(backend, app, workspaceId);
  let dropOn = $state<string | null>(null);
  let droppedOn = $state<string | null>(null);
  const targetOf = (entry: FileEntry) => ({ placeId, folder: entry.path.replace(/\/+$/, ''), name: entry.name });
  function onDragOver(event: DragEvent, entry: FileEntry): void {
    if (linkDrag.link !== null) {
      if (onlinkdrop !== undefined && linkDragOver(event)) dropOn = entry.path;
      return;
    }
    if (canMove && dragOver(event, targetOf(entry))) dropOn = entry.path;
  }
  /** SM-LF-5: a link dropped on a folder row of the own folder is filed there. */
  let linkDropError = $state<{ path: string; error: ServiceError } | null>(null);
  async function onDrop(event: DragEvent, entry: FileEntry): Promise<void> {
    const source = dragging.source;
    dropOn = null;
    if (linkDrag.link !== null) {
      if (onlinkdrop === undefined) return;
      event.preventDefault();
      // The Documents row's handler takes the dragged link and ends the drag.
      const failed = await onlinkdrop(bare(entry.path));
      linkDropError = failed === null ? null : { path: entry.path, error: failed };
      if (failed === null) setUnfolded(placeId, entry.path, true);
      return;
    }
    if (!canMove || source === null || !dragOver(event, targetOf(entry))) return;
    event.preventDefault();
    endDrag();
    droppedOn = entry.path;
    await dropAttempt.send(source, targetOf(entry));
  }

  /** A folder row is unfolded when its folder is inside this level's (a listing never names this folder again). */
  const unfoldedHere = (entry: FileEntry): boolean => {
    const mine = bare(folder);
    const path = bare(entry.path);
    return (mine === '' || path.startsWith(`${mine}/`)) && isUnfolded(placeId, entry.path);
  };
  function toggle(entry: FileEntry): void {
    setUnfolded(placeId, entry.path, !isUnfolded(placeId, entry.path));
  }
</script>

{#snippet underRow(entry: FileEntry)}
  {#if showFailed !== null && showFailed.path === entry.path}
    {@const failed = showFailed}
    <ErrorLine error={failed.error} onretry={failed.error.code === 'FILE_REVEAL_FAILED' ? () => void showInFolder(entry) : undefined} />
  {/if}
  {#if linkDropError !== null && linkDropError.path === entry.path}
    <ErrorLine error={linkDropError.error} />
  {/if}
  {#if droppedOn === entry.path}
    <ErrorLine error={dropAttempt.error} />
    {#if dropAttempt.done !== null}<p class="visually-hidden" role="status">{dropAttempt.done}</p>{/if}
  {/if}
{/snippet}

<ErrorLine {error} onretry={() => void read(null)} />
<ErrorLine error={groupError} onretry={() => void read(null)} />
<ErrorLine error={actionError} />
<FolderLine actions={folders} {placeId} {folder} style={indent} />
{#if movedLine !== null}<p class="tree-empty" role="status" style={indent}>{movedLine}</p>{/if}
{#if moved !== null}
  <p class="tree-empty" role="status" style={indent}>
    {t('tree-bin-done', { name: moved.name })}
    <button type="button" class="link" onclick={() => void undoBin()}>{t('tree-bin-undo')}</button>
  </p>
{/if}
<div role="group" class="tree-group">
  {#each folderRows as entry (entry.path)}
    {@render row(entry)}
  {/each}
  {#if links !== undefined}{@render links(bare(folder), depth)}{/if}
  {#if drafting !== null}<NewDocumentRow {backend} {workspaceId} at={drafting} style={indent} onescape={() => focusRow(focusKey(placeId, folder))} />{/if}
  {#each entries.filter((e) => !e.is_folder) as entry (entry.path)}
    {@render row(entry)}
  {/each}
  {#if drafting === null && loaded && error === null && entries.length === 0 && groups.length === 0 && (linkCount?.(bare(folder)) ?? 0) === 0}
    <p class="tree-empty" style={indent}>{t('tree-folder-empty')}</p>
  {/if}
  {#if next !== null}
    <button type="button" class="tree-row leaf" style={indent} onclick={() => void read(next)}>{t('settings-show-more')}</button>
  {/if}
</div>

{#snippet row(entry: FileEntry)}
    {#if entry.is_folder}
      <!-- SM-DND-1: WebKit starts no drag from a <button>, so the row itself is dragged. -->
      <!-- spec: ordin-desktop/components/ScreensModule#SM-DND-1
      -->
      <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf" aria-expanded={unfoldedHere(entry)} draggable={canMove && !folderless.has(entry.path)} ondragstart={(e) => { e.stopPropagation(); if (canMove && !folderless.has(entry.path)) startDrag(e, sourceOf(entry)); }} ondragend={(e) => { e.stopPropagation(); endDrag(); }}>
        <div class="tree-line">
          <button type="button" class="tree-row leaf" data-row-key={focusKey(placeId, entry.path)} class:drop-target={dropOn === entry.path} style={indent} ondragover={(e) => onDragOver(e, entry)} ondragleave={() => { if (dropOn === entry.path) dropOn = null; }} ondrop={(e) => void onDrop(e, entry)} onclick={() => toggle(entry)} oncontextmenu={(e) => contextMenu(e, entry)}><span class="icon-tile"><Icon name="folder" /></span><span class="tree-name">{entry.name}</span></button>
          {#if folderMenu}
            <span class="tree-actions" class:shown={menuFor === entry.path}>
              <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === entry.path} aria-label={t('more-actions-for', { name: entry.name })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === entry.path ? null : entry.path)}><Icon name="more" /></button>
            </span>
            {#if menuFor === entry.path}
              <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: entry.name })} onkeydown={menuKey} use:focusFirst>
                {#if movable}<button type="button" role="menuitem" onclick={() => openHere(entry)}><Icon name="open" />{t('folder-open')}</button>{/if}
                {#if movable}{#if folders.canCreateDocumentIn(placeId, entry.path)}<button type="button" role="menuitem" onclick={() => { menuFor = null; folders.startDocument(targetOfFolder(entry)); }}><Icon name="page" />{t('doc-new')}</button>{/if}{/if}
                {#if canNewFolder(entry)}<button type="button" role="menuitem" onclick={() => { menuFor = null; folders.startNew(targetOfFolder(entry)); }}><Icon name="folder" />{t('folder-new')}</button>{/if}
                {#if canAddFiles}<button type="button" role="menuitem" onclick={() => { menuFor = null; void folders.startAdd(targetOfFolder(entry)); }}><Icon name="plus" />{t('files-add')}</button>{/if}
                {#if onaddlink !== undefined}<button type="button" role="menuitem" onclick={() => { menuFor = null; onaddlink(bare(entry.path)); }}><Icon name="plus" />{t('folder-add-link')}</button>{/if}
                {#if canAsk}<button type="button" role="menuitem" disabled={isWaitingForServer(backend)} onclick={() => void ask(entry, 'tree-ask-text-knowledge')}><Icon name="know" />{t('tree-add-to-knowledge')}</button>{/if}
                {#if canPublishFolder && !folderless.has(entry.path) && !linkedFolders.includes(folderPath(entry))}<button type="button" role="menuitem" onclick={() => { menuFor = null; folderPublishing = entry; }}><Icon name="publish" />{t('publish-folder')}</button>{/if}
                {#if canShow && !folderless.has(entry.path)}<button type="button" role="menuitem" onclick={() => void showInFolder(entry)}><Icon name="folder" />{showInFolderText()}</button>{/if}
                {#if canMove && !folderless.has(entry.path)}<button type="button" role="menuitem" onclick={() => askMove(entry)}><Icon name="send" />{t('move-to')}</button>{/if}
                {#if canRename(entry)}<button type="button" role="menuitem" onclick={() => { menuFor = null; folders.startRename(targetOfFolder(entry)); }}><Icon name="edit" />{t('folder-rename-item')}</button>{/if}
                {#if canBinFolder(entry)}<button type="button" role="menuitem" class="danger" onclick={() => { menuFor = null; folders.startBin(targetOfFolder(entry)); }}><Icon name="remove" />{t('folder-bin')}</button>{/if}
              </div>
            {/if}
          {/if}
        </div>
        {@render underRow(entry)}
        <FolderLine actions={folders} {placeId} folder={entry.path} style={indent} />
        {#if unfoldedHere(entry)}
          <TreeFolder {backend} {workspaceId} {placeId} folder={entry.path} depth={depth + 1} {movable} {links} {linkCount} {onlinkdrop} {onaddlink} {onlisted} />
        {/if}
      </div>
    {:else}
      <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf" draggable={canMove} ondragstart={(e) => { e.stopPropagation(); if (canMove) startDrag(e, sourceOf(entry)); }} ondragend={(e) => { e.stopPropagation(); endDrag(); }}>
        <div class="tree-line">
          <button type="button" class="tree-row leaf" style={indent} onclick={() => openFile(entry)} oncontextmenu={(e) => contextMenu(e, entry)}><span class="icon-tile" data-tint={fileKindTint(fileIcon(entry.name))}><Icon name={fileIcon(entry.name)} /></span><span class="tree-name">{entry.name}</span></button>
          {#if hasMenu}
            <span class="tree-actions" class:shown={menuFor === entry.path}>
              <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === entry.path} aria-label={t('more-actions-for', { name: entry.name })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === entry.path ? null : entry.path)}><Icon name="more" /></button>
            </span>
            {#if menuFor === entry.path}
              <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: entry.name })} onkeydown={menuKey} use:focusFirst>
                {#if canAsk}<button type="button" role="menuitem" disabled={isWaitingForServer(backend)} onclick={() => void ask(entry)}><Icon name="chat" />{t('block-ask-about-this')}</button>{/if}
                {#if canAsk}<button type="button" role="menuitem" disabled={isWaitingForServer(backend)} onclick={() => void ask(entry, 'tree-ask-text-knowledge')}><Icon name="know" />{t('tree-add-to-knowledge')}</button>{/if}
                {#if canAsk}<button type="button" role="menuitem" disabled={isWaitingForServer(backend)} onclick={() => void ask(entry, 'tree-ask-text-memory')}><Icon name="memory" />{t('tree-add-to-memory')}</button>{/if}
                {#if canOpen}<button type="button" role="menuitem" onclick={() => void openInApp(entry)}><Icon name="open" />{t('doc-open-in-app')}</button>{/if}
                {#if canNewBeside}<button type="button" role="menuitem" onclick={() => { menuFor = null; folders.startDocument(thisFolder()); }}><Icon name="page" />{t('doc-new')}</button>{/if}
                {#if canShow}<button type="button" role="menuitem" onclick={() => void showInFolder(entry)}><Icon name="folder" />{showInFolderText()}</button>{/if}
                {#if canMove}<button type="button" role="menuitem" onclick={() => askMove(entry)}><Icon name="send" />{t('move-to')}</button>{/if}
                <PublishToItems {destinations} onchoose={(system) => { menuFor = null; publishing = { entry, system }; }} />
                {#if canBin}<button type="button" role="menuitem" class="danger" onclick={() => askBin(entry)}><Icon name="remove" />{t('doc-move-to-bin')}</button>{/if}
              </div>
            {/if}
          {/if}
        </div>
        {#if noEditor === entry.path}
          <p class="tree-empty" role="status" style={indent}>
            {t('doc-no-editor')}
            <button type="button" class="link" onclick={() => void openUsualApp(entry.path)}>{t('doc-open-usual-app')}</button>
          </p>
        {/if}
        {@render underRow(entry)}
      </div>
    {/if}
{/snippet}
{#if publishing !== null}
  {@const doc = publishing.entry}
  <PublishToDialog
    {backend}
    {workspaceId}
    {placeId}
    path={doc.path}
    name={doc.name}
    system={publishing.system}
    onclose={(sent) => {
      publishing = null;
      if (sent) app?.shell.announce(t('publish-to-sent', { name: doc.name }));
    }}
  />
{/if}
{#if folderPublishing !== null}
  <PublishFolderDialog {backend} {workspaceId} {placeId} folder={folderPath(folderPublishing)} name={folderPublishing.name} onclose={publishedFolder} />
{/if}
<FolderDialogs {backend} {workspaceId} actions={folders} />
{#if moving !== null}
  <MoveDialog {backend} {workspaceId} source={moving} onclose={(done) => { moving = null; movedLine = done; }} />
{/if}
{#if dropAttempt.clash !== null}
  <ConfirmDialog title={t('move-clash', { name: dropAttempt.clash })} verb={t('move-keep-both')} destructive={false} onconfirm={() => void dropAttempt.keepBoth()} oncancel={() => dropAttempt.cancel()} />
{/if}
{#if binning !== null}
  <ConfirmDialog title={t('doc-bin-title', { name: binning.name })} body={t('doc-bin-body')} verb={t('doc-bin-verb')} onconfirm={() => void confirmBin()} oncancel={() => (binning = null)}>
    <ErrorLine error={binError} />
  </ConfirmDialog>
{/if}

<style>
  .tree-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .drop-target {
    outline: 2px solid var(--color-focus, currentColor);
    outline-offset: -2px;
  }
  .tree-empty {
    margin: 0;
    color: var(--color-text-muted);
    font-size: 12px;
  }
</style>
