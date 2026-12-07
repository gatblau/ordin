// The Commit pane (SM-CP-1 to SM-CP-7): which repository it is open for, the shortcut that opens it, and
// its model — the changed files of `projects.status` with their tick boxes, the files an agent's entry
// still holds (`projects.review`), the message, and the commit (`projects.commit` with the ticked paths,
// ProjectService.md PRJ-CP-1) followed, when asked, by the push (`projects.push`).
//
// spec: ordin-desktop/components/ScreensModule#SM-CP-1
// spec: ordin-desktop/components/ScreensModule#SM-CP-2
// spec: ordin-desktop/components/ScreensModule#SM-CP-4
// spec: ordin-desktop/components/ScreensModule#SM-CP-5
// spec: ordin-desktop/components/ScreensModule#SM-CP-6
// spec: ordin-desktop/components/ScreensModule#SM-CP-7
import { SvelteSet } from 'svelte/reactivity';

import type { BackendId } from '../../backend/backend';
import { t } from '../../i18n/fluent';
import type { AppContext } from '../../shell/context';
import { gitStateChanged } from '../../shell/code-tree.svelte';
import { ScreenAreaState } from '../../shell/screen-area.svelte';
import type { ServiceError, StatusEntry } from '../../service-api/types.gen';
import type { Handle } from '../fixed/util';
import { repositoryInFront } from './terminal-run.svelte';

/** The repository the pane is open for. */
export interface CommitPaneTarget {
  backend: BackendId;
  workspaceId: string;
  projectId: string;
}

/** SM-CP-1: one pane at a time; opening it for another repository replaces it. */
export const commitPane = $state<{ target: CommitPaneTarget | null }>({ target: null });

export function openCommitPane(backend: BackendId, workspaceId: string, projectId: string): void {
  commitPane.target = { backend, workspaceId, projectId };
}

export function closeCommitPane(): void {
  commitPane.target = null;
}

type ShortcutKey = Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>;
const onMac = (): boolean => typeof navigator !== 'undefined' && /Mac|iP(hone|ad|od)/.test(navigator.platform);

/** SM-CP-1: ⌥⌘K on a Mac, Alt+Ctrl+K on Windows and Linux, without Shift. */
export function isCommitShortcut(event: ShortcutKey, mac: boolean = onMac()): boolean {
  if (!event.altKey || event.shiftKey) return false;
  if (mac ? !event.metaKey || event.ctrlKey : !event.ctrlKey || event.metaKey) return false;
  return event.code === 'KeyK' || event.key.toLowerCase() === 'k';
}

/**
 * SM-CP-1: on ⌥⌘K, opens the pane for the repository in front of the window's open workspace and answers
 * true; answers false (and opens nothing) for another key or when the workspace has no repository.
 */
export function commitShortcut(app: AppContext, event: ShortcutKey, mac: boolean = onMac()): boolean {
  if (!isCommitShortcut(event, mac)) return false;
  const backend = app.shell.openBackend;
  const workspace = app.shell.openWorkspace;
  if (workspace === null) return false;
  const projectId = repositoryInFront(app.screens.front(ScreenAreaState.scope(backend, workspace)), workspace);
  if (projectId === null) return false;
  openCommitPane(backend, workspace, projectId);
  return true;
}

/** The folder of a repository-relative path, `""` at the root. */
export function folderOf(path: string): string {
  const at = path.lastIndexOf('/');
  return at < 0 ? '' : path.slice(0, at);
}

/** A folder of the list and its changed files, in path order. */
export interface CommitFolder {
  folder: string;
  files: StatusEntry[];
}

export class CommitPaneModel {
  files = $state.raw<StatusEntry[]>([]);
  /** Files with an agent's entry still `pending`: drawn with the waiting mark, never ticked. */
  pending = $state.raw<ReadonlyMap<string, number>>(new Map());
  readonly ticked = new SvelteSet<string>();
  loaded = $state(false);
  /** The refusal to read the list. */
  error = $state.raw<ServiceError | null>(null);
  /** SM-CP-6: the refusal of the commit or the push, drawn under the buttons. */
  commitError = $state.raw<ServiceError | null>(null);
  busy = $state(false);
  message = $state('');
  /** SM-CP-5: the polite status line after a commit. */
  status = $state('');
  readonly projectId: string;
  readonly #handle: Handle;
  /** The files listed by the last read, so a later read keeps the ticks of the files still listed. */
  #seen = new Set<string>();

  constructor(handle: Handle, projectId: string) {
    this.#handle = handle;
    this.projectId = projectId;
  }

  /** SM-CP-7: reads the list; a file seen before keeps its tick, a file new to the list is ticked. */
  async load(): Promise<void> {
    const status = await this.#handle.call('projects.status', { project_id: this.projectId });
    if (status.kind === 'error') {
      this.error = status.error;
      this.loaded = true;
      return;
    }
    this.error = null;
    const pending = new Map<string, number>();
    const review = await this.#handle.call('projects.review', { project_id: this.projectId });
    if (review.kind === 'ok') {
      // SM-FBR-3: a file on the branch of a run waiting for review is reviewed there first.
      for (const run of review.result) {
        if (run.task.state !== 'ready_for_review' && run.task.state !== 'merging') continue;
        for (const file of run.files) pending.set(file.path, (pending.get(file.path) ?? 0) + 1);
      }
    }
    const files = [...status.result].map((e) => ({ ...e, path: e.path.replace(/\\/g, '/') })).sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
    const listed = new Set(files.map((f) => f.path));
    for (const path of [...this.ticked]) if (!listed.has(path) || pending.has(path)) this.ticked.delete(path);
    for (const path of listed) if (!this.#seen.has(path) && !pending.has(path)) this.ticked.add(path);
    this.#seen = listed;
    this.pending = pending;
    this.files = files;
    this.loaded = true;
  }

  /** The files grouped under their folders, folders in path order. */
  get folders(): CommitFolder[] {
    const by = new Map<string, StatusEntry[]>();
    for (const file of this.files) {
      const folder = folderOf(file.path);
      by.set(folder, [...(by.get(folder) ?? []), file]);
    }
    return [...by.entries()].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)).map(([folder, files]) => ({ folder, files }));
  }

  canTick(path: string): boolean {
    return !this.pending.has(path);
  }

  toggle(path: string): void {
    if (!this.canTick(path)) return;
    if (this.ticked.has(path)) this.ticked.delete(path);
    else this.ticked.add(path);
  }

  /** The files of `folder` that can be ticked. */
  #tickable(folder: string): string[] {
    return this.files.filter((f) => folderOf(f.path) === folder && this.canTick(f.path)).map((f) => f.path);
  }

  /** A folder row's tick box: `true` when every file it can tick is ticked. */
  folderTicked(folder: string): boolean {
    const paths = this.#tickable(folder);
    return paths.length > 0 && paths.every((p) => this.ticked.has(p));
  }

  folderPartly(folder: string): boolean {
    const paths = this.#tickable(folder);
    const n = paths.filter((p) => this.ticked.has(p)).length;
    return n > 0 && n < paths.length;
  }

  /** SM-CP-2: a folder row's tick box ticks its files, or clears them when all are ticked. */
  toggleFolder(folder: string): void {
    const paths = this.#tickable(folder);
    const all = paths.every((p) => this.ticked.has(p));
    for (const p of paths) {
      if (all) this.ticked.delete(p);
      else this.ticked.add(p);
    }
  }

  /** The ticked files, in list order. */
  get chosen(): string[] {
    return this.files.map((f) => f.path).filter((p) => this.ticked.has(p));
  }

  /** SM-CP-4: Commit and Commit and push are off while the message is empty, nothing is ticked or one runs. */
  get canCommit(): boolean {
    return !this.busy && this.message.trim() !== '' && this.chosen.length > 0;
  }

  /** SM-CP-5: commits the ticked files, then pushes when `push`; answers whether the commit was made. */
  async commit(push: boolean): Promise<boolean> {
    if (!this.canCommit) return false;
    const paths = this.chosen;
    const count = paths.length;
    this.busy = true;
    this.status = '';
    const commit = await this.#handle.call('projects.commit', { project_id: this.projectId, message: this.message.trim(), paths, terminal: null });
    if (commit.kind === 'error') {
      // SM-CP-6: the refusal is drawn under the buttons; the message is kept.
      this.busy = false;
      this.commitError = commit.error;
      return false;
    }
    this.commitError = null;
    this.message = '';
    // spec: ordin-desktop/components/ScreensModule#SM-CT-3
    gitStateChanged();
    if (push) {
      const pushed = await this.#handle.call('projects.push', { project_id: this.projectId, terminal: null });
      if (pushed.kind === 'error') {
        // SM-CP-6: PROJ_PUSH_REFUSED — the commit stays; the status line says it was committed and not pushed.
        this.commitError = pushed.error;
        this.status = t('commit-pane-not-pushed', { count });
      } else {
        this.status = t('commit-pane-pushed', { count });
      }
    } else {
      this.status = t('commit-pane-done', { count });
    }
    this.busy = false;
    await this.load();
    return true;
  }
}
