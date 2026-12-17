// A builder run (SM-AB-5; screen `builder-run:<run id>`) and an improve run's proposal (SM-AB-6): round n
// of cap, each part with its latest verdict, the stop reason in plain words, the failing items with
// **Waive** behind a confirmation, and the proposal's entries with a tick each.
//
// spec: ordin-desktop/components/ScreensModule#SM-AB-5
// spec: ordin-desktop/components/ScreensModule#SM-AB-6
// spec: ordin-desktop/components/ScreensModule#SM-AB-11
// spec: ordin-desktop/components/ScreensModule#SM-AB-14
import { SvelteSet } from 'svelte/reactivity';

import type { BuilderRunView, BuilderStopReason, PartVerdict } from '../../service-api/authoring.gen';
import type { ServiceError } from '../../service-api/types.gen';
import type { Handle } from '../fixed/util';

/** The message id of a stop reason in plain words. */
export function stopMessage(reason: BuilderStopReason): string {
  return `builder-stop-${reason.replace(/_/g, '-')}`;
}

/** The agent builder's identifier in the bundled catalogue; its tree node lists the builder runs (SM-AB-5). */
export const AGENT_BUILDER_IDENTIFIER = 'urn:ordin:default:workspaces:agent-builder';

/** The screen a builder run opens on (`builder-run:<run id>`). */
export const BUILDER_RUN_SCREEN = 'builder-run';

/** The message id of a run's operation in plain words. */
export const operationMessage = (operation: BuilderRunView['operation']): string => `builder-operation-${operation.replace(/_/g, '-')}`;

/** The message id of a run's status. */
export const statusMessage = (status: BuilderRunView['status']): string => `builder-run-status-${status}`;

/** Whether a failing verdict is waived already. */
export function waived(view: BuilderRunView, v: PartVerdict): boolean {
  return view.waivers.some((w) => w.part === v.part && w.criterion === v.criterion);
}

/** The screen's one main action (UX guidelines §4): adding a passed build or fix to *My agents* (SM-AB-11),
 * applying the ticked entries while an improve run has entries not yet applied, else reading the report. */
export function mainAction(view: BuilderRunView): 'add' | 'apply' | 'report' {
  if ((view.operation === 'build' || view.operation === 'fix') && view.status === 'passed') return 'add';
  return view.operation === 'improve' && view.proposals.some((p) => p.part != null && p.accepted_at == null) ? 'apply' : 'report';
}

/** What **Add to my agents** gave (SM-AB-11): the agent's name, its identifier in the library, and its
 * instance in the workspace when the add finished there. */
export interface AddedToMyAgents {
  name: string;
  identifier: string;
  instance: string | null;
}

export class BuilderRunModel {
  view = $state.raw<BuilderRunView | null>(null);
  error = $state.raw<ServiceError | null>(null);
  busy = $state(false);
  showReport = $state(false);
  /** **Add to my agents** is running (SM-AB-11). */
  adding = $state(false);
  /** What the last **Add to my agents** gave. */
  added = $state.raw<AddedToMyAgents | null>(null);
  /** The refusal of the last **Add to my agents**, drawn under the button. */
  addError = $state.raw<ServiceError | null>(null);
  /** The refusal of the last **Show in folder** (SM-AB-14), drawn under the actions. */
  folderError = $state.raw<ServiceError | null>(null);
  /** The failing verdict whose **Waive** the person pressed, awaiting the confirmation. */
  asking = $state.raw<PartVerdict | null>(null);
  readonly ticked = new SvelteSet<number>();

  readonly #handle: Handle;
  readonly #run: string;

  constructor(handle: Handle, run: string) {
    this.#handle = handle;
    this.#run = run;
  }

  async load(): Promise<void> {
    const out = await this.#handle.call('authoring.builder_run', this.#run);
    if (out.kind === 'ok') {
      this.view = out.result;
      this.error = null;
    } else this.error = out.error;
  }

  askWaive(v: PartVerdict): void {
    this.asking = v;
  }

  cancelWaive(): void {
    this.asking = null;
  }

  /** Only after the confirmation (SM-AB-5); the person alone waives (AB-18). */
  async waive(): Promise<void> {
    const v = this.asking;
    if (v === null || this.busy) return;
    this.busy = true;
    const out = await this.#handle.call('authoring.waive', { run: this.#run, part: v.part, criterion: v.criterion });
    this.busy = false;
    if (out.kind === 'ok') {
      this.view = out.result;
      this.error = null;
      this.asking = null;
    } else this.error = out.error;
  }

  /** **Add to my agents** (SM-AB-11): the run's agent goes to *My agents* and into the workspace; the
   * agent's name is read from the library for the line that follows. Pressed again after a later fix
   * run, it offers the update as for any agent. */
  async addToMyAgents(workspaceId: string | null): Promise<void> {
    if (workspaceId === null || this.adding) return;
    this.adding = true;
    this.added = null;
    this.addError = null;
    const out = await this.#handle.call('authoring.add_to_my_agents', { workspace_id: workspaceId, run_id: this.#run });
    if (out.kind !== 'ok') {
      this.adding = false;
      this.addError = out.error;
      return;
    }
    const part = await this.#handle.call('catalogue.part', { id: out.result.agent });
    this.adding = false;
    this.added = {
      name: part.kind === 'ok' ? part.result.part.name : '',
      identifier: part.kind === 'ok' ? part.result.part.identifier : '',
      instance: out.result.instance ?? null,
    };
  }

  /** **Show in folder** (SM-AB-14): the run's folder in Finder or File Explorer, for a run of any
   * status. A folder not on disk yet is refused and kept for the line under the actions. */
  async showInFolder(workspaceId: string | null): Promise<void> {
    if (workspaceId === null) return;
    this.folderError = null;
    const out = await this.#handle.call('authoring.show_run_folder', { workspace_id: workspaceId, run_id: this.#run });
    if (out.kind !== 'ok') this.folderError = out.error;
  }

  toggle(entry: number): void {
    if (this.ticked.has(entry)) this.ticked.delete(entry);
    else this.ticked.add(entry);
  }

  /** **Apply the ticked changes** (SM-AB-6): only the ticked entries are sent. */
  async applyTicked(): Promise<void> {
    if (this.ticked.size === 0 || this.busy) return;
    this.busy = true;
    const entries = [...this.ticked].sort((a, b) => a - b);
    const out = await this.#handle.call('authoring.accept_proposal', { run: this.#run, entries });
    this.busy = false;
    if (out.kind === 'ok') {
      this.view = out.result;
      this.error = null;
      this.ticked.clear();
    } else this.error = out.error;
  }
}
