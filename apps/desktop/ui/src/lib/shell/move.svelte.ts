// Moving a file or folder within the workspace, and showing it in Finder or Explorer (ScreensModule.md
// SM-MV-1 to SM-MV-8; FileService.md FS-MV; OrdinDesktop.md DSK-SIF). **Move to…** and dragging send the
// same `files.move`; a name already there asks Keep both or Cancel (no Replace: FS-MV-4, narrowed
// 2026-02-18). After a move the trees read their folders again and an open document tab follows its file.
//
// spec: ordin-desktop/components/ScreensModule#SM-MV-1
// spec: ordin-desktop/components/ScreensModule#SM-MV-5
// spec: ordin-desktop/components/ScreensModule#SM-MV-6
// spec: ordin-desktop/components/ScreensModule#SM-MV-7
import { t } from '../i18n/fluent';
import type { Moved, ServiceError, SourceLinkKind } from '../service-api/types.gen';
import type { BackendState } from '../store/backend-state.svelte';
import type { AppContext } from './context';
import { itemOfTab } from './screen-area.svelte';
import { makeKey, SCREEN_IDS } from './screens';

/** What is being moved: a file or a folder of a place (a folder's path without its trailing `/`). */
export interface MoveSource {
  placeId: string;
  path: string;
  name: string;
  isFolder: boolean;
  /** An own knowledge page or folder: it may be dropped only inside `knowledge/` (SM-FO-10). */
  knowledge?: boolean;
  /** An own knowledge page, whose file path is read with `knowledge.get` when it is dropped. */
  pageId?: string;
}

/** Where it goes: a folder of a place, "" for the place's root. */
export interface MoveTarget {
  placeId: string;
  folder: string;
  /** The folder's name for the person: the place's name for its root. */
  name: string;
}

/** SM-MV-1: the link kinds whose rows may be moved into or out of; a code repository and remote links may not. */
export function linkMovable(kind: SourceLinkKind): boolean {
  return kind === 'local_folder';
}

/** SM-MV-7: the words of the item by platform. */
export function showInFolderText(): string {
  const mac = typeof navigator !== 'undefined' && /Mac/.test(navigator.platform);
  return t(mac ? 'show-in-finder' : 'show-in-folder');
}

const bare = (path: string): string => path.replace(/\/+$/, '');
const parentOf = (path: string): string => {
  const at = bare(path).lastIndexOf('/');
  return at < 0 ? '' : bare(path).slice(0, at);
};

/** SM-MV-3: the folder the item is in, and for a folder itself and those under it, cannot be chosen. */
export function canMoveInto(source: MoveSource, target: MoveTarget): boolean {
  if (source.placeId !== target.placeId) return true;
  const from = bare(source.path);
  const to = bare(target.folder);
  if (to === parentOf(from)) return false;
  return !(source.isFolder && (to === from || to.startsWith(`${from}/`)));
}

/** The item being dragged in the tree; `null` when nothing of Ordin's is (a drag from outside is `files.import`). */
export const dragging = $state<{ source: MoveSource | null }>({ source: null });

/** SM-MV-4: drag data carries nothing of the item, so a drop from outside is never taken for a move. */
export function startDrag(event: DragEvent, source: MoveSource): void {
  dragging.source = source;
  if (event.dataTransfer !== null) {
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('application/x-ordin-move', '1');
  }
}

export function endDrag(): void {
  dragging.source = null;
}

/** A row that would take the drop: it is marked, and the drop allowed. */
export function dragOver(event: DragEvent, target: MoveTarget): boolean {
  const source = dragging.source;
  if (source === null || !canMoveInto(source, target)) return false;
  // SM-FO-10: an own knowledge page or folder stays inside `knowledge/`; elsewhere the pointer says no.
  // spec: ordin-desktop/components/ScreensModule#SM-FO-10
  const inKnowledge = target.folder === 'knowledge' || target.folder.startsWith('knowledge/');
  if (source.knowledge === true && !inKnowledge) return false;
  event.preventDefault();
  if (event.dataTransfer !== null) event.dataTransfer.dropEffect = 'move';
  return true;
}

/**
 * One move the person asked for, with its question and its outcome. The component that started it draws
 * the clash question (SM-MV-5), the error and the done line (SM-MV-6).
 */
export class MoveAttempt {
  /** The name already there, while Keep both or Cancel is asked. */
  clash = $state<string | null>(null);
  error = $state<ServiceError | null>(null);
  done = $state<string | null>(null);
  #pending: { source: MoveSource; target: MoveTarget } | null = null;

  constructor(
    private readonly backend: BackendState,
    private readonly app: AppContext | null,
    private readonly workspaceId: string,
  ) {}

  /** Sends `files.move`; true when it moved. */
  async send(source: MoveSource, target: MoveTarget, onClash: 'ask' | 'keep_both' = 'ask'): Promise<boolean> {
    this.error = null;
    this.done = null;
    const out = await this.backend.handle.call('files.move', {
      workspace_id: this.workspaceId,
      from_place: source.placeId,
      from: source.isFolder ? `${bare(source.path)}/` : source.path,
      to_place: target.placeId,
      to_folder: target.folder === '' ? '' : `${bare(target.folder)}/`,
      on_clash: onClash,
    });
    if (out.kind === 'error') {
      if (out.error.code === 'FILE_MOVE_NAME_TAKEN') {
        this.#pending = { source, target };
        this.clash = source.name;
      } else this.error = out.error;
      return false;
    }
    this.clash = null;
    this.#pending = null;
    this.#after(source, out.result, target);
    return true;
  }

  /** Keep both: the same move, the moved item taking a free "(2)" name. */
  async keepBoth(): Promise<boolean> {
    const pending = this.#pending;
    if (pending === null) return false;
    return this.send(pending.source, pending.target, 'keep_both');
  }

  cancel(): void {
    this.clash = null;
    this.#pending = null;
  }

  #after(source: MoveSource, moved: Moved, target: MoveTarget): void {
    // Both folders are read again: every tree reads on the workspace's revision.
    this.backend.workspaceRevisions.set(this.workspaceId, this.backend.workspaceRevision(this.workspaceId) + 1);
    // An open document tab of a moved file takes its new place and path.
    const oldItem = `${source.placeId}:${bare(source.path)}`;
    const newPath = bare(moved.path);
    this.app?.screens.rekeyWhere((key) => {
      const item = itemOfTab('document', key);
      if (item === null) return null;
      if (item === oldItem) return makeKey(SCREEN_IDS.document, `${moved.place_id}:${newPath}`);
      if (source.isFolder && item.startsWith(`${oldItem}/`)) return makeKey(SCREEN_IDS.document, `${moved.place_id}:${newPath}${item.slice(oldItem.length)}`);
      return null;
    });
    this.done = t('move-done', { name: source.name, folder: target.name });
    this.app?.shell.announce(this.done);
  }
}
