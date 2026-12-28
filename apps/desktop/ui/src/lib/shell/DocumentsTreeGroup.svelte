<script lang="ts">
  // The Documents row under a workspace: its main action opens the Documents screen and shows, under it, one
  // row per active link grouped by where it lives (SM-RL-1), each opening to its folders and documents (SM-RL-3); its **+** action opens *Add to this workspace*
  // (SM-AW-1, `tree-add-documents`). Each link row's ⋯ menu holds **Remove from this workspace…**, which asks
  // first and then sends `workspaces.remove_link` (SM-RL-2).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AW-1
  // spec: ordin-desktop/components/ScreensModule#SM-RL-1
  // spec: ordin-desktop/components/ScreensModule#SM-RL-2
  // spec: ordin-desktop/components/ScreensModule#SM-RL-3
  //
  // SM-LF-1: Documents is one filing tree. Unfolded, it draws the own folder's top level, with the links filed
  // at the top among it, and no row of the own folder's own; the Documents row's ⋯ menu holds the own folder's
  // root items. Each level draws folders, then the links filed there, then files (SM-LF-2); a link row keeps
  // its icon, opening and menu (SM-LF-3) and gains **Move to…** (SM-LF-4); it can be dragged onto a folder
  // of the own folder or the Documents row (SM-LF-5). A folder row's **Add link…** opens Add to workspace for
  // that folder (SM-LF-6). The links are read again on `workspace_changed` (SM-LF-9).
  // spec: ordin-desktop/components/ScreensModule#SM-LF-1
  // spec: ordin-desktop/components/ScreensModule#SM-LF-3
  // spec: ordin-desktop/components/ScreensModule#SM-LF-4
  // spec: ordin-desktop/components/ScreensModule#SM-LF-9
  //
  // SM-MV-1, SM-MV-4: the own folder and each This computer folder that is not a code repository may be moved
  // into and out of; their rows take a drop onto the place's root.
  // spec: ordin-desktop/components/ScreensModule#SM-MV-4
  //
  // SM-FO-1: the own folder's row and each such place's root row have a ⋯ menu with **Open**, **New folder…**,
  // **Add files…** and Show in Finder; a link row adds them before its own items.
  // spec: ordin-desktop/components/ScreensModule#SM-FO-1
  //
  // SM-GR-2: the Documents row's **New folder…** makes a group (`workspaces.create_group`); a This computer
  // folder's root row keeps `files.create_folder`.
  // spec: ordin-desktop/components/ScreensModule#SM-GR-2
  //
  // SM-TW-SY-16: a team workspace's documents folders are rows after the top-level links, opened and
  // browsed as a This computer folder's link is; a line under Documents says when a linked local folder
  // became part of the team workspace, until the person dismisses it.
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-16
  import { askOrdin, isWaitingForServer, menuOf, type MenuText } from '../blocks/ask';
  import { answers } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { ServiceError, SourceLink } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import { ADD_TO_WORKSPACE_SCREEN } from '../views/add/add-model.svelte';
  import { DocumentLinksModel, LINK_KIND_ICON } from '../views/add/links-model.svelte';
  import ConfirmDialog from '../views/ConfirmDialog.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import LinkItems from '../views/fixed/LinkItems.svelte';
  import { appOrNull } from '../views/fixed/util';
  import { openScreen } from './open-item';
  import { makeKey, SCREEN_IDS } from './screens';
  import TreeFolder from './TreeFolder.svelte';
  import { dragOver, dragging, endDrag, linkMovable, MoveAttempt, showInFolderText, type MoveTarget } from './move.svelte';
  import { FolderActions } from './folder-actions.svelte';
  import FolderDialogs from './FolderDialogs.svelte';
  import FolderLine from './FolderLine.svelte';
  import { focusKey, openFolder, setUnfolded, type FolderTarget } from './folders.svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import { endLinkDrag, fileLink, filedLinks, linkDrag, linkDragOver, linksIn, startLinkDrag } from './filing.svelte';
  import FolderPicker from './FolderPicker.svelte';
  import { joinedLine, TeamDocuments } from './team-documents.svelte';
  import { offersTeamWorkspace } from '../views/fixed/team-workspace.svelte';
  import type { TeamDocumentsFolderView } from '../service-api/types.gen';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    model?: DocumentLinksModel;
    initiallyOpen?: boolean;
    /** The link whose ⋯ menu is open when drawn (a preview or a test). */
    initialMenu?: string | null;
  }
  let { backend, workspaceId, model: given, initiallyOpen = false, initialMenu = null }: Props = $props();

  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  const model = given ?? new DocumentLinksModel(backend.handle, workspaceId);
  // SM-CG-5.4: a code repository is drawn under Code only, never in Documents (amended 2026-12-06).
  // spec: ordin-desktop/components/ScreensModule#SM-CG-5
  const docLinks = $derived(model.links.filter((l) => l.kind !== 'git_repository_folder'));
  // svelte-ignore state_referenced_locally
  let open = $state(initiallyOpen);
  // svelte-ignore state_referenced_locally
  let menuFor = $state<string | null>(initialMenu);
  /** The links opened in the tree: a place's documents, or a remote link's items while it has no place yet. */
  let itemsOpen = $state<string[]>([]);
  const revision = $derived(backend.workspaceRevision(workspaceId));
  const listsLinks = $derived(answers(backend, 'workspaces.links'));
  const canAdd = $derived(answers(backend, 'workspaces.add_link'));
  const canRemove = $derived(answers(backend, 'workspaces.remove_link'));
  const canAsk = $derived(backend.groups.has('ordin') && answers(backend, 'ordin.send_message'));
  const ownFolder = $derived((backend.trees.get(workspaceId)?.places ?? []).find((p) => p.kind === 'workspace_folder') ?? null);
  const canFile = $derived(ownFolder !== null && answers(backend, 'workspaces.file_link'));

  // SM-LF-2: the folders each read level of the own folder holds, so a link filed in a folder that is not
  // there is drawn at the top (SA-SM-LF-01).
  const listed = new SvelteMap<string, string[]>();
  $effect(() => {
    filedLinks.set(workspaceId, docLinks);
  });
  const linksAt = (folder: string) => linksIn(docLinks, folder, listed);

  // SM-LF-4: the link whose Move to… picker is open.
  let filing = $state<SourceLink | null>(null);
  async function moveLinkTo(target: FolderTarget): Promise<ServiceError | null> {
    const link = filing;
    if (link === null) return null;
    const failed = await fileLink(backend, workspaceId, link, target.folder);
    if (failed !== null) return failed;
    filing = null;
    if (target.folder !== '' && ownFolder !== null) setUnfolded(ownFolder.id, target.folder, true);
    return null;
  }
  function askMoveLink(link: SourceLink): void {
    menuFor = null;
    filing = link;
  }

  // SM-LF-5: a link dropped on a folder row of the own folder, or on the Documents row (the top).
  let linkDropError = $state<ServiceError | null>(null);
  async function dropLink(folder: string): Promise<ServiceError | null> {
    const link = linkDrag.link;
    endLinkDrag();
    if (link === null) return null;
    return fileLink(backend, workspaceId, link, folder);
  }

  // SM-LF-6: Add to workspace for a folder; its links are added there.
  function addLinkIn(folder: string): void {
    if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(ADD_TO_WORKSPACE_SCREEN, folder));
  }
  let actionError = $state<ServiceError | null>(null);

  // SM-FO-1: what the root rows' menus do; a root that gains a folder or files is unfolded.
  // svelte-ignore state_referenced_locally
  const folders = new FolderActions(backend, app, workspaceId, (placeId, folder) => {
    if (folder !== '') return setUnfolded(placeId, folder, true);
    if (placeId === ownFolder?.id) open = true;
    const link = model.links.find((l) => l.place_id === placeId);
    if (link !== undefined && !itemsOpen.includes(link.id)) itemsOpen = [...itemsOpen, link.id];
    const team = teamDocs?.folders.find((f) => f.place_id === placeId);
    if (team !== undefined && !teamOpen.includes(team.key)) teamOpen = [...teamOpen, team.key];
  });
  const canShow = $derived(answers(backend, 'files.show_in_folder'));
  /** A root row that may be moved into: the own folder, or a This computer folder that is not a code repository. */
  const rootActions = (link: SourceLink): boolean => linkMovable(link.kind) && hasPlace(link);
  const rootOf = (placeId: string, name: string): FolderTarget => ({ placeId, folder: '', name });
  let showFailed = $state<ServiceError | null>(null);
  async function showRoot(placeId: string): Promise<void> {
    menuFor = null;
    const out = await backend.handle.call('files.show_in_folder', { place_id: placeId, path: '' });
    showFailed = out.kind === 'error' ? out.error : null;
  }
  function openRoot(target: FolderTarget): void {
    menuFor = null;
    if (app !== null) openFolder(app, backend.id, workspaceId, target, target.name);
  }

  // svelte-ignore state_referenced_locally
  const dropAttempt = new MoveAttempt(backend, app, workspaceId);
  let dropOn = $state<string | null>(null);
  let droppedOn = $state<string | null>(null);
  /** SM-LF-5 and SM-MV-4: the Documents row takes a dragged link (filed at the top) or an item (moved to the own folder's root). */
  function documentsDragOver(event: DragEvent): void {
    if (linkDrag.link !== null) {
      if (canFile && linkDragOver(event)) dropOn = 'documents';
      return;
    }
    if (ownFolder !== null && answers(backend, 'files.move') && dragOver(event, rootOf(ownFolder.id, t('tree-documents-root')))) dropOn = 'documents';
  }
  async function documentsDrop(event: DragEvent): Promise<void> {
    dropOn = null;
    if (linkDrag.link !== null) {
      if (!canFile) return;
      event.preventDefault();
      linkDropError = await dropLink('');
      return;
    }
    if (ownFolder === null) return;
    const source = dragging.source;
    const target = rootOf(ownFolder.id, t('tree-documents-root'));
    if (source === null || !answers(backend, 'files.move') || !dragOver(event, target)) return;
    endDrag();
    droppedOn = ownFolder.id;
    await dropAttempt.send(source, target);
  }
  function rowDragOver(event: DragEvent, target: MoveTarget): void {
    if (answers(backend, 'files.move') && dragOver(event, target)) dropOn = target.placeId;
  }
  async function rowDrop(event: DragEvent, target: MoveTarget): Promise<void> {
    const source = dragging.source;
    dropOn = null;
    if (source === null || !answers(backend, 'files.move') || !dragOver(event, target)) return;
    endDrag();
    droppedOn = target.placeId;
    await dropAttempt.send(source, target);
  }

  /** SM-RL-5: a Confluence link with a working copy offers the document menu for its page. */
  // spec: ordin-desktop/components/ScreensModule#SM-RL-5
  function offersPageMenu(link: SourceLink): boolean {
    return canAsk && link.kind === 'confluence_location' && hasPlace(link);
  }
  function hasMenu(link: SourceLink): boolean {
    return canRemove || offersPageMenu(link) || rootActions(link) || (canFile && link.state === 'active');
  }

  /** The linked page's file: the `.confluence.xhtml` at the working copy's root (WorkspaceService.md WS-RD-1). */
  async function pageFile(link: SourceLink): Promise<string | null> {
    const out = await backend.handle.call('files.list_folder', { place_id: link.place_id ?? '', folder: '', sort: 'name_asc' });
    if (out.kind === 'error') {
      actionError = out.error;
      return null;
    }
    return out.result.items.find((i) => !i.is_folder && i.name.endsWith('.confluence.xhtml'))?.path ?? null;
  }

  /**
   * SM-RL-6: a Confluence link to one page is that page in the tree. Its file and the folder its child pages
   * and attachments sit in (the file's path without the suffix, WS-RD-1), once read; `null` while not read.
   */
  // spec: ordin-desktop/components/ScreensModule#SM-RL-6
  interface LinkedPage {
    path: string;
    folder: string;
    hasChildren: boolean;
  }
  let pages = $state<Record<string, LinkedPage | null>>({});

  async function readPage(link: SourceLink): Promise<void> {
    const root = await backend.handle.call('files.list_folder', { place_id: link.place_id ?? '', folder: '', sort: 'name_asc' });
    if (root.kind === 'error') return;
    const file = root.result.items.find((i) => !i.is_folder && i.name.endsWith('.confluence.xhtml'));
    if (file === undefined) {
      pages[link.id] = null;
      return;
    }
    const folder = file.path.slice(0, -'.confluence.xhtml'.length);
    const under = await backend.handle.call('files.list_folder', { place_id: link.place_id ?? '', folder, sort: 'name_asc' });
    pages[link.id] = { path: file.path, folder, hasChildren: under.kind === 'ok' && under.result.items.length > 0 };
  }

  $effect(() => {
    for (const link of docLinks) {
      if (link.kind === 'confluence_location' && hasPlace(link)) void readPage(link);
    }
  });

  type AskText = MenuText;
  async function askAboutPage(link: SourceLink, text: AskText): Promise<void> {
    menuFor = null;
    const path = await pageFile(link);
    if (path === null) {
      if (actionError === null) actionError = { code: 'UI_PAGE_NOT_READ', message: t('tree-link-page-not-read') };
      return;
    }
    if (text !== 'block-ask-text-this' && app !== null) {
      app.shell.openWorkspaceTab(backend.id, workspaceId);
      if (app.shell.narrow) app.shell.conversationOverlayOpen = true;
    }
    const out = await askOrdin(backend, workspaceId, t(text, { title: link.display_name }), [{ kind: 'place_file', place_id: link.place_id ?? '', relative_path: path }], menuOf(text));
    actionError = out.kind === 'error' ? out.error : null;
  }

  $effect(() => {
    void revision;
    if (open && listsLinks) void model.load();
  });

  // SM-TW-SY-16: read on first drawing and on workspace_changed.
  // svelte-ignore state_referenced_locally
  const teamDocs = offersTeamWorkspace(backend, 'team_knowledge.status') ? new TeamDocuments(backend.handle, workspaceId) : null;
  $effect(() => {
    void revision;
    if (teamDocs !== null) void teamDocs.load();
  });
  /** The team documents folders opened in the tree, by key. */
  let teamOpen = $state<string[]>([]);
  function openTeamFolder(folder: TeamDocumentsFolderView): void {
    menuFor = null;
    if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.documents, folder.place_id), { title: folder.name });
    teamOpen = teamOpen.includes(folder.key) ? teamOpen.filter((k) => k !== folder.key) : [...teamOpen, folder.key];
  }

  function openDocuments(): void {
    open = !open;
    if (app !== null) openScreen(app, backend.id, workspaceId, SCREEN_IDS.documents);
  }

  function addDocuments(): void {
    if (app !== null) openScreen(app, backend.id, workspaceId, ADD_TO_WORKSPACE_SCREEN);
  }

  // A link's main action opens its place's documents and shows, under it, the place's folders and documents
  // (SM-RL-3). A Jira issue with a place is opened the same way, and its items found newer in Jira are drawn
  // under its documents with Bring in the new version (SM-WR-5 item 2, amended January 2026; user decision).
  // A remote link whose working copy does not exist yet shows its items under it (SM-WR-5).
  function openLink(link: SourceLink): void {
    menuFor = null;
    const page = pages[link.id];
    if (page != null) {
      if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.document, `${link.place_id}:${page.path}`), { title: link.display_name });
      if (page.hasChildren) itemsOpen = itemsOpen.includes(link.id) ? itemsOpen.filter((id) => id !== link.id) : [...itemsOpen, link.id];
      return;
    }
    if (hasPlace(link)) {
      if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.documents, link.place_id), { title: link.display_name });
    }
    itemsOpen = itemsOpen.includes(link.id) ? itemsOpen.filter((id) => id !== link.id) : [...itemsOpen, link.id];
  }

  /** A link whose working copy is a place: its documents are browsed and opened as a folder's are. */
  function hasPlace(link: SourceLink): boolean {
    return link.place_id != null && link.place_id !== '';
  }

  function askRemove(link: SourceLink): void {
    menuFor = null;
    model.askRemove(link);
  }

  async function confirmRemove(): Promise<void> {
    const link = model.removing;
    const name = await model.confirmRemove();
    if (name === null) return;
    // SM-OS-3: the place's documents screen and its documents' tabs close with the link.
    if (link?.place_id != null && link.place_id !== '') app?.screens.closeScreensFor('document_place', link.place_id);
    // SM-CL-7: what happened to a downloaded copy joins the status line.
    // spec: ordin-desktop/components/ScreensModule#SM-CL-7
    const copy = model.copyOutcome;
    if (copy?.kind === 'deleted') app?.shell.announce(t('remove-copy-deleted', { name }));
    else if (copy?.kind === 'kept') app?.shell.announce(`${t('remove-copy-kept', { name })} ${copy.error.message}`);
    else app?.shell.announce(t('remove-link-done', { name }));
  }

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }

  function menuKey(event: KeyboardEvent): void {
    if (event.key !== 'Escape') return;
    event.preventDefault();
    menuFor = null;
  }
</script>

<div role="treeitem" aria-selected="false" aria-expanded={listsLinks ? open : undefined} tabindex="-1" class="tree-leaf">
  <div class="tree-line">
    <button type="button" class="tree-row" data-row-key={ownFolder === null ? undefined : focusKey(ownFolder.id, '')} class:drop-target={dropOn === 'documents'} ondragover={documentsDragOver} ondragleave={() => (dropOn = null)} ondrop={(e) => void documentsDrop(e)} onclick={openDocuments} oncontextmenu={(e) => { if (ownFolder === null) return; e.preventDefault(); menuFor = 'own'; }}><span class="icon-tile"><Icon name="docs" /></span>{t('tree-documents')}</button>
    {#if canAdd || ownFolder !== null}
      <span class="tree-actions" class:shown={menuFor === 'own'}>
        {#if canAdd}<button type="button" class="tree-action" aria-label={t('tree-add-documents')} title={t('tree-add-documents')} onclick={addDocuments}><Icon name="plus" /></button>{/if}
        {#if ownFolder !== null}<button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === 'own'} aria-label={t('more-actions-for', { name: t('tree-documents') })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === 'own' ? null : 'own')}><Icon name="more" /></button>{/if}
      </span>
    {/if}
    {#if menuFor === 'own' && ownFolder !== null}
      <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: t('tree-documents') })} onkeydown={menuKey} use:focusFirst>
        {@render rootItems(rootOf(ownFolder.id, t('tree-documents-root')))}
      </div>
    {/if}
  </div>
  <ErrorLine error={linkDropError} />
  {#if teamDocs !== null && teamDocs.lines.length > 0}
    <div class="team-docs-lines" role="status" aria-live="polite">
      {#each teamDocs.lines as line (line.key)}
        <p class="team-docs-line"><span>{joinedLine(line)}</span><button type="button" onclick={() => teamDocs.dismiss(line.key)}>{t('team-docs-folder-dismiss')}</button></p>
      {/each}
    </div>
  {/if}
  {#if ownFolder !== null}{@render dropLines(ownFolder.id)}<FolderLine actions={folders} placeId={ownFolder.id} folder="" />{/if}
  {#if open && listsLinks}
    <ErrorLine error={model.error} onretry={() => void model.load()} />
    <ErrorLine error={actionError} />
    <ErrorLine error={showFailed} />
    {#if ownFolder !== null}
      <TreeFolder
        {backend}
        {workspaceId}
        placeId={ownFolder?.id ?? ''}
        depth={0}
        movable
        links={linksHere}
        linkCount={(folder) => linksAt(folder).length}
        onlinkdrop={canFile ? dropLink : undefined}
        onaddlink={canAdd ? addLinkIn : undefined}
        onlisted={(folder, inside) => listed.set(folder, inside)}
      />
    {:else}
      <div role="group" class="tree-group">
        {#each docLinks as link (link.id)}{@render linkRow(link, 0)}{/each}
      </div>
    {/if}
    {#if teamDocs !== null && teamDocs.folders.length > 0}
      <div role="group" class="tree-group">
        {#each teamDocs.folders as folder (folder.key)}{@render teamFolderRow(folder)}{/each}
      </div>
    {/if}
  {/if}
</div>

{#snippet teamFolderRow(folder: TeamDocumentsFolderView)}
  {@const target = { placeId: folder.place_id, folder: '', name: folder.name }}
  {@const menuKeyOf = `team:${folder.key}`}
  <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf" aria-expanded={teamOpen.includes(folder.key)}>
    <div class="tree-line">
      <button type="button" class="tree-row leaf tree-link" data-row-key={focusKey(folder.place_id, '')} class:drop-target={dropOn === folder.place_id} ondragover={(e) => rowDragOver(e, target)} ondragleave={() => (dropOn = null)} ondrop={(e) => void rowDrop(e, target)} onclick={() => openTeamFolder(folder)} oncontextmenu={(e) => { e.preventDefault(); e.stopPropagation(); menuFor = menuKeyOf; }}><span class="icon-tile"><Icon name="folder" /></span><span class="tree-link-name">{folder.name}</span></button>
      <span class="tree-actions" class:shown={menuFor === menuKeyOf}>
        <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === menuKeyOf} aria-label={t('more-actions-for', { name: folder.name })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === menuKeyOf ? null : menuKeyOf)}><Icon name="more" /></button>
      </span>
      {#if menuFor === menuKeyOf}
        <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: folder.name })} onkeydown={menuKey} use:focusFirst>
          {@render rootItems(rootOf(folder.place_id, folder.name))}
        </div>
      {/if}
    </div>
    {@render dropLines(folder.place_id)}
    <FolderLine actions={folders} placeId={folder.place_id} folder="" />
    {#if teamOpen.includes(folder.key)}
      <TreeFolder {backend} {workspaceId} placeId={folder.place_id} depth={1} movable />
    {/if}
  </div>
{/snippet}

{#snippet linksHere(folder: string, depth: number)}
  {#each linksAt(folder) as link (link.id)}{@render linkRow(link, depth)}{/each}
{/snippet}

{#snippet linkRow(link: SourceLink, depth: number)}
  {@const linkTarget = { placeId: link.place_id ?? '', folder: '', name: link.display_name }}
  {@const indent = `padding-inline-start: calc(2px + 28px + ${23 + depth * 14}px)`}
  <!-- spec: ordin-desktop/components/ScreensModule#SM-DND-1
  -->
  <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf" aria-expanded={pages[link.id] != null && !pages[link.id]?.hasChildren ? undefined : itemsOpen.includes(link.id)} draggable={canFile && link.state === 'active'} ondragstart={(e) => { e.stopPropagation(); if (canFile && link.state === 'active') startLinkDrag(e, link); }} ondragend={(e) => { e.stopPropagation(); endLinkDrag(); }}>
    <div class="tree-line">
      <button type="button" class="tree-row leaf tree-link" data-row-key={hasPlace(link) ? focusKey(link.place_id ?? '', '') : undefined} style={indent} class:drop-target={dropOn === link.place_id && hasPlace(link)} ondragover={(e) => { if (linkMovable(link.kind) && hasPlace(link)) rowDragOver(e, linkTarget); }} ondragleave={() => (dropOn = null)} ondrop={(e) => { if (linkMovable(link.kind) && hasPlace(link)) void rowDrop(e, linkTarget); }} onclick={() => openLink(link)} oncontextmenu={(e) => { if (!hasMenu(link)) return; e.preventDefault(); e.stopPropagation(); menuFor = link.id; }}><span class="icon-tile" data-tint={LINK_KIND_ICON[link.kind]?.tint}><Icon name={LINK_KIND_ICON[link.kind]?.icon ?? 'docs'} /></span><span class="tree-link-name">{link.display_name}</span></button>
      {#if hasMenu(link)}
        <span class="tree-actions" class:shown={menuFor === link.id}>
          <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuFor === link.id} aria-label={t('more-actions-for', { name: link.display_name })} title={t('more-actions-tip')} onclick={() => (menuFor = menuFor === link.id ? null : link.id)}><Icon name="more" /></button>
        </span>
        {#if menuFor === link.id}
          <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: link.display_name })} onkeydown={menuKey} use:focusFirst>
            {#if rootActions(link)}{@render rootItems(rootOf(link.place_id ?? '', link.display_name))}{/if}
            {#if offersPageMenu(link)}
              <button type="button" role="menuitem" disabled={isWaitingForServer(backend)} onclick={() => void askAboutPage(link, 'block-ask-text-this')}><Icon name="chat" />{t('block-ask-about-this')}</button>
              <button type="button" role="menuitem" disabled={isWaitingForServer(backend)} onclick={() => void askAboutPage(link, 'tree-ask-text-knowledge')}><Icon name="know" />{t('tree-add-to-knowledge')}</button>
              <button type="button" role="menuitem" disabled={isWaitingForServer(backend)} onclick={() => void askAboutPage(link, 'tree-ask-text-memory')}><Icon name="memory" />{t('tree-add-to-memory')}</button>
            {/if}
            {#if canFile && link.state === 'active'}<button type="button" role="menuitem" onclick={() => askMoveLink(link)}><Icon name="send" />{t('move-to')}</button>{/if}
            {#if canRemove}<button type="button" role="menuitem" class="danger" onclick={() => askRemove(link)}><Icon name="remove" />{t('tree-remove-link')}</button>{/if}
          </div>
        {/if}
      {/if}
    </div>
    {#if hasPlace(link)}{@render dropLines(link.place_id ?? '')}{/if}
    {#if rootActions(link)}<FolderLine actions={folders} placeId={link.place_id ?? ''} folder="" />{/if}
    {#if itemsOpen.includes(link.id)}
      {@const page = pages[link.id]}
      {#if page != null}
        <TreeFolder {backend} {workspaceId} placeId={link.place_id ?? ''} folder={page.folder} depth={depth + 1} />
      {:else if hasPlace(link)}
        <TreeFolder {backend} {workspaceId} placeId={link.place_id ?? ''} depth={depth + 1} movable={linkMovable(link.kind)} />
        {#if link.kind === 'jira_issue'}<LinkItems {backend} {workspaceId} sourceLinkId={link.id} changedOnly />{/if}
      {:else}
        <LinkItems {backend} {workspaceId} sourceLinkId={link.id} />
      {/if}
    {/if}
  </div>
{/snippet}

{#if filing !== null && ownFolder !== null}
  <FolderPicker
    {backend}
    {workspaceId}
    roots={[{ placeId: ownFolder.id, folder: '', name: t('tree-documents-root') }]}
    start={{ placeId: ownFolder.id, folder: filing.filed_in ?? '' }}
    verb={t('move-verb')}
    onchoose={moveLinkTo}
    oncancel={() => (filing = null)}
  />
{/if}

{#snippet rootItems(target: FolderTarget)}
  <button type="button" role="menuitem" onclick={() => openRoot(target)}><Icon name="open" />{t('folder-open')}</button>
  {#if folders.canCreateDocumentIn(target.placeId, target.folder)}<button type="button" role="menuitem" onclick={() => { menuFor = null; folders.startDocument(target); }}><Icon name="page" />{t('doc-new')}</button>{/if}
  {#if folders.canCreateIn(target.placeId, target.folder)}<button type="button" role="menuitem" onclick={() => { menuFor = null; folders.startNew(target); }}><Icon name="folder" />{t('folder-new')}</button>{/if}
  {#if folders.canAdd}<button type="button" role="menuitem" onclick={() => { menuFor = null; void folders.startAdd(target); }}><Icon name="plus" />{t('files-add')}</button>{/if}
  {#if canShow}<button type="button" role="menuitem" onclick={() => void showRoot(target.placeId)}><Icon name="folder" />{showInFolderText()}</button>{/if}
{/snippet}

<FolderDialogs {backend} {workspaceId} actions={folders} />

{#snippet dropLines(placeId: string)}
  {#if droppedOn === placeId}
    <ErrorLine error={dropAttempt.error} />
    {#if dropAttempt.done !== null}<p class="visually-hidden" role="status">{dropAttempt.done}</p>{/if}
  {/if}
{/snippet}

{#if dropAttempt.clash !== null}
  <ConfirmDialog title={t('move-clash', { name: dropAttempt.clash })} verb={t('move-keep-both')} destructive={false} onconfirm={() => void dropAttempt.keepBoth()} oncancel={() => dropAttempt.cancel()} />
{/if}

{#if model.removing !== null}
  {@const link = model.removing}
  <ConfirmDialog
    title={t('remove-link-title', { name: link.display_name })}
    body={t('remove-link-body')}
    verb={t('remove-link-verb')}
    onconfirm={() => void confirmRemove()}
    oncancel={() => model.cancelRemove()}
  >
    {#if link.kind === 'jira_issue'}<p class="dialog-body">{t('jira-remove-line')}</p>{/if}
    {#if model.copyFacts !== null}
      {@const facts = model.copyFacts}
      <fieldset class="dialog-body remove-copy">
        <legend>{t('remove-copy-label')}</legend>
        <label><input type="radio" name="remove-copy" checked={!model.deleteCopy} onchange={() => (model.deleteCopy = false)} />{t('remove-copy-keep')}</label>
        <label
          ><input
            type="radio"
            name="remove-copy"
            checked={model.deleteCopy}
            aria-describedby={model.deleteCopy && model.unsavedWork ? 'remove-copy-unsaved' : undefined}
            onchange={() => (model.deleteCopy = true)}
          />{t('remove-copy-delete')}</label
        >
        {#if model.deleteCopy && model.unsavedWork}
          <p id="remove-copy-unsaved" class="tone-warning">{t('remove-copy-unsaved', { files: facts.uncommitted_files, commits: facts.unpushed_commits, stashes: facts.stashes })}</p>
        {/if}
      </fieldset>
    {/if}
    <ErrorLine error={model.removeError} />
  </ConfirmDialog>
{/if}

<style>
  .remove-copy {
    border: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .remove-copy label {
    display: flex;
    gap: var(--space-06);
    align-items: center;
  }
  .tone-warning {
    color: var(--color-waiting-text);
    margin: 0;
  }
  /* A link row sits one level below the Documents row (the prototype's `.trow` at `--lv:2`). */
  .tree-link {
    padding-inline-start: calc(2px + 28px + 23px);
  }
  .drop-target {
    outline: 2px solid var(--color-focus, currentColor);
    outline-offset: -2px;
  }
  .team-docs-lines {
    padding-inline-start: calc(2px + 28px + 23px);
    margin: 0;
  }
  .team-docs-line {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-06);
    align-items: baseline;
    margin: 0;
  }
  .tree-link-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
