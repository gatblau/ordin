// Changes waiting: the coding tasks of a project and the entries of their change sets, accepted or
// rejected one by one; then the engineer's commit and push (no approval card: the engineer is the
// approver, ADR-021). Editor and review traffic is never journalled.
//
// spec: ordin-desktop/components/ScreensModule#SM-SF-2
import type {
  DecisionOutcome,
  EntryDecision,
  EntryOverlap,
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
  /** The refusal or conflict of the last decision, by entry id. */
  conflicts = $state.raw<Record<string, { agents: string; yours: string }>>({});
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

  /** SM-CG-7.4: an entry's overlap, if another run also changes its file. */
  overlapOf(review: ReviewTask, entry: string): EntryOverlap | null {
    return review.overlaps?.find((o) => o.entry_id === entry) ?? null;
  }

  /** The request of another run's coding task: the other open change sets are this project's own
   *  review list (PRJ-MR-1), so the request is read there; its id stands in while it is not. */
  requestOf(task: string): string {
    return this.tasks.find((r) => r.task.id === task)?.task.request ?? task;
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

  async decide(entry: string, decision: EntryDecision): Promise<DecisionOutcome | null> {
    if (this.busy) return null;
    this.busy = true;
    const out = await this.#handle.call('projects.decide_entry', { decision, entry });
    this.busy = false;
    if (out.kind === 'error') {
      this.error = out.error;
      return null;
    }
    this.error = null;
    if (out.result.kind === 'conflict') {
      this.conflicts = { ...this.conflicts, [entry]: { agents: out.result.agents, yours: out.result.yours } };
    } else {
      const { [entry]: _gone, ...rest } = this.conflicts;
      this.conflicts = rest;
      await this.load();
    }
    return out.result;
  }

  /** Keep one of several attempts at a request; the others are set aside by the Project Service. */
  async keepAttempt(task: string): Promise<boolean> {
    const out = await this.#handle.call('projects.keep_attempt', { task });
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    await this.load();
    return true;
  }

  /** The engineer's commit, then push. A failed commit sends no push. */
  async commitAndPush(message: string): Promise<boolean> {
    this.busy = true;
    const commit = await this.#handle.call('projects.commit', { message, project_id: this.projectId });
    if (commit.kind === 'error') {
      this.busy = false;
      this.error = commit.error;
      return false;
    }
    // spec: ordin-desktop/components/ScreensModule#SM-CT-3
    gitStateChanged();
    const push = await this.#handle.call('projects.push', { project_id: this.projectId });
    this.busy = false;
    if (push.kind === 'error') {
      this.error = push.error;
      return false;
    }
    this.error = null;
    await this.load();
    return true;
  }
}
