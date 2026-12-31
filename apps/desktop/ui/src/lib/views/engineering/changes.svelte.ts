// Changes waiting: the coding runs of a project, each on its own branch, with Undo this change per
// file, Merge into <base> and Discard (ADR-136; no approval card: the person is the approver, ADR-021).
// The commit is made in the Commit pane (SM-CP-8). Editor and review traffic is never journalled.
//
// spec: ordin-desktop/components/ScreensModule#SM-SF-2
// spec: ordin-desktop/components/ScreensModule#SM-FBR-3
// spec: ordin-desktop/components/ScreensModule#SM-FBR-4
import type {
  MergeOutcome,
  ReviewTask,
  ServiceError,
  StatusEntry,
  WorkflowBranch,
} from '../../service-api/types.gen';
import { gitStateChanged } from '../../shell/code-tree.svelte';
import { Announcer, type Handle } from '../fixed/util';

export class ChangesController {
  tasks = $state.raw<ReviewTask[]>([]);
  own = $state.raw<StatusEntry[]>([]);
  loaded = $state(false);
  error = $state.raw<ServiceError | null>(null);
  busy = $state(false);
  /** SM-FBR-4: the files a Merge stopped on, by task id. */
  conflicts = $state.raw<Record<string, string[]>>({});
  readonly announcer = new Announcer();
  readonly #handle: Handle;
  readonly projectId: string;

  constructor(handle: Handle, projectId: string) {
    this.#handle = handle;
    this.projectId = projectId;
  }

  /** SM-CG-9: the workflow runs' branches still to bring in, push or remove. */
  branches = $state.raw<WorkflowBranch[]>([]);
  /** SM-CG-9: a branch action's refusal, drawn under that branch's line. */
  branchErrors = $state.raw<Record<string, ServiceError>>({});

  async load(): Promise<void> {
    const review = await this.#handle.call('projects.review', { project_id: this.projectId });
    if (review.kind === 'error') {
      this.error = review.error;
      return;
    }
    this.error = null;
    this.tasks = review.result;
    const status = await this.#handle.call('projects.status', { project_id: this.projectId });
    if (status.kind === 'ok') this.own = status.result;
    await this.loadBranches();
    this.loaded = true;
  }

  // spec: ordin-desktop/components/ScreensModule#SM-CG-9
  async loadBranches(): Promise<void> {
    const out = await this.#handle.call('projects.workflow_branches', { project_id: this.projectId });
    if (out.kind === 'ok') {
      this.branches = out.result.filter((b) => b.state === 'waiting' || b.state === 'push_asked');
    }
  }

  /** The runs in review or merging; a waiting or working run is drawn in the run strip. */
  get reviews(): ReviewTask[] {
    return this.tasks.filter((r) => r.task.state === 'ready_for_review' || r.task.state === 'merging');
  }

  /** SM-FBR-4: the run that holds the repository while another is reviewed, if any. */
  get runningRequest(): string | null {
    const running = this.tasks.find((r) => r.task.state === 'working');
    return running ? (running.task.request.split('\n')[0] ?? '') : null;
  }

  async #branchCall(branch: WorkflowBranch, run: () => Promise<{ kind: 'ok' } | { kind: 'error'; error: ServiceError }>): Promise<boolean> {
    if (this.busy) return false;
    this.busy = true;
    const out = await run();
    this.busy = false;
    const { [branch.branch]: _gone, ...rest } = this.branchErrors;
    if (out.kind === 'error') {
      this.branchErrors = { ...rest, [branch.branch]: out.error };
      if (out.error.code === 'PROJ_WORKFLOW_BRANCH_NOT_FOUND') await this.loadBranches();
      return false;
    }
    this.branchErrors = rest;
    return true;
  }

  /** SM-CG-9 **Bring in**: the branch's changes become pending entries. */
  async bringIn(branch: WorkflowBranch): Promise<boolean> {
    const done = await this.#branchCall(branch, async () => {
      const out = await this.#handle.call('projects.bring_in_branch', { project_id: this.projectId, branch: branch.branch });
      return out.kind === 'ok' ? { kind: 'ok' } : out;
    });
    if (done) await this.load();
    return done;
  }

  /** SM-CG-9 **Push…**: opens the approval card; nothing is pushed from the button. */
  async pushBranch(branch: WorkflowBranch): Promise<boolean> {
    const done = await this.#branchCall(branch, async () => {
      const out = await this.#handle.call('projects.push_branch', { project_id: this.projectId, branch: branch.branch });
      return out.kind === 'ok' ? { kind: 'ok' } : out;
    });
    if (done) await this.loadBranches();
    return done;
  }

  /** SM-CG-9 **Remove branch…**, after the confirmation. */
  async removeBranch(branch: WorkflowBranch): Promise<boolean> {
    const done = await this.#branchCall(branch, async () => {
      const out = await this.#handle.call('projects.remove_branch', { project_id: this.projectId, branch: branch.branch, confirmed: true });
      return out.kind === 'ok' ? { kind: 'ok' } : out;
    });
    if (done) await this.loadBranches();
    return done;
  }

  async #taskCall<T>(run: () => Promise<{ kind: 'ok'; result: T } | { kind: 'error'; error: ServiceError }>): Promise<T | null> {
    if (this.busy) return null;
    this.busy = true;
    const out = await run();
    this.busy = false;
    if (out.kind === 'error') {
      this.error = out.error;
      return null;
    }
    this.error = null;
    return out.result;
  }

  /** SM-FBR-4 **Undo this change**: the file goes back to the base's version on the run's branch. */
  async undo(task: string, path: string): Promise<boolean> {
    const done = await this.#taskCall(() => this.#handle.call('projects.undo_change', { task, path }));
    if (done === null) return false;
    gitStateChanged();
    await this.load();
    this.announcer.say(path);
    return true;
  }

  /** SM-FBR-4 **Merge into <base>**: a conflict keeps the run with the files to resolve. */
  async merge(task: string): Promise<MergeOutcome | null> {
    const out = await this.#taskCall(() => this.#handle.call('projects.merge_run', { task }));
    if (out === null) return null;
    if (out.kind === 'conflict') {
      this.conflicts = { ...this.conflicts, [task]: out.files };
    } else {
      const { [task]: _gone, ...rest } = this.conflicts;
      this.conflicts = rest;
    }
    gitStateChanged();
    await this.load();
    return out;
  }

  /** SM-FBR-4 **Discard**, after the confirmation. */
  async discard(task: string): Promise<boolean> {
    const done = await this.#taskCall(() => this.#handle.call('projects.discard_run', { task }));
    if (done === null) return false;
    const { [task]: _gone, ...rest } = this.conflicts;
    this.conflicts = rest;
    gitStateChanged();
    await this.load();
    return true;
  }
}
