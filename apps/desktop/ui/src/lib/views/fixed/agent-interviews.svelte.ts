// The Agent builder's interviews on its page (SM-AG-9, SM-AG-10): the workspace's interviews, latest first,
// read with `authoring.descriptions`; one whose build is unfinished marked from `authoring.builder_runs`;
// a chosen one read in full with `authoring.description`; and **Save as file**, which runs on this computer
// only (`authoring.save_description`), where a cancelled dialog shows nothing.
//
// spec: ordin-desktop/components/ScreensModule#SM-AG-9
// spec: ordin-desktop/components/ScreensModule#SM-AG-10
import type { BackendHandle } from '../../backend/backend';
import type { BuilderRunSummary, DescriptionStatus, DescriptionSummary, DescriptionView } from '../../service-api/authoring.gen';
import type { ServiceError } from '../../service-api/types.gen';

const DIALOG_CANCELLED = 'DSK_DIALOG_CANCELLED';

/** The message id of an interview's status in words. */
export const interviewStatusMessage = (status: DescriptionStatus): string => `agent-page-interview-${status}`;

/** The message id of a section's heading, by its snake_case key. */
export const sectionMessage = (key: string): string => `agent-page-interview-section-${key.replace(/_/g, '-')}`;

/** The interviews, latest first. */
export function latestFirst(rows: readonly DescriptionSummary[]): DescriptionSummary[] {
  return [...rows].sort((a, b) => Date.parse(b.updated_at) - Date.parse(a.updated_at));
}

/** The interviews a build still drafting or reviewing is made from. */
export function unfinishedBuilds(runs: readonly BuilderRunSummary[]): Set<string> {
  return new Set(runs.filter((r) => (r.status === 'drafting' || r.status === 'reviewing') && r.description != null).map((r) => r.description as string));
}

export type SaveOutcome = { kind: 'saved' } | { kind: 'cancelled' } | { kind: 'error'; error: ServiceError };

export class AgentInterviews {
  rows = $state.raw<DescriptionSummary[]>([]);
  unfinished = $state.raw<Set<string>>(new Set());
  loaded = $state(false);
  error = $state.raw<ServiceError | null>(null);
  /** The interview shown in full, and its text once read. */
  open = $state<string | null>(null);
  view = $state.raw<DescriptionView | null>(null);
  readonly #handle: Pick<BackendHandle, 'call'>;
  readonly #workspaceId: string;
  readonly #readsRuns: boolean;

  constructor(handle: Pick<BackendHandle, 'call'>, workspaceId: string, readsRuns: boolean) {
    this.#handle = handle;
    this.#workspaceId = workspaceId;
    this.#readsRuns = readsRuns;
  }

  async load(): Promise<void> {
    const [list, runs] = await Promise.all([
      this.#handle.call('authoring.descriptions', this.#workspaceId),
      this.#readsRuns ? this.#handle.call('authoring.builder_runs', this.#workspaceId) : Promise.resolve(null),
    ]);
    this.loaded = true;
    if (list.kind === 'error') {
      this.error = list.error;
      this.rows = [];
      return;
    }
    this.error = null;
    this.rows = latestFirst(list.result);
    this.unfinished = runs !== null && runs.kind === 'ok' ? unfinishedBuilds(runs.result) : new Set();
  }

  /** Choosing a line opens it in place; choosing the open one closes it. */
  async toggle(id: string): Promise<void> {
    if (this.open === id) {
      this.open = null;
      this.view = null;
      return;
    }
    this.open = id;
    this.view = null;
    const out = await this.#handle.call('authoring.description', id);
    if (this.open !== id) return;
    if (out.kind === 'error') {
      this.error = out.error;
      return;
    }
    this.error = null;
    this.view = out.result;
  }

  /** `authoring.save_description { workspace_id, description_id }`. */
  async save(id: string): Promise<SaveOutcome> {
    const out = await this.#handle.call('authoring.save_description', { workspace_id: this.#workspaceId, description_id: id });
    if (out.kind === 'ok') return { kind: 'saved' };
    return out.error.code === DIALOG_CANCELLED ? { kind: 'cancelled' } : { kind: 'error', error: out.error };
  }
}
