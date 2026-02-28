<script lang="ts">
  // The Move dialog (ScreensModule.md SM-MV-3, SM-MV-5, SM-MV-6): the open workspace's own folder and each
  // This computer folder that may be moved into, as a tree of folders only, read with `files.list_folder`
  // one level at a time. The folder the item is in and, for a folder, itself and those under it are shown
  // but cannot be chosen. One main action, **Move here**; a name already there asks Keep both or Cancel; any
  // other refusal is drawn here and the dialog stays open.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-MV-3
  // spec: ordin-desktop/components/ScreensModule#SM-MV-5
  //
  // Under Documents the dialog lists the own folder's groups with its folders, read with `workspaces.groups`
  // one level at a time (SM-GR-5); a move into a group with no folder makes it (ServiceApi.md SVC-GR-6). The
  // `.ordin` listing folder is never drawn (SM-GR-6).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-GR-5
  // spec: ordin-desktop/components/ScreensModule#SM-GR-6
  import { onMount } from 'svelte';

  import { answers } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { BackendState } from '../store/backend-state.svelte';
  import ConfirmDialog from '../views/ConfirmDialog.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { appOrNull } from '../views/fixed/util';
  import { focusableIn, trapIndex } from './focus';
  import { canMoveInto, linkMovable, MoveAttempt, type MoveSource, type MoveTarget } from './move.svelte';
  import { foldersWithGroups, groupsIn, isGroupFolder, isOwnFolder, withoutKnowledge } from './own-folder';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    source: MoveSource;
    /** The done line once the item moved (SM-MV-6), `null` when nothing moved. */
    onclose: (done: string | null) => void;
  }
  let { backend, workspaceId, source, onclose }: Props = $props();

  interface Row extends MoveTarget {
    depth: number;
    open: boolean;
    read: boolean;
  }

  // svelte-ignore state_referenced_locally
  const attempt = new MoveAttempt(backend, appOrNull(), workspaceId);
  let rows = $state<Row[]>([]);
  let chosen = $state<MoveTarget | null>(null);
  const headingId = `move-${Math.random().toString(36).slice(2, 10)}`;
  let root = $state<HTMLElement | null>(null);
  let heading = $state<HTMLElement | null>(null);

  onMount(() => {
    const opener = document.activeElement;
    heading?.focus();
    void loadPlaces();
    return () => {
      if (opener instanceof HTMLElement) opener.focus();
    };
  });

  /** The workspace's own folder first, then each This computer folder that is not a code repository. */
  async function loadPlaces(): Promise<void> {
    const places: Row[] = [];
    const own = (backend.trees.get(workspaceId)?.places ?? []).find((p) => p.kind === 'workspace_folder');
    // SM-LF-8: the own folder's root row is "Documents".
    // spec: ordin-desktop/components/ScreensModule#SM-LF-8
    if (own !== undefined) places.push({ placeId: own.id, folder: '', name: t('tree-documents-root'), depth: 0, open: false, read: false });
    if (answers(backend, 'workspaces.links')) {
      const out = await backend.handle.call('workspaces.links', { workspace_id: workspaceId });
      if (out.kind === 'ok') {
        for (const link of out.result) {
          if (link.state === 'active' && linkMovable(link.kind) && link.place_id != null && link.place_id !== '') {
            places.push({ placeId: link.place_id, folder: '', name: link.display_name, depth: 0, open: false, read: false });
          }
        }
      } else attempt.error = out.error;
    }
    rows = places;
  }

  async function toggle(row: Row): Promise<void> {
    if (row.open) {
      const at = rows.indexOf(row);
      let end = at + 1;
      while (end < rows.length && (rows[end]?.depth ?? 0) > row.depth) end++;
      rows = [...rows.slice(0, at), { ...row, open: false }, ...rows.slice(end)];
      return;
    }
    const grouped = isGroupFolder(backend, row.placeId, row.folder);
    const [out, inGroups] = await Promise.all([
      backend.handle.call('files.list_folder', { place_id: row.placeId, folder: row.folder, sort: 'name_asc' }),
      grouped ? groupsIn(backend, workspaceId, row.folder) : Promise.resolve(null),
    ]);
    // SM-GR-4: a group with no folder on disk has no folder to list; its groups are still drawn.
    const missing = out.kind === 'error' && out.error.code === 'FILE_NOT_FOUND' && grouped;
    if (out.kind === 'error' && !missing) {
      attempt.error = out.error;
      return;
    }
    if (inGroups?.error != null) {
      attempt.error = inGroups.error;
      return;
    }
    const listed = withoutKnowledge(out.kind === 'ok' ? out.result.items : [], isOwnFolder(backend, row.placeId)).filter((e) => e.is_folder);
    const children: Row[] = (grouped ? foldersWithGroups(listed, inGroups?.groups ?? [], row.placeId) : listed)
      .map((e) => ({ placeId: row.placeId, folder: e.path.replace(/\/+$/, ''), name: e.name, depth: row.depth + 1, open: false, read: false }));
    const at = rows.findIndex((r) => r.placeId === row.placeId && r.folder === row.folder);
    if (at < 0) return;
    rows = [...rows.slice(0, at), { ...row, open: true, read: true }, ...children, ...rows.slice(at + 1)];
  }

  const choosable = (row: Row): boolean => canMoveInto(source, row);
  const isChosen = (row: Row): boolean => chosen !== null && chosen.placeId === row.placeId && chosen.folder === row.folder;

  async function moveHere(): Promise<void> {
    if (chosen === null) return;
    if (await attempt.send(source, chosen)) onclose(attempt.done);
  }

  async function keepBoth(): Promise<void> {
    if (await attempt.keepBoth()) onclose(attempt.done);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (attempt.clash !== null) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      onclose(null);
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
    <h2 id={headingId} bind:this={heading} tabindex="-1">{t('move-title', { name: source.name })}</h2>
    <ul class="move-folders" role="tree" aria-labelledby={headingId}>
      {#each rows as row (`${row.placeId}:${row.folder}`)}
        <li role="treeitem" aria-selected={isChosen(row)} aria-expanded={row.open} style={`padding-inline-start: ${row.depth * 16}px`}>
          <button type="button" class="move-twisty" aria-label={row.name} onclick={() => void toggle(row)}><span class="move-chev" class:open={row.open}><Icon name="chev" /></span></button>
          <button type="button" class="move-folder" class:chosen={isChosen(row)} disabled={!choosable(row)} onclick={() => (chosen = { placeId: row.placeId, folder: row.folder, name: row.name })}>
            <Icon name="folder" /><span>{row.name}</span>
          </button>
        </li>
      {/each}
    </ul>
    <ErrorLine error={attempt.error} />
    <div class="dialog-buttons">
      <button type="button" class="go" data-default="true" disabled={chosen === null} onclick={() => void moveHere()}>{t('move-verb')}</button>
      <button type="button" onclick={() => onclose(null)}>{t('confirm-cancel')}</button>
    </div>
  </div>
</div>
{#if attempt.clash !== null}
  <ConfirmDialog title={t('move-clash', { name: attempt.clash })} verb={t('move-keep-both')} destructive={false} onconfirm={() => void keepBoth()} oncancel={() => attempt.cancel()} />
{/if}

<style>
  .move-folders {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
    max-height: 320px;
    overflow-y: auto;
  }
  .move-folders li {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .move-twisty,
  .move-folder {
    border: 0;
    background: none;
    color: inherit;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px;
    border-radius: 4px;
  }
  .move-folder {
    flex: 1;
    min-width: 0;
    text-align: start;
  }
  .move-chev {
    display: inline-flex;
    transform: rotate(-90deg);
  }
  .move-chev.open {
    transform: none;
  }
  .move-folder:disabled {
    color: var(--color-text-muted);
  }
  .move-folder.chosen {
    background: var(--color-selected, var(--color-hover));
  }
</style>
