// What the Knowledge row lists when unfolded (ScreensModule.md SM-KT-2): one row per team folder, by name,
// with its pages under it, then the workspace's own pages at the top level. Removed pages, pages from
// agents and files not adopted are not listed. At a level of more than 10 pages, the 10 most recently
// changed are drawn first, still by title, and **Show all…** draws the rest.
//
// spec: ordin-desktop/components/ScreensModule#SM-KT-2
//
// SM-FO-8: the workspace's own pages are drawn by their folder below `knowledge/` (`own_folder`): folder rows by
// name before the pages of their level, each level following SM-KT-2.3. Empty folders, read from the own
// folder's `knowledge/` with `files.list_folder`, are drawn too.
// spec: ordin-desktop/components/ScreensModule#SM-FO-8
import { SvelteSet } from 'svelte/reactivity';

import type { PageListing, PageSummary } from '../service-api/types.gen';

/** The deepest a folder below `knowledge/` may be and still hold pages (KS-FO-2, SM-FO-10). */
export const KNOWLEDGE_FOLDER_LEVELS = 4;

/** Pages created with **New page…** that open ready to edit (SM-FO-9), by page id. */
export const editOnOpen = new SvelteSet<string>();

/** A folder of the own pages: its name, its path below `knowledge/` (`a/b`), its folders and its pages. */
export interface OwnFolder {
  name: string;
  path: string;
  folders: OwnFolder[];
  pages: PageSummary[];
}

/** Pages shown at a level before **Show all…** (SM-KT-2.3). */
export const FIRST_SHOWN = 10;

export interface KnowledgeFolder {
  name: string;
  description: string | null;
  pages: PageSummary[];
}

export interface KnowledgeTree {
  folders: KnowledgeFolder[];
  /** The own pages at the top level (`own.pages`). */
  pages: PageSummary[];
  /** The own pages by folder (SM-FO-8). */
  own: OwnFolder;
}

const byName = (a: string, b: string): number => {
  const x = a.toLocaleLowerCase();
  const y = b.toLocaleLowerCase();
  return x < y ? -1 : x > y ? 1 : 0;
};

const byTitle = (a: PageSummary, b: PageSummary): number => byName(a.title, b.title);

const listed = (p: PageSummary): boolean => p.state !== 'removed';

/** The own pages by folder, with the empty folders `folders` names (paths below `knowledge/`). */
export function ownTree(pages: PageSummary[], folders: Iterable<string> = []): OwnFolder {
  const root: OwnFolder = { name: '', path: '', folders: [], pages: [] };
  const at = (path: string): OwnFolder => {
    let node = root;
    let acc = '';
    for (const segment of path.split('/').filter((s) => s !== '')) {
      acc = acc === '' ? segment : `${acc}/${segment}`;
      let child = node.folders.find((f) => f.name === segment);
      if (child === undefined) {
        child = { name: segment, path: acc, folders: [], pages: [] };
        node.folders.push(child);
      }
      node = child;
    }
    return node;
  };
  for (const folder of folders) at(folder);
  for (const page of pages) at(page.own_folder ?? '').pages.push(page);
  const order = (node: OwnFolder): void => {
    node.folders.sort((a, b) => byName(a.name, b.name));
    node.pages.sort(byTitle);
    node.folders.forEach(order);
  };
  order(root);
  return root;
}

/** The folders and top-level pages of a listing, each level ordered by name (SM-KT-2.1 to 2.3). */
export function knowledgeTree(listing: PageListing, emptyFolders: Iterable<string> = []): KnowledgeTree {
  const folders = new Map<string, KnowledgeFolder>();
  for (const page of listing.from_other_teams.filter(listed)) {
    const name = page.folder ?? '';
    let folder = folders.get(name);
    if (folder === undefined) {
      folder = { name, description: page.folder_description ?? null, pages: [] };
      folders.set(name, folder);
    }
    folder.pages.push(page);
  }
  for (const folder of folders.values()) folder.pages.sort(byTitle);
  const own = ownTree(listing.this_workspace.filter(listed), emptyFolders);
  return {
    folders: [...folders.values()].sort((a, b) => byName(a.name, b.name)),
    pages: own.pages,
    own,
  };
}

/**
 * The pages drawn at one level: all of them when `all` is set or there are at most 10; otherwise the 10
 * most recently changed, by title (SM-KT-2.3). `more` says whether **Show all…** is drawn.
 */
export function shownAtLevel(pages: PageSummary[], all: boolean): { shown: PageSummary[]; more: boolean } {
  if (all || pages.length <= FIRST_SHOWN) return { shown: pages, more: false };
  const newest = [...pages].sort((a, b) => (a.last_changed_at < b.last_changed_at ? 1 : a.last_changed_at > b.last_changed_at ? -1 : 0)).slice(0, FIRST_SHOWN);
  return { shown: newest.sort(byTitle), more: true };
}
