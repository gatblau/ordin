// Settings › LeanIX (ADR-149, ADR-150): one address field and **Connect LeanIX**, the waiting line while the
// sign-in window is open, "Connected to <workspace>" with **Disconnect…** and **Recent changes**, and
// **Sign in again** once the sign-in has ended. The panel reads `leanix.status` when it opens and after every
// `leanix.*` command it sends.
//
// spec: ordin-desktop/components/ScreensModule#SM-LX-4
// spec: ordin-desktop/components/ScreensModule#SM-LX-5
import type { BackendHandle } from '../../backend/backend';
import type { LeanixChangeOut, LeanixStatus, ServiceError } from '../../service-api/types.gen';
import { SignInsModel } from './signins-model.svelte';

/** The panel's state: one main action each (SM-LX-5). */
export type LeanixPanelState = 'loading' | 'not_connected' | 'connected' | 'needs_sign_in';

/** Errors drawn beside the address field rather than under the button (SM-LX-5 *Errors*). */
const FIELD_ERRORS = new Set(['LEANIX_ADDRESS_INVALID']);

/** A change whose row offers **Try again** (SM-LX-4). */
export const RETRYABLE = new Set(['refused', 'not_sent']);

export class LeanixModel {
  status = $state.raw<LeanixStatus | null>(null);
  address = $state('');
  /** `leanix.connect` or `leanix.sign_in_again` is running: the button waits for the person. */
  waiting = $state(false);
  /** An error drawn beside the address field. */
  fieldError = $state<ServiceError | null>(null);
  /** An error drawn under the button. */
  error = $state<ServiceError | null>(null);
  confirmDisconnect = $state(false);
  changes = $state.raw<LeanixChangeOut[]>([]);
  changesError = $state<ServiceError | null>(null);
  readonly #handle: BackendHandle;
  readonly #signIns: SignInsModel;
  readonly #workspace: () => string | null;

  constructor(handle: BackendHandle, workspace: () => string | null = () => null, signIns: SignInsModel = new SignInsModel(handle)) {
    this.#handle = handle;
    this.#workspace = workspace;
    this.#signIns = signIns;
  }

  get state(): LeanixPanelState {
    const s = this.status;
    if (s === null) return 'loading';
    if (s.workspace === null || s.workspace === undefined) return 'not_connected';
    return s.needs_sign_in ? 'needs_sign_in' : 'connected';
  }

  /** **Connect LeanIX** is enabled once the field is not empty. */
  get canConnect(): boolean {
    return !this.waiting && this.address.trim() !== '';
  }

  async load(): Promise<void> {
    const out = await this.#handle.call('leanix.status', {});
    if (out.kind === 'error') {
      this.error = out.error;
      return;
    }
    this.status = out.result;
    if (this.state === 'connected') await this.loadChanges();
    else this.changes = [];
  }

  async loadChanges(): Promise<void> {
    const workspace = this.#workspace();
    if (workspace === null) {
      this.changes = [];
      return;
    }
    const out = await this.#handle.call('leanix.changes', { workspace_id: workspace });
    if (out.kind === 'ok') {
      this.changes = out.result.items;
      this.changesError = null;
    } else this.changesError = out.error;
  }

  #fail(error: ServiceError): void {
    if (FIELD_ERRORS.has(error.code)) this.fieldError = error;
    else this.error = error;
  }

  /** **Connect LeanIX**: `leanix.connect { address }`; the field keeps what the person typed on an error. */
  async connect(): Promise<boolean> {
    if (!this.canConnect) return false;
    this.error = null;
    this.fieldError = null;
    this.waiting = true;
    const out = await this.#handle.call('leanix.connect', { address: this.address.trim() });
    this.waiting = false;
    if (out.kind === 'error') this.#fail(out.error);
    else this.address = '';
    await this.load();
    return out.kind === 'ok';
  }

  /** **Sign in again**: `leanix.sign_in_again`, sent only when the person presses it. */
  async signInAgain(): Promise<boolean> {
    if (this.waiting) return false;
    this.error = null;
    this.waiting = true;
    const out = await this.#handle.call('leanix.sign_in_again', {});
    this.waiting = false;
    if (out.kind === 'error') this.error = out.error;
    await this.load();
    return out.kind === 'ok';
  }

  /** **Disconnect**: `identity.sign_out` of the LeanIX credential, then `leanix.disconnect`. */
  async disconnect(): Promise<void> {
    this.confirmDisconnect = false;
    this.error = null;
    await this.#signIns.load();
    const credential = this.#signIns.items.find((c) => c.kind === 'leanix');
    if (credential !== undefined && !(await this.#signIns.signOut(credential.id))) {
      this.error = this.#signIns.error;
      await this.load();
      return;
    }
    const out = await this.#handle.call('leanix.disconnect', {});
    await this.load();
    // A `LEANIX_WINDOW_UNAVAILABLE` answer shows its sentence after the panel returns to Not connected.
    if (out.kind === 'error') this.error = out.error;
  }

  /** **Try again** on a refused or unsent change: `leanix.try_again`, then the list again. */
  async tryAgain(changeId: string): Promise<void> {
    const workspace = this.#workspace();
    if (workspace === null) return;
    const out = await this.#handle.call('leanix.try_again', { workspace_id: workspace, change_id: changeId });
    if (out.kind === 'error') this.changesError = out.error;
    await this.load();
  }
}
