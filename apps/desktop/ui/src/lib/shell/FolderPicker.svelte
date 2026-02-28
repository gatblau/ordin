<script lang="ts">
  // The folder picker (ScreensModule.md SM-FO-6): a tree of folders only, read with `files.list_folder` one level
  // at a time, rooted at the places it is given; the folder it is opened with is chosen first. Beside the tree,
  // **New folder…** names a folder in the chosen one (SM-FO-3's dialog) and chooses it. One main action, named
  // by the caller; **Cancel** sends nothing. Folders more than `maxDepth` levels below a root are not drawn.
  // The own folder's `knowledge` folder is left out unless the picker is rooted inside it (SM-FO-12).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FO-6
  // spec: ordin-desktop/components/ScreensModule#SM-FO-12
  //
  // Under the own folder the picker lists its groups with the folders, read with `workspaces.groups` one level
  // at a time (SM-GR-5); **New folder…** there makes a group (`workspaces.create_group`, SM-GR-2). Its `.ordin`
  // listing folder is never drawn (SM-GR-6).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-GR-5
  // spec: ordin-desktop/components/ScreensModule#SM-GR-6
  import { onMount } from 'svelte';

  import { answers } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { ServiceError } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import FolderNameDialog from './FolderNameDialog.svelte';
  import { namedError } from './folder-actions.svelte';
  import { asFolder, bare, joined, type FolderTarget } from './folders.svelte';
  import { focusableIn, trapIndex } from './focus';
  import { foldersWithGroups, groupsIn, isGroupFolder, isOwnFolder, withoutKnowledge } from './own-folder';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    roots: FolderTarget[];
    /** The folder chosen when the picker opens. */
    start: { placeId: string; folder: string };
    verb: string;
    /** Folders deeper than this below their root are not drawn (FS-FO-3's 20; 4 below `knowledge/`). */
    maxDepth?: number;
    /** Sends the caller's command for the chosen folder; the error to draw, or `null` when done. */
    onchoose: (target: FolderTarget) => Promise<ServiceError | null>;
    oncancel: () => void;
  }
  let { backend, workspaceId, roots, start, verb, maxDepth = 20, onchoose, oncancel }: Props = $props();

  interface Row extends FolderTarget {
    depth: number;
    open: boolean;
    /** The root's folder this row hangs from, so the depth limit counts from it. */
    base: string;
  }

  // svelte-ignore state_referenced_locally
  let rows = $state<Row[]>(roots.map((r) => ({ ...r, folder: bare(r.folder), depth: 0, open: false, base: bare(r.folder) })));
  // svelte-ignore state_referenced_locally
  let chosen = $state<FolderTarget | null>(null);
  let error = $state<ServiceError | null>(null);
  let naming = $state(false);
  let sending = $state(false);
  let root = $state<HTMLElement | null>(null);
  let heading = $state<HTMLElement | null>(null);
  const headingId = `folder-pick-${Math.random().toString(36).slice(2, 10)}`;
  /** SM-GR-2: New folder… under the own folder makes a group. */
  const canCreate = (row: { placeId: string; folder: string }): boolean => answers(backend, isGroupFolder(backend, row.placeId, row.folder) ? 'workspaces.create_group' : 'files.create_folder');

  onMount(() => {
    const opener = document.activeElement;
    heading?.focus();
    void openTo(start.placeId, bare(start.folder));
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  });

  const same = (a: { placeId: string; folder: string }, b: { placeId: string; folder: string }): boolean => a.placeId === b.placeId && bare(a.folder) === bare(b.folder);
  const rowAt = (placeId: string, folder: string): Row | undefined => rows.find((r) => same(r, { placeId, folder }));

  /** Unfolds the rows down to `folder` and chooses it. */
  async function openTo(placeId: string, folder: string): Promise<void> {
    const base = rows.find((r) => r.depth === 0 && r.placeId === placeId && (r.folder === '' || folder === r.folder || folder.startsWith(`${r.folder}/`)));
    if (base === undefined) return;
    if (!base.open) await unfold(base);
    let at = base.folder;
    let row: Row | undefined = rowAt(base.placeId, base.folder);
    const rest = (base.folder === '' ? folder : folder.slice(base.folder.length)).split('/').filter((s) => s !== '');
    for (const segment of rest) {
      if (row === undefined) return;
      if (!row.open) await unfold(row);
      at = joined(at, segment);
      row = rowAt(placeId, at);
    }
    if (row !== undefined) chosen = { placeId: row.placeId, folder: row.folder, name: row.name };
  }

  async function unfold(row: Row): Promise<void> {
    const inKnowledge = row.base !== '';
    const grouped = !inKnowledge && isGroupFolder(backend, row.placeId, row.folder);
    const [out, inGroups] = await Promise.all([
      backend.handle.call('files.list_folder', { place_id: row.placeId, folder: asFolder(row.folder), sort: 'name_asc' }),
      grouped ? groupsIn(backend, workspaceId, row.folder) : Promise.resolve(null),
    ]);
    // SM-GR-4: a group with no folder on disk has no folder to list; its groups are still drawn.
    const missing = out.kind === 'error' && out.error.code === 'FILE_NOT_FOUND' && grouped;
    if (out.kind === 'error' && !missing) {
      error = out.error;
      return;
    }
    if (inGroups?.error != null) {
      error = inGroups.error;
      return;
    }
    const items = out.kind === 'ok' ? out.result.items : [];
    const listed = inKnowledge ? items : withoutKnowledge(items, isOwnFolder(backend, row.placeId));
    const folders = grouped ? foldersWithGroups(listed.filter((e) => e.is_folder), inGroups?.groups ?? [], row.placeId) : listed;
    const children: Row[] = folders
      .filter((e) => e.is_folder && row.depth + 1 <= maxDepth)
      .map((e) => ({ placeId: row.placeId, folder: bare(e.path), name: e.name, depth: row.depth + 1, open: false, base: row.base }));
    const at = rows.findIndex((r) => same(r, row));
    if (at < 0) return;
    rows = [...rows.slice(0, at), { ...row, open: true }, ...children, ...rows.slice(at + 1)];
  }

  function fold(row: Row): void {
    const at = rows.findIndex((r) => same(r, row));
    let end = at + 1;
    while (end < rows.length && (rows[end]?.depth ?? 0) > row.depth) end++;
    rows = [...rows.slice(0, at), { ...row, open: false }, ...rows.slice(end)];
  }

  const isChosen = (row: Row): boolean => chosen !== null && same(chosen, row);
  const chosenRow = $derived(chosen === null ? undefined : rowAt(chosen.placeId, chosen.folder));
  /** **New folder…** is offered while a folder below the depth limit is chosen. */
  const canNameHere = $derived(chosenRow !== undefined && canCreate(chosenRow) && chosenRow.depth < maxDepth);

  async function makeFolder(name: string): Promise<ServiceError | null> {
    const parent = chosenRow;
    if (parent === undefined) return null;
    const out = isGroupFolder(backend, parent.placeId, parent.folder)
      ? await backend.handle.call('workspaces.create_group', { workspace_id: workspaceId, parent: bare(parent.folder), name })
      : await backend.handle.call('files.create_folder', { workspace_id: workspaceId, place_id: parent.placeId, parent: asFolder(parent.folder), name });
    if (out.kind === 'error') return namedError(out.error, name);
    naming = false;
    backend.touchPlace(parent.placeId, [asFolder(parent.folder)]);
    const made: Row = { placeId: parent.placeId, folder: bare(out.result.path), name: out.result.name, depth: parent.depth + 1, open: false, base: parent.base };
    if (parent.open) {
      const at = rows.findIndex((r) => same(r, parent));
      rows = [...rows.slice(0, at + 1), made, ...rows.slice(at + 1)];
    } else await unfold(parent);
    chosen = { placeId: made.placeId, folder: made.folder, name: made.name };
    return null;
  }

  async function choose(): Promise<void> {
    if (chosen === null || sending) return;
    sending = true;
    try {
      error = await onchoose(chosen);
    } finally {
      sending = false;
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (naming) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      oncancel();
    } else if (event.key === 'Tab' && root !== null) {
      const items = [heading, ...focusableIn(root)].filter((x): x is HTMLElement => x !== null);
      const next = trapIndex(items.indexOf(document.activeElement as HTMLElement), items.length, event.shiftKey);
      if (next >= 0) {
        event.preventDefault();
        items[next]?.focus();
      }
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="dialog-backdrop">
  <div bind:this={root} class="dialog" role="dialog" aria-modal="true" aria-labelledby={headingId}>
    <h2 id={headingId} bind:this={heading} tabindex="-1">{t('folder-pick-title')}</h2>
    <ul class="pick-folders" role="tree" aria-labelledby={headingId}>
      {#each rows as row (`${row.placeId}:${row.folder}`)}
        <li role="treeitem" aria-selected={isChosen(row)} aria-expanded={row.open} style={`padding-inline-start: ${row.depth * 16}px`}>
          <button type="button" class="pick-twisty" aria-label={row.name} onclick={() => void (row.open ? fold(row) : unfold(row))}><span class="pick-chev" class:open={row.open}><Icon name="chev" /></span></button>
          <button type="button" class="pick-folder" class:chosen={isChosen(row)} onclick={() => (chosen = { placeId: row.placeId, folder: row.folder, name: row.name })}>
            <Icon name="folder" /><span>{row.name}</span>
          </button>
        </li>
      {/each}
    </ul>
    <ErrorLine {error} />
    <div class="dialog-buttons">
      <button type="button" class="go" data-default="true" disabled={chosen === null || sending} onclick={() => void choose()}>{verb}</button>
      {#if canNameHere}<button type="button" onclick={() => (naming = true)}>{t('folder-new')}</button>{/if}
      <button type="button" onclick={oncancel}>{t('confirm-cancel')}</button>
    </div>
  </div>
</div>
{#if naming && chosen !== null}
  <FolderNameDialog title={t('folder-new-title', { folder: chosen.name })} verb={t('folder-create')} onsubmit={makeFolder} oncancel={() => (naming = false)} />
{/if}

<style>
  .pick-folders {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
    max-height: 320px;
    overflow-y: auto;
  }
  .pick-folders li {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .pick-twisty,
  .pick-folder {
    border: 0;
    background: none;
    color: inherit;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px;
    border-radius: 4px;
  }
  .pick-folder {
    flex: 1;
    min-width: 0;
    text-align: start;
  }
  .pick-chev {
    display: inline-flex;
    transform: rotate(-90deg);
  }
  .pick-chev.open {
    transform: none;
  }
  .pick-folder.chosen {
    background: var(--color-selected, var(--color-hover));
  }
</style>
