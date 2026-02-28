// The workspace's own folder keeps its knowledge pages in its `knowledge` folder (KnowledgeService.md). Those
// pages are shown under Knowledge only, so every list of the own folder under Documents leaves that folder
// out (user decision, February 2026). The pages stay on disk and the Knowledge screen reads them as before;
// only the Documents lists, the move dialog and the task's document browser skip them.
//
// The own folder's `.ordin` folder holds the listing written for the agents (FileService.md FS-GR-3); it is
// never drawn in the tree, a picker or the Documents screen (SM-GR-6), so the same lists leave it out too.
//
// spec: ordin-desktop/components/ScreensModule#SM-GR-6
//
// The folder rows of the own folder are groups (SM-GR-1): a level draws the folders on disk together with the
// groups `workspaces.groups` returns, which are the groups with no folder on disk.
//
// spec: ordin-desktop/components/ScreensModule#SM-GR-1
import { answers } from '../backend/groups';
import type { FileEntry, GroupEntry, ServiceError } from '../service-api/types.gen';
import type { BackendState } from '../store/backend-state.svelte';

/** The folder of the own folder that holds the knowledge pages. */
export const KNOWLEDGE_FOLDER = 'knowledge';

/** Whether a place is a workspace's own folder (`workspace_folder`), from the trees already read. */
export function isOwnFolder(backend: Pick<BackendState, 'trees'>, placeId: string): boolean {
  for (const tree of backend.trees.values()) {
    if ((tree.places ?? []).some((p) => p.id === placeId && p.kind === 'workspace_folder')) return true;
  }
  return false;
}

/** Whether a path of the own folder is the knowledge folder or inside it. */
export function isKnowledgePath(path: string): boolean {
  const clean = path.replace(/^\/+/, '').replace(/\/+$/, '');
  return clean === KNOWLEDGE_FOLDER || clean.startsWith(`${KNOWLEDGE_FOLDER}/`);
}

/** The folder at the own folder's root that holds the agents' listing (FileService.md FS-GR-3). */
export const LISTING_FOLDER = '.ordin';

/** Whether a path of the own folder is the listing folder or inside it. */
export function isListingPath(path: string): boolean {
  const clean = path.replace(/^\/+/, '').replace(/\/+$/, '');
  return clean === LISTING_FOLDER || clean.startsWith(`${LISTING_FOLDER}/`);
}

/** The entries of a list with the knowledge folder and the listing folder (SM-GR-6) left out when the place is the own folder. */
export function withoutKnowledge<T extends { path: string }>(items: T[], ownFolder: boolean): T[] {
  return ownFolder ? items.filter((e) => !isKnowledgePath(e.path) && !isListingPath(e.path)) : items;
}

/** Whether a folder of a place is one of the own folder's groups: the own folder, outside its knowledge folder. */
export function isGroupFolder(backend: Pick<BackendState, 'trees'>, placeId: string, folder: string): boolean {
  return isOwnFolder(backend, placeId) && !isKnowledgePath(folder);
}

/**
 * SM-GR-1: the groups with no folder on disk in a level of the own folder (`parent` "" the top), read with
 * `workspaces.groups`; none when the backend does not answer it.
 */
export async function groupsIn(backend: BackendState, workspaceId: string, parent: string): Promise<{ groups: GroupEntry[]; error: ServiceError | null }> {
  if (!answers(backend, 'workspaces.groups')) return { groups: [], error: null };
  const out = await backend.handle.call('workspaces.groups', { workspace_id: workspaceId, parent: parent.replace(/^\/+/, '').replace(/\/+$/, '') });
  if (out.kind === 'error') return { groups: [], error: out.error };
  return { groups: out.result.filter((g) => !isListingPath(g.path) && !isKnowledgePath(g.path)), error: null };
}

/** A group with no folder drawn as a folder row of a place (a folder's path ends with `/`). */
export function groupAsEntry(group: GroupEntry, placeId: string): FileEntry {
  return { changed_at: '', has_versions: false, is_folder: true, kind: '', name: group.name, path: `${group.path}/`, place_id: placeId, size_bytes: 0 };
}

/** SM-GR-1: the folders of a level and its groups with no folder, sorted together by name; a path in both is drawn once. */
export function foldersWithGroups(folders: FileEntry[], groups: GroupEntry[], placeId: string): FileEntry[] {
  const seen = new Set(folders.map((f) => f.path.replace(/\/+$/, '')));
  const extra = groups.filter((g) => !seen.has(g.path)).map((g) => groupAsEntry(g, placeId));
  return [...folders, ...extra].sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }));
}
