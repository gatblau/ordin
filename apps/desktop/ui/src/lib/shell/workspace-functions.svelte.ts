// The functions a workspace shows (SM-FN-1 to SM-FN-4): one for each workspace of the program on this
// computer, read when something first asks and again on each change of the workspace. The tree, its menu, an
// agent's page and the open screens all draw from it, so none of them needs a restart.
//
// spec: ordin-desktop/components/ScreensModule#SM-FN-1
// spec: ordin-desktop/components/ScreensModule#SM-FN-3
import type { BackendHandle } from '../backend/backend';
import type { FunctionView, ServiceError, WorkspaceFunction } from '../service-api/types.gen';
import type { BackendState } from '../store/backend-state.svelte';
import { registersChanged } from '../views/register/registers.svelte';

/** The name of each function, as its row in the tree has it. */
export const FUNCTION_NAMES: Readonly<Record<WorkspaceFunction, string>> = {
  agents: 'tree-agents',
  architecture: 'tree-architecture',
  dashboards: 'tree-dashboards',
  minutes: 'minutes-tree',
  email: 'tree-email',
  telegram: 'tree-telegram',
  slack: 'tree-slack',
  knowledge: 'tree-knowledge',
};

/** Those a workspace shows until the person hides them, so also before the answer and when it cannot be read. */
// spec: ordin-desktop/components/ScreensModule#SM-FN-5
const STARTS_SHOWN: ReadonlySet<WorkspaceFunction> = new Set(['agents', 'dashboards', 'knowledge']);

export class WorkspaceFunctions {
  /** What the backend answered; `null` until it has. */
  views = $state.raw<readonly FunctionView[] | null>(null);
  /** Why they could not be read. */
  error = $state.raw<ServiceError | null>(null);
  /** The function whose change was refused last, and why. */
  refused = $state.raw<{ function: WorkspaceFunction; error: ServiceError } | null>(null);
  readonly #handle: BackendHandle;
  readonly #workspaceId: string;
  /** The change of the workspace that was read last. */
  #read = -1;
  #saving: Promise<void> = Promise.resolve();

  constructor(handle: BackendHandle, workspaceId: string) {
    this.#handle = handle;
    this.#workspaceId = workspaceId;
  }

  shown(name: WorkspaceFunction): boolean {
    return this.views?.find((v) => v.function === name)?.shown ?? STARTS_SHOWN.has(name);
  }

  /** Reads once for each `revision` of the workspace; a read that failed is asked for again by the person. */
  follow(revision: number): void {
    if (this.#read === revision) return;
    this.#read = revision;
    void this.load();
  }

  async load(): Promise<void> {
    const out = await this.#handle.call('workspaces.functions', { workspace_id: this.#workspaceId });
    if (out.kind === 'ok') {
      this.views = out.result;
      this.error = null;
    } else if (this.views === null) this.error = { ...out.error, action: 'try_again' };
  }

  /** Changes run one after the other, so the last one asked for is the one that stays. */
  set(name: WorkspaceFunction, on: boolean): Promise<void> {
    this.#saving = this.#saving.then(async () => {
      const out = await this.#handle.call('workspaces.set_function', { workspace_id: this.#workspaceId, function: name, on });
      if (out.kind === 'ok') {
        const now = out.result;
        this.views = (this.views ?? []).map((v) => (v.function === name ? now : v));
        this.refused = null;
        // Showing Architecture makes the workspace's first register.
        // spec: ordin-desktop/components/ScreensModule#SM-RG-71
        if (name === 'architecture' && on) registersChanged();
      } else this.refused = { function: name, error: out.error };
    });
    return this.#saving;
  }
}

const kept = new WeakMap<BackendHandle, Map<string, WorkspaceFunctions>>();

/** `null` for a server's workspace: the choice is made on this computer for its own workspaces. */
export function functionsOf(backend: BackendState, workspaceId: string): WorkspaceFunctions | null {
  if (backend.kind !== 'local') return null;
  const of = kept.get(backend.handle) ?? new Map<string, WorkspaceFunctions>();
  kept.set(backend.handle, of);
  let one = of.get(workspaceId);
  if (one === undefined) {
    // Made in a root of its own: a part of the screen does not follow a state it made itself. It lives as
    // long as its backend.
    $effect.root(() => {
      one = new WorkspaceFunctions(backend.handle, workspaceId);
    });
    of.set(workspaceId, one as unknown as WorkspaceFunctions);
  }
  return one as unknown as WorkspaceFunctions;
}

/** Whether the workspace shows the function; a server's workspace shows what its server answers. */
export const showsFunction = (backend: BackendState, workspaceId: string, name: WorkspaceFunction): boolean =>
  functionsOf(backend, workspaceId)?.shown(name) ?? true;
