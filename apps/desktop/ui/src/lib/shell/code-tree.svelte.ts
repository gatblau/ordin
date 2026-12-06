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
    const none = { link, project: null, pending: 0, pendingByFile: new Map<string, number>(), bothChanged: new Set<string>() };
    const found = await this.#handle.call('projects.for_place', { place_id: link.place_id ?? '' });
    if (found.kind === 'error') return { ...none, error: found.error };
    if (found.result === null || found.result === undefined) return { ...none, error: notFound() };
    const project = found.result;
    const byFile = new Map<string, number>();
    let pending = 0;
    const review = await this.#handle.call('projects.review', { project_id: project.id });
    if (review.kind === 'ok') {
      for (const task of review.result) {
        for (const entry of task.change_set?.entries ?? []) {
          if (entry.state !== 'pending') continue;
          pending += 1;
          byFile.set(entry.file, (byFile.get(entry.file) ?? 0) + 1);
        }
      }
    }
    // spec: ordin-desktop/components/ScreensModule#SM-CG-3
    const both = new Set<string>();
    if (byFile.size > 0) {
      const status = await this.#handle.call('projects.status', { project_id: project.id });
      if (status.kind === 'ok') for (const entry of status.result) if (byFile.has(entry.path)) both.add(entry.path);
    }
    return { link, project, error: null, pending, pendingByFile: byFile, bothChanged: both };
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
