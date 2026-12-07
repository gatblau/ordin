// The Code group's data (ScreensModule.md SM-CG-1 to SM-CG-3): the workspace's code repositories, each
// with its project (`projects.for_place`, ProjectService.md PRJ-CG-1), the changes waiting for review
// (`projects.review`) and its folders, read one level at a time with `files.list_folder`.
//
// spec: ordin-desktop/components/ScreensModule#SM-CG-1
// spec: ordin-desktop/components/ScreensModule#SM-CG-2
// spec: ordin-desktop/components/ScreensModule#SM-CG-3
import { SvelteMap, SvelteSet } from 'svelte/reactivity';

import type { BackendHandle } from '../backend/backend';
import { t } from '../i18n/fluent';
import { changedHere } from './folders.svelte';
import type { FileEntry, Project, ServiceError, SourceLink } from '../service-api/types.gen';

/** One linked repository under Code. */
export interface CodeRepository {
  link: SourceLink;
  /** The project open on the repository's place; `null` with `error` when it cannot be read. */
  project: Project | null;
  error: ServiceError | null;
  /** Changes still `pending` in the repository (SM-CG-1's and SM-CG-2's mark). */
  pending: number;
  /** Changes still `pending`, by repository-relative file (SM-CG-3's mark). */
  pendingByFile: ReadonlyMap<string, number>;
  /**
   * Files with `pending` entries that the engineer also changed in the working copy (`projects.status`): the
   * engineer's and an agent's change to the same file (SM-CG-3, 11 §5.11).
   */
  bothChanged: ReadonlySet<string>;
  /** The working copy's Git state by repository-relative file, `deleted` left out; empty when refused (SM-CT-3). */
  gitByFile: ReadonlyMap<string, GitMark>;
  /** The folders holding a file of `gitByFile`, drawn in the changed colour (SM-CT-3). */
  changedFolders: ReadonlySet<string>;
}

/** The Git states a Code row draws (SM-CT-3); `deleted` draws nothing in the tree. */
export type GitMark = 'modified' | 'new' | 'renamed' | 'conflicted';
const GIT_MARKS: ReadonlySet<string> = new Set(['modified', 'new', 'renamed', 'conflicted']);

/** The Git states the Commit pane draws: the tree's, and `deleted` (SM-CP-2); the tree never draws `deleted`. */
// spec: ordin-desktop/components/ScreensModule#SM-CP-2
export type PaneGitMark = GitMark | 'deleted';
/** A Git state's letter mark (SM-CT-3; `D` for the pane's `deleted`, SM-CP-2). */
export const GIT_LETTER: Readonly<Record<PaneGitMark, string>> = { modified: 'M', new: 'A', renamed: 'R', conflicted: 'C', deleted: 'D' };
/** A Git state's colour class (SM-CT-3; the pane's `deleted` in the changed colour, struck through). */
export const GIT_COLOUR: Readonly<Record<PaneGitMark, string>> = { modified: 'git-changed', new: 'git-new', renamed: 'git-changed', conflicted: 'git-conflict', deleted: 'git-changed' };
/** The pane's mark of a `projects.status` state; `null` for a state it does not know. */
export function paneGitMark(status: string): PaneGitMark | null {
  return GIT_MARKS.has(status) || status === 'deleted' ? (status as PaneGitMark) : null;
}

/**
 * Raised after a save or a commit in a repository (SM-CT-3): an open Code group reads its repositories'
 * Git state again. No backend event carries this, so the screens that save or commit raise it here.
 */
// spec: ordin-desktop/components/ScreensModule#SM-CT-3
export const gitState = $state({ revision: 0 });
export function gitStateChanged(): void {
  gitState.revision += 1;
}

/**
 * **Show in Code** on a repository document's page (SM-TB-2): the Code group unfolds to the file's row,
 * selects it and moves focus to it. Raised by the page; answered by every open Code group that holds the place.
 */
// spec: ordin-desktop/components/ScreensModule#SM-TB-2
export const codeReveal = $state({ placeId: '', path: '', revision: 0 });
export function revealInCode(placeId: string, path: string): void {
  codeReveal.placeId = placeId;
  codeReveal.path = path;
  codeReveal.revision += 1;
}

/**
 * Files with unsaved edits in an open code editor, as `<place id>:<path>` (SM-CT-3): the Code tree draws
 * them as changed while they are edited, before the save reaches Git.
 */
// spec: ordin-desktop/components/ScreensModule#SM-CT-6
export const editedFiles = new SvelteSet<string>();

/** The folders above `path` as the tree lists them (`"a/"`, `"a/b/"`), outermost first. */
export function foldersAbove(path: string): string[] {
  const parts = path.split('/').slice(0, -1);
  return parts.map((_, i) => `${parts.slice(0, i + 1).join('/')}/`);
}

/** The Git state of a `projects.status` answer, and the folders that hold it (SM-CT-3). */
function gitMarks(entries: ReadonlyArray<{ path: string; status: string }>): { byFile: Map<string, GitMark>; folders: Set<string> } {
  const byFile = new Map<string, GitMark>();
  const folders = new Set<string>();
  for (const entry of entries) {
    if (!GIT_MARKS.has(entry.status)) continue;
    const path = entry.path.replace(/\\/g, '/').replace(/\/$/, '');
    byFile.set(path, entry.status as GitMark);
    const parts = path.split('/');
    for (let i = 1; i < parts.length; i++) folders.add(parts.slice(0, i).join('/'));
  }
  return { byFile, folders };
}

/** A folder level of a repository: its entries, or the refusal to list it. */
export type CodeLevel = { ok: true; items: FileEntry[] } | { ok: false; error: ServiceError };

/** SM-CG-2's error row: `projects.for_place` answered `None`, so the repository is not open as a project. */
function notFound(): ServiceError {
  return { code: 'PROJ_NOT_FOUND', message: t('error-proj-not-found') };
}

/**
 * The workspaces whose links include a code repository, as the Code group last read them: the workspace's
 * actions menu holds Code settings… only for these (SM-CG-8.1).
 */
// spec: ordin-desktop/components/ScreensModule#SM-CG-8
export const workspacesWithCode = new SvelteSet<string>();

export class CodeTreeModel {
  repositories = $state.raw<CodeRepository[]>([]);
  error = $state.raw<ServiceError | null>(null);
  /** The levels read, by `<place id>:<folder>`. */
  readonly levels = new SvelteMap<string, CodeLevel>();
  readonly #handle: Pick<BackendHandle, 'call'>;
  readonly #workspaceId: string;

  constructor(handle: Pick<BackendHandle, 'call'>, workspaceId: string) {
    this.#handle = handle;
    this.#workspaceId = workspaceId;
  }

  /** `workspaces.links`, then one `projects.for_place` per repository link with a place (PRJ-CG-1). */
  async load(): Promise<void> {
    const links = await this.#handle.call('workspaces.links', { workspace_id: this.#workspaceId });
    if (links.kind === 'error') {
      this.error = links.error;
      return;
    }
    this.error = null;
    const repos = links.result.filter((l) => l.kind === 'git_repository_folder' && typeof l.place_id === 'string' && l.place_id !== '');
    if (repos.length > 0) workspacesWithCode.add(this.#workspaceId);
    else workspacesWithCode.delete(this.#workspaceId);
    this.repositories = await Promise.all(repos.map((link) => this.#repository(link)));
  }

  async #repository(link: SourceLink): Promise<CodeRepository> {
    const none = { link, project: null, pending: 0, pendingByFile: new Map<string, number>(), bothChanged: new Set<string>(), gitByFile: new Map<string, GitMark>(), changedFolders: new Set<string>() };
    const found = await this.#handle.call('projects.for_place', { place_id: link.place_id ?? '' });
    if (found.kind === 'error') return { ...none, error: found.error };
    if (found.result === null || found.result === undefined) return { ...none, error: notFound() };
    const project = found.result;
    const byFile = new Map<string, number>();
    let pending = 0;
    // SM-FBR-3: a run waiting for review counts each file on its branch; the person's own edits to one of
    // them come as `both_changed`.
    // spec: ordin-desktop/components/ScreensModule#SM-FBR-3
    const both = new Set<string>();
    const review = await this.#handle.call('projects.review', { project_id: project.id });
    if (review.kind === 'ok') {
      for (const run of review.result) {
        if (run.task.state !== 'ready_for_review' && run.task.state !== 'merging') continue;
        for (const file of run.files) {
          pending += 1;
          byFile.set(file.path, (byFile.get(file.path) ?? 0) + 1);
        }
        for (const path of run.both_changed ?? []) both.add(path);
      }
    }
    // spec: ordin-desktop/components/ScreensModule#SM-CG-3
    // spec: ordin-desktop/components/ScreensModule#SM-CT-3
    // Read for every repository; a refusal colours nothing and draws nothing.
    const status = await this.#handle.call('projects.status', { project_id: project.id });
    const entries = status.kind === 'ok' ? status.result : [];
    const git = gitMarks(entries);
    return { link, project, error: null, pending, pendingByFile: byFile, bothChanged: both, gitByFile: git.byFile, changedFolders: git.folders };
  }

  /** Reads `projects.status` again for every repository (SM-CT-3: after a save, a commit, the window's focus). */
  // spec: ordin-desktop/components/ScreensModule#SM-CT-3
  async refreshStatus(): Promise<void> {
    const next = await Promise.all(
      this.repositories.map(async (repo) => {
        if (repo.project === null) return repo;
        const status = await this.#handle.call('projects.status', { project_id: repo.project.id });
        const entries = status.kind === 'ok' ? status.result : [];
        const git = gitMarks(entries);
        return { ...repo, gitByFile: git.byFile, changedFolders: git.folders };
      }),
    );
    this.repositories = next;
  }

  /**
   * SM-FBR-1: a `place_changed` for a repository's place, raised as a coding run writes (or the person saves).
   * The repository is read again — its project for the branch checked out, its runs and its Git marks — and
   * each folder level already read that the change names is listed again.
   */
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-1
  async placeChanged(placeId: string, folders: readonly string[]): Promise<void> {
    const at = this.repositories.findIndex((r) => r.link.place_id === placeId);
    if (at < 0) return;
    const link = this.repositories[at]?.link;
    if (link === undefined) return;
    const relist = [...this.levels.keys()]
      .filter((key) => key.startsWith(`${placeId}:`))
      .map((key) => key.slice(placeId.length + 1))
      .filter((folder) => changedHere(folders, folder));
    const [repo] = await Promise.all([this.#repository(link), ...relist.map((folder) => this.list(placeId, folder))]);
    this.repositories = this.repositories.map((r) => (r.link.id === link.id ? repo : r));
  }

  /** The Code group's mark: the pending changes across every repository. */
  get pending(): number {
    return this.repositories.reduce((n, r) => n + r.pending, 0);
  }

  /** Reads one folder level (`""` for the repository's root), a level at a time as it is expanded. */
  async list(placeId: string, folder: string): Promise<void> {
    const out = await this.#handle.call('files.list_folder', { place_id: placeId, folder, sort: 'name_asc' });
    this.levels.set(`${placeId}:${folder}`, out.kind === 'ok' ? { ok: true, items: out.result.items.filter((i) => i.name !== '.git') } : { ok: false, error: out.error });
  }

  level(placeId: string, folder: string): CodeLevel | undefined {
    return this.levels.get(`${placeId}:${folder}`);
  }
}
