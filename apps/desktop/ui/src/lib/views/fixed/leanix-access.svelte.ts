// An agent's LeanIX permission in a workspace (SM-LX-2): **LeanIX access…** in the agent's actions menu is
// offered only while LeanIX is connected; its choice of **No access**, **Read LeanIX** and **Read and ask to
// change LeanIX** sends `leanix.set_access`, and the agent's page shows "LeanIX: read" or "LeanIX: read and ask
// to change" when set.
//
// spec: ordin-desktop/components/ScreensModule#SM-LX-2
import type { BackendHandle } from '../../backend/backend';
import type { LeanixAccess, ServiceError } from '../../service-api/types.gen';

/** The three choices, `none` sending `access: null`. */
export type LeanixChoice = LeanixAccess | 'none';

export class LeanixAccessModel {
  /** LeanIX is connected (`leanix.status` names a workspace). */
  connected = $state(false);
  access = $state<LeanixAccess | null>(null);
  /** The dialog is open, with the choice it shows. */
  choosing = $state(false);
  choice = $state<LeanixChoice>('none');
  error = $state<ServiceError | null>(null);
  readonly #handle: BackendHandle;
  readonly #workspaceId: string;
  readonly #agentInstanceId: string;

  constructor(handle: BackendHandle, workspaceId: string, agentInstanceId: string) {
    this.#handle = handle;
    this.#workspaceId = workspaceId;
    this.#agentInstanceId = agentInstanceId;
  }

  async load(): Promise<void> {
    const status = await this.#handle.call('leanix.status', {});
    this.connected = status.kind === 'ok' && status.result.workspace !== null && status.result.workspace !== undefined;
    if (!this.connected) {
      this.access = null;
      return;
    }
    const grants = await this.#handle.call('leanix.access', { workspace_id: this.#workspaceId });
    if (grants.kind === 'ok') this.access = grants.result.find((g) => g.agent_instance_id === this.#agentInstanceId)?.access ?? null;
  }

  open(): void {
    this.choice = this.access ?? 'none';
    this.error = null;
    this.choosing = true;
  }

  /** Sends the chosen permission; the dialog stays open with the error when it is refused. */
  async save(): Promise<boolean> {
    const access = this.choice === 'none' ? null : this.choice;
    const out = await this.#handle.call('leanix.set_access', { workspace_id: this.#workspaceId, agent_instance_id: this.#agentInstanceId, access });
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    this.access = access;
    this.choosing = false;
    return true;
  }
}
