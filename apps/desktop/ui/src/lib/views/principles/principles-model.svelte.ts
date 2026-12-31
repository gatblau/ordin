// The principles screen of one workspace (SM-AU-3, SM-AU-4, SM-AU-12, SM-AU-13): the workspace's switch, its
// Principles and Boundaries lists in order, and Save, the one main action. The switch is sent at once with
// `workspaces.set_autonomy`; the lists are sent together with `workspaces.set_principles`.
//
// spec: ordin-desktop/components/ScreensModule#SM-AU-3
// spec: ordin-desktop/components/ScreensModule#SM-AU-4
// spec: ordin-desktop/components/ScreensModule#SM-AU-12
// spec: ordin-desktop/components/ScreensModule#SM-AU-13
// spec: ordin-desktop/components/ScreensModule#SM-AU-18
import type { BackendHandle } from '../../backend/backend';
import type { ServiceError, WorkspacePrinciplesView } from '../../service-api/types.gen';
import { SCREEN_IDS } from '../../shell/screens';

export const PRINCIPLES_SCREEN = SCREEN_IDS.principles;
/** At most 20 rows in a list and 300 characters in a row (WS-PR-4); the counter shows from 250. */
export const MAX_ROWS = 20;
export const MAX_CHARS = 300;
export const COUNTER_FROM = 250;

export type ListName = 'principles' | 'boundaries';

export interface Row {
  id: number;
  text: string;
}

const chars = (text: string): number => [...text].length;

export class PrinciplesModel {
  stored = $state.raw<WorkspacePrinciplesView | null>(null);
  principles = $state<Row[]>([]);
  boundaries = $state<Row[]>([]);
  /** The switch as drawn; it follows `stored.autonomy_on` except while a change is in flight. */
  on = $state(true);
  loadError = $state<ServiceError | null>(null);
  switchError = $state<ServiceError | null>(null);
  /** A refusal of Save, drawn under the list it concerns; `null` list is the whole screen. */
  saveError = $state<{ list: ListName | null; error: ServiceError } | null>(null);
  saving = $state(false);
  /** SM-AU-18: the workspace is a team workspace that syncs, so its lists are shared with the team. */
  teamShared = $state(false);
  /** SM-AU-4: the person is closing the screen with unsaved changes. */
  askingLeave = $state(false);
  #next = 0;
  readonly #handle: BackendHandle;
  readonly workspaceId: string;

  constructor(handle: BackendHandle, workspaceId: string) {
    this.#handle = handle;
    this.workspaceId = workspaceId;
  }

  #rows(texts: readonly string[]): Row[] {
    return texts.map((text) => ({ id: this.#next++, text }));
  }

  #take(view: WorkspacePrinciplesView, lists: boolean): void {
    this.stored = view;
    this.on = view.autonomy_on;
    if (lists) {
      this.principles = this.#rows(view.principles);
      this.boundaries = this.#rows(view.boundaries);
    }
  }

  async load(): Promise<void> {
    const out = await this.#handle.call('workspaces.principles', { workspace_id: this.workspaceId });
    if (out.kind === 'ok') {
      this.#take(out.result, true);
      this.loadError = null;
    } else this.loadError = out.error;
  }

  /**
   * SM-AU-18: one read of `team_knowledge.status`; a team workspace that syncs draws the shared line. Any
   * failure, or a backend that does not answer the command, leaves the line out.
   */
  // spec: ordin-desktop/components/ScreensModule#SM-AU-18
  async loadTeam(): Promise<void> {
    try {
      const out = await this.#handle.call('team_knowledge.status', { ws: this.workspaceId });
      this.teamShared = out.kind === 'ok' && out.result.team_workspace?.state === 'team';
    } catch {
      this.teamShared = false;
    }
  }

  list(name: ListName): Row[] {
    return name === 'principles' ? this.principles : this.boundaries;
  }

  #set(name: ListName, rows: Row[]): void {
    if (name === 'principles') this.principles = rows;
    else this.boundaries = rows;
  }

  canAdd(name: ListName): boolean {
    return this.list(name).length < MAX_ROWS;
  }

  add(name: ListName): void {
    if (this.canAdd(name)) this.#set(name, [...this.list(name), { id: this.#next++, text: '' }]);
  }

  edit(name: ListName, id: number, text: string): void {
    this.#set(name, this.list(name).map((r) => (r.id === id ? { id, text } : r)));
  }

  remove(name: ListName, id: number): void {
    this.#set(name, this.list(name).filter((r) => r.id !== id));
  }

  /** Moves a row one place; `-1` is up. Does nothing at either end. */
  move(name: ListName, id: number, by: -1 | 1): void {
    const rows = [...this.list(name)];
    const at = rows.findIndex((r) => r.id === id);
    const to = at + by;
    if (at < 0 || to < 0 || to >= rows.length) return;
    [rows[at], rows[to]] = [rows[to] as Row, rows[at] as Row];
    this.#set(name, rows);
  }

  texts(name: ListName): string[] {
    return this.list(name).map((r) => r.text);
  }

  /** Whether something differs from what is stored: Save is enabled only then. */
  get dirty(): boolean {
    const s = this.stored;
    if (s === null) return false;
    const same = (a: readonly string[], b: readonly string[]): boolean => a.length === b.length && a.every((x, i) => x === b[i]);
    return !same(this.texts('principles'), s.principles) || !same(this.texts('boundaries'), s.boundaries);
  }

  /** The first list a `WS_PRINCIPLES_INVALID` refusal concerns, judged from the rows as WS-PR-4 judges them. */
  #invalidList(): ListName | null {
    for (const name of ['principles', 'boundaries'] as const) {
      const rows = this.list(name);
      if (rows.length > MAX_ROWS || rows.some((r) => r.text.trim() === '' || chars(r.text.trim()) > MAX_CHARS)) return name;
    }
    return null;
  }

  async save(): Promise<boolean> {
    this.saving = true;
    const out = await this.#handle.call('workspaces.set_principles', {
      workspace_id: this.workspaceId,
      principles: this.texts('principles'),
      boundaries: this.texts('boundaries'),
    });
    this.saving = false;
    if (out.kind === 'ok') {
      // WS-DR-2: saving leaves the switch as it is; the stored value is drawn.
      this.#take(out.result, true);
      this.saveError = null;
      return true;
    }
    const list = out.error.code === 'SVC_INPUT_INVALID' || out.error.code === 'WS_PRINCIPLES_INVALID' ? (this.#invalidList() ?? 'principles') : null;
    this.saveError = { list, error: out.error };
    return false;
  }

  /** The switch is sent at once (SM-AU-3); a refusal returns it to its stored value (SM-AU-13). */
  async setOn(on: boolean): Promise<void> {
    this.on = on;
    const out = await this.#handle.call('workspaces.set_autonomy', { workspace_id: this.workspaceId, on });
    if (out.kind === 'ok') {
      this.#take(out.result, false);
      this.switchError = null;
    } else {
      this.on = this.stored?.autonomy_on ?? !on;
      this.switchError = out.error;
    }
  }

  /** The close guard (SM-AU-4): with unsaved changes the question is shown and the tab stays. */
  mayClose(): boolean {
    if (!this.dirty) return true;
    this.askingLeave = true;
    return false;
  }

  /** Forgets the unsaved rows: the lists show what is stored again. */
  discard(): void {
    if (this.stored !== null) this.#take(this.stored, true);
    this.saveError = null;
    this.askingLeave = false;
  }
}

/** One model per open principles screen, so edits survive switching tabs; kept per backend connection. */
const models = new WeakMap<BackendHandle, Map<string, PrinciplesModel>>();

export function principlesModelOf(handle: BackendHandle, workspaceId: string): PrinciplesModel {
  let byWorkspace = models.get(handle);
  if (byWorkspace === undefined) {
    byWorkspace = new Map();
    models.set(handle, byWorkspace);
  }
  let m = byWorkspace.get(workspaceId);
  if (m === undefined) {
    m = new PrinciplesModel(handle, workspaceId);
    byWorkspace.set(workspaceId, m);
  }
  return m;
}

export function forgetPrinciplesModel(handle: BackendHandle, workspaceId: string): void {
  models.get(handle)?.delete(workspaceId);
}
