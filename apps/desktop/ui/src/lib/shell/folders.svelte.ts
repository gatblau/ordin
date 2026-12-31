// Folders as first-class rows (ScreensModule.md SM-FO-1 to SM-FO-7, SM-FO-11): what the tree, the
// Documents screen and the folder dialogs share. A folder is named by its place and its path inside the
// place, without the trailing `/`; "" is the place's root.
//
// spec: ordin-desktop/components/ScreensModule#SM-FO-2
// spec: ordin-desktop/components/ScreensModule#SM-FO-11
import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import type { BackendId } from '../backend/backend';
import type { AppContext } from './context';
import { openScreen } from './open-item';
import { makeKey, SCREEN_IDS } from './screens';

/** A folder of a place, and its name for the person (the place's name for its root). */
export interface FolderTarget {
  placeId: string;
  folder: string;
  name: string;
}

/** `a/b/` → `a/b`; the root stays "". */
export const bare = (path: string): string => path.replace(/^\/+/, '').replace(/\/+$/, '');
/** The form the File Service lists a folder with: `a/b/`, and "" for the root. */
export const asFolder = (path: string): string => (bare(path) === '' ? '' : `${bare(path)}/`);
/** The folder a path is in: `a/b/c` → `a/b`, `c` → "". */
export const parentOf = (path: string): string => {
  const clean = bare(path);
  const at = clean.lastIndexOf('/');
  return at < 0 ? '' : clean.slice(0, at);
};
/** A folder joined with a name. */
export const joined = (folder: string, name: string): string => (bare(folder) === '' ? name : name === '' ? bare(folder) : `${bare(folder)}/${name}`);

/** SM-FO-11: whether a `place_changed` set names this folder, or every folder. */
export function changedHere(folders: readonly string[], folder: string): boolean {
  const mine = bare(folder);
  return folders.some((f) => f === '*' || bare(f) === mine);
}

const rowKey = (placeId: string, folder: string): string => `${placeId}:${bare(folder)}`;

/** The unfolded folder rows of the Documents tree, kept across a rename (SM-FO-4). */
export const unfolded = new SvelteSet<string>();
export const isUnfolded = (placeId: string, folder: string): boolean => unfolded.has(rowKey(placeId, folder));
export function setUnfolded(placeId: string, folder: string, on: boolean): void {
  if (on) unfolded.add(rowKey(placeId, folder));
  else unfolded.delete(rowKey(placeId, folder));
}
/** SM-FO-4: every unfolded row at or under `from` stays unfolded under `to`. */
export function renameUnfolded(placeId: string, from: string, to: string): void {
  const old = rowKey(placeId, from);
  for (const key of [...unfolded]) {
    if (key === old || key.startsWith(`${old}/`)) {
      unfolded.delete(key);
      unfolded.add(rowKey(placeId, to) + key.slice(old.length));
    }
  }
}

/** The row that takes focus once it is drawn (SM-FO-3: the new folder). */
export const focusNext = $state<{ key: string | null }>({ key: null });
export const focusKey = rowKey;

/**
 * SM-ND-2: the new document whose name is being typed: in which backend and workspace, in which folder, and
 * whether its row stands in the tree or in the Documents screen's list.
 */
// spec: ordin-desktop/components/ScreensModule#SM-ND-2
export interface NewDocument {
  where: 'tree' | 'screen';
  scope: string;
  target: FolderTarget;
}
export const newDocument = $state<{ at: NewDocument | null }>({ at: null });
export const newDocumentScope = (backend: BackendId, workspaceId: string): string => `${backend}:${workspaceId}`;
/** The new document's row, when it stands in this folder. */
export function newDocumentIn(where: NewDocument['where'], scope: string, placeId: string, folder: string): NewDocument | null {
  const at = newDocument.at;
  return at !== null && at.where === where && at.scope === scope && rowKey(at.target.placeId, at.target.folder) === rowKey(placeId, folder) ? at : null;
}
/** SM-ND-3: the documents just made (`<place id>:<path>`), whose page opens ready to edit. */
export const openToEdit = new Set<string>();

/** SM-FO-2: the folder each `documents:<place id>` screen was last asked to show, by backend and place. */
export const documentsFolder = new SvelteMap<string, { folder: string; asked: number }>();
let asked = 0;
export const documentsFolderKey = (backend: BackendId, placeId: string): string => `${backend}:${placeId}`;

/** SM-FO-2 **Open**: the place's Documents screen, opened or brought to the front, showing `folder`. */
export function openFolder(app: AppContext, backend: BackendId, workspaceId: string, target: FolderTarget, title: string): void {
  asked++;
  documentsFolder.set(documentsFolderKey(backend, target.placeId), { folder: bare(target.folder), asked });
  openScreen(app, backend, workspaceId, makeKey(SCREEN_IDS.documents, target.placeId), { title });
}
