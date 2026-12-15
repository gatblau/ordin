// A builder run (SM-AB-5; screen `builder-run:<run id>`) and an improve run's proposal (SM-AB-6): round n
// of cap, each part with its latest verdict, the stop reason in plain words, the failing items with
// **Waive** behind a confirmation, and the proposal's entries with a tick each.
//
// spec: ordin-desktop/components/ScreensModule#SM-AB-5
// spec: ordin-desktop/components/ScreensModule#SM-AB-6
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

/** The screen's one main action (UX guidelines §4): applying the ticked entries while an improve run has
 * entries not yet applied, else reading the report. */
export function mainAction(view: BuilderRunView): 'apply' | 'report' {
  return view.operation === 'improve' && view.proposals.some((p) => p.part != null && p.accepted_at == null) ? 'apply' : 'report';
}

export class BuilderRunModel {
  view = $state.raw<BuilderRunView | null>(null);
  error = $state.raw<ServiceError | null>(null);
  busy = $state(false);
  showReport = $state(false);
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
