// Links filed in the own folder's folders (ScreensModule.md SM-LF-1 to SM-LF-9). The Documents row reads a
// workspace's links once with `workspaces.links` and keeps them here, so every level of the tree, the bin
// question and the drag of a link read the same list. A link is moved with `workspaces.file_link`.
//
// spec: ordin-desktop/components/ScreensModule#SM-LF-2
// spec: ordin-desktop/components/ScreensModule#SM-LF-5
import { SvelteMap } from 'svelte/reactivity';

import type { ServiceError, SourceLink } from '../service-api/types.gen';
import type { BackendState } from '../store/backend-state.svelte';

/** The links of each workspace as the Documents row last read them. */
export const filedLinks = new SvelteMap<string, SourceLink[]>();

/** The link being dragged in the tree; `null` when none is. */
export const linkDrag = $state<{ link: SourceLink | null }>({ link: null });

const bare = (path: string): string => path.replace(/\/+$/, '');

/** True when `path` is `folder` or below it (`designs` holds `designs/2026`, not `designsX`). */
export function atOrBelow(path: string, folder: string): boolean {
  const p = bare(path);
  const f = bare(folder);
  return p === f || p.startsWith(`${f}/`);
}

/** The own folder's `knowledge` folder never holds a link (WorkspaceService.md *Filing path*). */
const inKnowledge = (folder: string): boolean => folder === 'knowledge' || folder.startsWith('knowledge/');

/**
 * SM-LF-2: the active links filed in `folder` ("" for the top), by display name. At the top also every
 * proposed link, and every link filed in a folder the tree knows is not there (SA-SM-LF-01): `listed` maps a
 * level already read to the folders it holds.
 */
export function linksIn(links: readonly SourceLink[], folder: string, listed: ReadonlyMap<string, readonly string[]>): SourceLink[] {
  const here = bare(folder);
  const missing = (filed: string): boolean => {
    if (inKnowledge(filed)) return true;
    const at = filed.lastIndexOf('/');
    const parent = at < 0 ? '' : filed.slice(0, at);
    const children = listed.get(parent);
    return children !== undefined && !children.includes(filed);
  };
  return links
    .filter((l) => {
      const filed = bare(l.filed_in ?? '');
      if (here === '') return l.state !== 'active' || filed === '' || missing(filed);
      return l.state === 'active' && filed === here && !missing(filed);
    })
    .sort((a, b) => a.display_name.localeCompare(b.display_name));
}

/** SM-LF-7: how many links are filed at or below `folder`. */
export function linksUnder(workspaceId: string, folder: string): number {
  return (filedLinks.get(workspaceId) ?? []).filter((l) => l.state === 'active' && bare(l.filed_in ?? '') !== '' && atOrBelow(l.filed_in ?? '', folder)).length;
}

/** `workspaces.file_link`; the error to draw, or `null` once filed (the tree then reads the links again). */
export async function fileLink(backend: BackendState, workspaceId: string, link: SourceLink, folder: string): Promise<ServiceError | null> {
  if (bare(link.filed_in ?? '') === bare(folder)) return null;
  const out = await backend.handle.call('workspaces.file_link', { source_link_id: link.id, folder: bare(folder) });
  if (out.kind === 'error') return out.error;
  const links = filedLinks.get(workspaceId);
  if (links !== undefined) filedLinks.set(workspaceId, links.map((l) => (l.id === link.id ? out.result : l)));
  return null;
}

export function startLinkDrag(event: DragEvent, link: SourceLink): void {
  linkDrag.link = link;
  if (event.dataTransfer != null) {
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('application/x-ordin-link', '1');
  }
}

export function endLinkDrag(): void {
  linkDrag.link = null;
}

/** A row that takes a dragged link (a folder of the own folder, or the Documents row): the drop is allowed. */
export function linkDragOver(event: DragEvent): boolean {
  if (linkDrag.link === null) return false;
  event.preventDefault();
  if (event.dataTransfer != null) event.dataTransfer.dropEffect = 'move';
  return true;
}
