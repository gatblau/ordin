// A folder row's actions (ScreensModule.md SM-FO-3 to SM-FO-7): **New folder…**, **Rename…**, **Move to Bin…**
// with **Undo**, and **Add files…**. One instance per tree group draws its dialogs (`FolderDialogs.svelte`)
// and the lines under its rows. Every success reads the changed folders again (SM-FO-11's signal).
//
// spec: ordin-desktop/components/ScreensModule#SM-FO-3
// spec: ordin-desktop/components/ScreensModule#SM-FO-4
// spec: ordin-desktop/components/ScreensModule#SM-FO-5
// spec: ordin-desktop/components/ScreensModule#SM-FO-7
//
// In the own folder (outside its knowledge folder) a folder row is a group: New folder…, Rename…, Move to
// Bin… and Undo send `workspaces.create_group`, `rename_group`, `bin_group` and `restore_group`; This computer
// folders and the knowledge folders keep the `files.*` commands (SM-GR-2, SM-GR-3).
//
// spec: ordin-desktop/components/ScreensModule#SM-GR-2
// spec: ordin-desktop/components/ScreensModule#SM-GR-3
import { answers, answersAll } from '../backend/groups';
import { t } from '../i18n/fluent';
import type { FolderBinTicket, GroupBinTicket, ServiceError } from '../service-api/types.gen';
import type { BackendState } from '../store/backend-state.svelte';
import type { AppContext } from './context';
import { asFolder, bare, focusKey, focusNext, newDocument, newDocumentScope, parentOf, renameUnfolded, setUnfolded, type FolderTarget } from './folders.svelte';
import { linksUnder } from './filing.svelte';
import { linkMovable } from './move.svelte';
import { itemOfTab, ScreenAreaState } from './screen-area.svelte';
import { makeKey, SCREEN_IDS } from './screens';
import { isGroupFolder, isKnowledgePath, isOwnFolder } from './own-folder';

/**
 * A name already there: the backend's sentence names no one (its `{ $name }` is never filled), so the
 * screen says it with the name the person typed, as a move does (`move-clash`).
 */
export function namedError(error: ServiceError, name: string): ServiceError {
  if (error.code === 'FILE_MOVE_NAME_TAKEN') return { ...error, message: t('move-clash', { name }) };
  // SM-GR-2: a group's name already there.
  if (error.code === 'WS_GROUP_EXISTS') return { ...error, message: t('group-exists', { name }) };
  return error;
}

/** How long the **Undo** line of a folder sent to the Bin stays (SM-FO-5). */
export const FOLDER_UNDO_MS = 30_000;

/** The places a folder may be added to or created in: the own folder, then each This computer folder that may be moved into (SM-FO-7). */
export async function documentRoots(backend: BackendState, workspaceId: string): Promise<FolderTarget[]> {
  const roots: FolderTarget[] = [];
  const own = (backend.trees.get(workspaceId)?.places ?? []).find((p) => p.kind === 'workspace_folder');
  // SM-LF-8: the own folder's root row is "Documents".
  // spec: ordin-desktop/components/ScreensModule#SM-LF-8
  if (own !== undefined) roots.push({ placeId: own.id, folder: '', name: t('tree-documents-root') });
  if (answers(backend, 'workspaces.links')) {
    const out = await backend.handle.call('workspaces.links', { workspace_id: workspaceId });
    if (out.kind === 'ok') {
      for (const link of out.result) {
        if (link.state === 'active' && linkMovable(link.kind) && link.place_id != null && link.place_id !== '') roots.push({ placeId: link.place_id, folder: '', name: link.display_name });
      }
    }
  }
  return roots;
}

/** A line drawn under one row: a done line, or a refusal. */
export interface RowLine {
  /** The place and folder the line is drawn under. */
  at: string;
  text: string | null;
  error: ServiceError | null;
}

/** The last folder or group sent to the Bin, while **Undo** is offered: its ticket and where its line is drawn. */
export interface BinUndo {
  ticket: { kind: 'folder'; ticket: FolderBinTicket } | { kind: 'group'; ticket: GroupBinTicket };
  placeId: string;
  /** The binned folder's path, without a trailing `/`. */
  path: string;
  at: string;
  name: string;
  count: number;
}

/** SM-FO-5's done line, or `group-binned` for a group that had no folder on disk (SM-GR-3). */
function binnedText(undo: BinUndo): string {
  if (undo.ticket.kind === 'group' && (undo.ticket.ticket.folder_ticket ?? null) === null) return t('group-binned', { name: undo.name });
  return t('folder-binned', { name: undo.name, count: undo.count });
}

export class FolderActions {
  /** The name dialog: a new folder in `target`, or a new name for `target`. */
  naming = $state<{ mode: 'new' | 'rename'; target: FolderTarget } | null>(null);
  /** The folder whose Move to Bin is being asked. */
  binning = $state<FolderTarget | null>(null);
  binError = $state<ServiceError | null>(null);
  /** The last folder sent to the Bin, while **Undo** is offered. */
  undo = $state<BinUndo | null>(null);
  /** The files Add files… is placing, while the folder picker is open. */
  adding = $state<{ sources: string[]; start: FolderTarget; roots: FolderTarget[] } | null>(null);
  line = $state<RowLine | null>(null);
  #undoTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(
    private readonly backend: BackendState,
    private readonly app: AppContext | null,
    private readonly workspaceId: string,
    /** Called when a folder should be unfolded to show what was made in it (a root row the group draws). */
    private readonly onunfold: (placeId: string, folder: string) => void = (placeId, folder) => setUnfolded(placeId, folder, true),
  ) {}

  get canCreate(): boolean {
    return answers(this.backend, 'files.create_folder');
  }
  get canRename(): boolean {
    return answers(this.backend, 'files.rename');
  }
  get canBin(): boolean {
    return answers(this.backend, 'files.move_folder_to_bin');
  }
  /** SM-GR-2: New folder… in a folder of a place: `workspaces.create_group` in the own folder, else `files.create_folder`. */
  canCreateIn(placeId: string, folder: string): boolean {
    return this.#group(placeId, folder) ? answers(this.backend, 'workspaces.create_group') : this.canCreate;
  }
  /** SM-ND-1: New document… in a folder of a place; the knowledge folder has New page… instead. */
  // spec: ordin-desktop/components/ScreensModule#SM-ND-1
  canCreateDocumentIn(placeId: string, folder: string): boolean {
    return answers(this.backend, 'files.create_document') && !(isOwnFolder(this.backend, placeId) && isKnowledgePath(folder));
  }
  /** SM-GR-3: Rename… of a folder row. */
  canRenameIn(placeId: string, folder: string): boolean {
    return this.#group(placeId, folder) ? answers(this.backend, 'workspaces.rename_group') : this.canRename;
  }
  /** SM-GR-3: Move to Bin… of a folder row (its Undo sends `workspaces.restore_group`). */
  canBinIn(placeId: string, folder: string): boolean {
    return this.#group(placeId, folder) ? answersAll(this.backend, ['workspaces.bin_group', 'workspaces.restore_group']) : this.canBin;
  }

  #group(placeId: string, folder: string): boolean {
    return isGroupFolder(this.backend, placeId, folder);
  }
  get canAdd(): boolean {
    return answers(this.backend, 'files.import') && answers(this.backend, 'app.pick_files');
  }

  /**
   * SM-LF-7: the links filed in the folder being binned and the name of the folder they move to, when the
   * folder is the own folder's and holds any; otherwise `null`.
   */
  // spec: ordin-desktop/components/ScreensModule#SM-LF-7
  get binLinks(): { count: number; parent: string } | null {
    const target = this.binning;
    if (target === null || target.placeId !== this.#ownFolder()) return null;
    const count = linksUnder(this.workspaceId, target.folder);
    if (count === 0) return null;
    const parent = parentOf(target.folder);
    return { count, parent: parent === '' ? t('tree-documents-root') : (parent.split('/').pop() ?? parent) };
  }

  #ownFolder(): string | null {
    return (this.backend.trees.get(this.workspaceId)?.places ?? []).find((p) => p.kind === 'workspace_folder')?.id ?? null;
  }

  static at(placeId: string, folder: string): string {
    return `${placeId}:${bare(folder)}`;
  }

  /** SM-FO-5: the Undo line stays until the next action in the group. */
  #nextAction(): void {
    if (this.#undoTimer !== null) clearTimeout(this.#undoTimer);
    this.#undoTimer = null;
    this.undo = null;
    this.line = null;
  }

  startNew(target: FolderTarget): void {
    this.#nextAction();
    this.naming = { mode: 'new', target };
  }

  /** SM-ND-2: unfolds the folder and draws the row the new document's name is typed in. */
  // spec: ordin-desktop/components/ScreensModule#SM-ND-2
  startDocument(target: FolderTarget): void {
    this.#nextAction();
    this.onunfold(target.placeId, target.folder);
    newDocument.at = { where: 'tree', scope: newDocumentScope(this.backend.id, this.workspaceId), target };
  }

  startRename(target: FolderTarget): void {
    this.#nextAction();
    this.naming = { mode: 'rename', target };
  }

  startBin(target: FolderTarget): void {
    this.#nextAction();
    this.binError = null;
    this.binning = target;
  }

  /** The name dialog's main action: the error to draw in it, or `null` once done (the dialog then closes). */
  async submitName(name: string): Promise<ServiceError | null> {
    const naming = this.naming;
    if (naming === null) return null;
    const { placeId, folder } = naming.target;
    const group = this.#group(placeId, folder);
    if (naming.mode === 'new' && group) {
      // SM-GR-2: the new group is drawn at once and takes focus.
      const out = await this.backend.handle.call('workspaces.create_group', { workspace_id: this.workspaceId, parent: bare(folder), name });
      if (out.kind === 'error') return namedError(out.error, name);
      this.naming = null;
      this.onunfold(placeId, folder);
      focusNext.key = focusKey(placeId, out.result.path);
      this.backend.touchPlace(placeId, [asFolder(folder)]);
      return null;
    }
    if (naming.mode === 'rename' && group) {
      const out = await this.backend.handle.call('workspaces.rename_group', { workspace_id: this.workspaceId, path: bare(folder), new_name: name });
      if (out.kind === 'error') return namedError(out.error, name);
      this.naming = null;
      this.#renamed(placeId, folder, bare(out.result.path), placeId);
      return null;
    }
    if (naming.mode === 'new') {
      const out = await this.backend.handle.call('files.create_folder', { workspace_id: this.workspaceId, place_id: placeId, parent: asFolder(folder), name });
      if (out.kind === 'error') return namedError(out.error, name);
      this.naming = null;
      this.onunfold(placeId, folder);
      focusNext.key = focusKey(placeId, out.result.path);
      this.backend.touchPlace(placeId, [asFolder(folder)]);
      return null;
    }
    const out = await this.backend.handle.call('files.rename', { workspace_id: this.workspaceId, place_id: placeId, path: asFolder(folder), new_name: name });
    if (out.kind === 'error') return namedError(out.error, name);
    this.naming = null;
    this.#renamed(placeId, folder, bare(out.result.path), out.result.place_id);
    return null;
  }

  /** A folder renamed: its unfolded rows, its open document tabs (SM-FO-4, as a move does, SM-MV-6) and its parent's level follow. */
  #renamed(placeId: string, folder: string, to: string, newPlaceId: string): void {
    renameUnfolded(placeId, folder, to);
    const oldItem = `${placeId}:${bare(folder)}`;
    this.app?.screens.rekeyWhere((key) => {
      const item = itemOfTab('document', key);
      if (item === null || !item.startsWith(`${oldItem}/`)) return null;
      return makeKey(SCREEN_IDS.document, `${newPlaceId}:${to}${item.slice(oldItem.length)}`);
    });
    this.backend.touchPlace(placeId, [asFolder(parentOf(folder))]);
  }

  async confirmBin(): Promise<void> {
    const target = this.binning;
    if (target === null) return;
    let ticket: BinUndo['ticket'];
    let count: number;
    if (this.#group(target.placeId, target.folder)) {
      const out = await this.backend.handle.call('workspaces.bin_group', { workspace_id: this.workspaceId, path: bare(target.folder) });
      if (out.kind === 'error') {
        this.binError = out.error;
        return;
      }
      ticket = { kind: 'group', ticket: out.result };
      // SM-GR-3: a group with no folder on disk sends 0 files.
      count = out.result.folder_ticket?.files.length ?? 0;
    } else {
      const out = await this.backend.handle.call('files.move_folder_to_bin', { workspace_id: this.workspaceId, place_id: target.placeId, path: asFolder(target.folder) });
      if (out.kind === 'error') {
        this.binError = out.error;
        return;
      }
      ticket = { kind: 'folder', ticket: out.result };
      count = out.result.files.length;
    }
    this.binning = null;
    const prefix = `${target.placeId}:${bare(target.folder)}/`;
    // SM-OS-3: the tabs of documents that were in the folder close.
    this.app?.screens.closeWhere((key) => itemOfTab('document', key)?.startsWith(prefix) ?? false, ScreenAreaState.scope(this.backend.id, this.workspaceId));
    const parent = parentOf(target.folder);
    this.undo = { ticket, placeId: target.placeId, path: bare(target.folder), at: FolderActions.at(target.placeId, parent), name: target.name, count };
    this.app?.shell.announce(binnedText(this.undo));
    this.#undoTimer = setTimeout(() => {
      this.undo = null;
      this.#undoTimer = null;
    }, FOLDER_UNDO_MS);
    this.backend.touchPlace(target.placeId, [asFolder(parent)]);
  }

  async undoBin(): Promise<void> {
    const undo = this.undo;
    if (undo === null) return;
    if (this.#undoTimer !== null) clearTimeout(this.#undoTimer);
    this.#undoTimer = null;
    this.undo = null;
    let error: ServiceError | null;
    if (undo.ticket.kind === 'group') {
      // SM-GR-3: Undo sends `workspaces.restore_group` with the ticket.
      const out = await this.backend.handle.call('workspaces.restore_group', { ticket: undo.ticket.ticket });
      error = out.kind === 'error' ? out.error : null;
    } else {
      // SM-LF-7: the workspace goes with the ticket, so the links filed in the folder go back with it.
      const workspace = undo.ticket.ticket.place_id === this.#ownFolder() ? { workspace_id: this.workspaceId } : {};
      const out = await this.backend.handle.call('files.restore_folder_from_bin', { ticket: undo.ticket.ticket, ...workspace });
      error = out.kind === 'error' ? out.error : null;
    }
    // A refusal replaces the Undo line under the parent row.
    if (error !== null) {
      this.line = { at: undo.at, text: null, error };
      return;
    }
    this.backend.touchPlace(undo.placeId, [asFolder(parentOf(undo.path))]);
  }

  /** SM-FO-7: `app.pick_files`; no files → nothing; otherwise the folder picker opens on `target`. */
  async startAdd(target: FolderTarget): Promise<void> {
    this.#nextAction();
    const picked = await this.backend.handle.call('app.pick_files', {});
    if (picked.kind === 'error') {
      this.line = { at: FolderActions.at(target.placeId, target.folder), text: null, error: picked.error };
      return;
    }
    if (picked.result.files.length === 0) return;
    const roots = await documentRoots(this.backend, this.workspaceId);
    this.adding = { sources: picked.result.files, start: target, roots };
  }

  /** **Add here**: `files.import` into the chosen folder; the error to draw in the picker, or `null`. */
  async addHere(chosen: FolderTarget): Promise<ServiceError | null> {
    const adding = this.adding;
    if (adding === null) return null;
    const out = await this.backend.handle.call('files.import', { place_id: chosen.placeId, folder: asFolder(chosen.folder), sources: adding.sources });
    if (out.kind === 'error') return out.error;
    this.adding = null;
    const text = t('files-added', { count: adding.sources.length, folder: chosen.name });
    this.line = { at: FolderActions.at(chosen.placeId, chosen.folder), text, error: null };
    this.app?.shell.announce(text);
    this.onunfold(chosen.placeId, chosen.folder);
    this.backend.touchPlace(chosen.placeId, [asFolder(chosen.folder)]);
    return null;
  }

  /** The line under the row of this place and folder, if any. */
  lineAt(placeId: string, folder: string): RowLine | null {
    const at = FolderActions.at(placeId, folder);
    if (this.undo !== null && this.undo.at === at) return { at, text: binnedText(this.undo), error: null };
    return this.line !== null && this.line.at === at ? this.line : null;
  }

  hasUndoAt(placeId: string, folder: string): boolean {
    return this.undo !== null && this.undo.at === FolderActions.at(placeId, folder);
  }
}

