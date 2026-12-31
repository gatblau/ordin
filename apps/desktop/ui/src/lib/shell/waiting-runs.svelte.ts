// SM-FBR-5: the coding runs of a workspace that wait for the run ahead in their repository. A waiting run
// has no session yet, so `home.view` lists nothing for it; it is read from `projects.review` (which lists
// waiting and working tasks too) for each repository the workspace links, and named by its own request
// beside the request of the task it queued behind.
//
// spec: ordin-desktop/components/ScreensModule#SM-FBR-5
import type { BackendHandle } from '../backend/backend';

/** A run line for a waiting coding task: its request's first line and the run it starts after. */
export interface WaitingRunLine {
  id: string;
  line: string;
  ahead: string;
}

const firstLine = (request: string): string => request.split('\n')[0] ?? '';

export class WaitingRunsModel {
  lines = $state.raw<WaitingRunLine[]>([]);
  readonly #handle: Pick<BackendHandle, 'call'>;
  readonly #workspaceId: string;

  constructor(handle: Pick<BackendHandle, 'call'>, workspaceId: string) {
    this.#handle = handle;
    this.#workspaceId = workspaceId;
  }

  /** Reads the workspace's repositories and their waiting tasks; a refusal draws no waiting line. */
  async load(): Promise<void> {
    const links = await this.#handle.call('workspaces.links', { workspace_id: this.#workspaceId });
    if (links.kind === 'error') return;
    const places = links.result.filter((l) => l.kind === 'git_repository_folder' && typeof l.place_id === 'string' && l.place_id !== '').map((l) => l.place_id ?? '');
    const found: WaitingRunLine[] = [];
    for (const placeId of places) {
      const project = await this.#handle.call('projects.for_place', { place_id: placeId });
      if (project.kind === 'error' || project.result === null || project.result === undefined) continue;
      const review = await this.#handle.call('projects.review', { project_id: project.result.id });
      if (review.kind === 'error') continue;
      const requests = new Map(review.result.map((r) => [r.task.id, firstLine(r.task.request)]));
      for (const run of review.result) {
        if (run.task.state !== 'waiting') continue;
        const ahead = run.task.queued_behind ?? null;
        found.push({ id: run.task.id, line: firstLine(run.task.request), ahead: ahead === null ? '' : (requests.get(ahead) ?? '') });
      }
    }
    this.lines = found;
  }
}
