// Code settings… for a workspace (ScreensModule.md SM-CG-8.1): one switch per linked repository, "Workflows
// may commit to their own branch in [repository]", off by default. Turning one on asks first; turning one
// off acts at once (WorkspaceService.md WS-CC-3, WS-CC-4).
//
// spec: ordin-desktop/components/ScreensModule#SM-CG-8
import type { RepositoryCodeSetting, ServiceError } from '../../service-api/types.gen';
import type { Handle } from '../fixed/util';

export interface CodeSettingRow {
  setting: RepositoryCodeSetting;
  /** The repository's name, from the workspace's link to it. */
  name: string;
}

export class CodeSettingsModel {
  rows = $state.raw<CodeSettingRow[]>([]);
  error = $state.raw<ServiceError | null>(null);
  loaded = $state(false);
  busy = $state(false);
  /** The repository whose switch waits for the confirmation. */
  asking = $state.raw<CodeSettingRow | null>(null);
  /** The polite status line after a switch was turned off. */
  status = $state('');
  readonly #handle: Handle;
  readonly workspaceId: string;

  constructor(handle: Handle, workspaceId: string) {
    this.#handle = handle;
    this.workspaceId = workspaceId;
  }

  async load(): Promise<void> {
    const settings = await this.#handle.call('workspaces.code_settings', { workspace_id: this.workspaceId });
    if (settings.kind === 'error') {
      this.error = settings.error;
      return;
    }
    const links = await this.#handle.call('workspaces.links', { workspace_id: this.workspaceId });
    const names = new Map<string, string>();
    if (links.kind === 'ok') for (const link of links.result) if (link.place_id) names.set(link.place_id, link.display_name);
    this.error = null;
    this.rows = settings.result.map((setting) => ({ setting, name: names.get(setting.place_id) ?? setting.place_id }));
    this.loaded = true;
  }

  /** The switch was toggled: on asks first, off acts at once. */
  toggle(row: CodeSettingRow): void {
    if (row.setting.workflows_may_commit) void this.#set(row, false, false);
    else this.asking = row;
  }

  /** The confirmation's verb. */
  async confirm(): Promise<void> {
    const row = this.asking;
    this.asking = null;
    if (row !== null) await this.#set(row, true, true);
  }

  /** The confirmation's Cancel: nothing is sent and the switch stays off. */
  cancel(): void {
    this.asking = null;
  }

  async #set(row: CodeSettingRow, on: boolean, confirmed: boolean): Promise<void> {
    this.busy = true;
    const out = await this.#handle.call('workspaces.set_workflow_commit', {
      workspace_id: this.workspaceId,
      place_id: row.setting.place_id,
      on,
      confirmed,
    });
    this.busy = false;
    if (out.kind === 'error') {
      this.error = out.error;
      return;
    }
    this.error = null;
    this.rows = this.rows.map((r) => (r.setting.place_id === row.setting.place_id ? { ...r, setting: out.result } : r));
    this.status = on ? '' : row.name;
  }
}
