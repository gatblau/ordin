// The sharing state of one workspace row in the tree (SM-TW-13, amended January 2026, user decision;
// Approved by the user January 2026): the row's ⋯ menu offers **Share with your team…** on a workspace that
// is not a team workspace, and **Shared with your team** and **Leave the team workspace** on one that is.
// The state outlives the menu, so the dialogs it opens stay open after the menu closes.
//
// spec: ordin-desktop/components/ScreensModule#SM-TW-13
// spec: ordin-desktop/components/ScreensModule#SM-TW-12
// spec: ordin-desktop/components/ScreensModule#SM-TW-SY-3
// spec: ordin-desktop/components/ScreensModule#SM-TW-SY-15
import { answers } from '../backend/groups';
import type { BackendState } from '../store/backend-state.svelte';
import { TeamController } from '../views/fixed/team.svelte';
import { offersTeamWorkspace } from '../views/fixed/team-workspace.svelte';
import { carrierOf, carriesThroughServers, moveOffer, teamsOnServers, type MoveOffer, type TeamOnServer } from '../views/fixed/team-servers.svelte';
import type { TeamCarrierRef } from '../service-api/team-server.gen';

/** Sharing is offered for a workspace of the local backend that answers both commands (SM-UP-1, SM-TW-12). */
export function sharingOffered(backend: Pick<BackendState, 'kind' | 'groups'>): boolean {
  return offersTeamWorkspace(backend, 'team_knowledge.share_workspace') && answers(backend, 'team_knowledge.status');
}

export class WorkspaceShare {
  readonly controller: TeamController;
  /** The share dialog of SM-TW-2 is open. */
  sharing = $state(false);
  /** The card under the row: the team folder and who it is shared with. */
  showing = $state(false);
  /** The Leave confirmation of SM-TW-10 is open. */
  leaving = $state(false);
  /** SM-TSV-2: how the workspace is shared, and the teams it could move to; read when the menu or the card opens. */
  carrier = $state.raw<TeamCarrierRef | null>(null);
  teams = $state.raw<TeamOnServer[]>([]);
  /** The move dialog of SM-TSV-2 is open. */
  moving = $state<Exclude<MoveOffer, null> | null>(null);
  readonly #backend: BackendState;

  constructor(backend: BackendState, workspaceId: string) {
    this.#backend = backend;
    this.controller = new TeamController(backend.handle, workspaceId);
  }

  // spec: ordin-desktop/components/ScreensModule#SM-TSV-2
  async loadCarrier(states: readonly BackendState[]): Promise<void> {
    if (!this.shared || !carriesThroughServers(this.#backend)) return;
    [this.carrier, this.teams] = await Promise.all([carrierOf(this.#backend.handle, this.controller.workspaceId), teamsOnServers(states)]);
  }
  /** A workspace whose first share still waits for approval is not moved. */
  get moveOffer(): MoveOffer {
    return this.syncs ? moveOffer(this.carrier, this.controller.status?.binding?.access === 'read_write', this.teams) : null;
  }

  /** The status has been read; nothing about sharing is offered before. */
  get known(): boolean {
    return this.controller.status !== null;
  }
  get shared(): boolean {
    return (this.controller.status?.team_workspace ?? null) !== null;
  }
  /** SM-TW-SY-3: a team workspace past its first card, which keeps in step by itself. */
  get syncs(): boolean {
    return this.controller.status?.team_workspace?.state === 'team';
  }
  /** SM-TW-SY-3: its syncing is paused. */
  get paused(): boolean {
    return this.controller.status?.team_workspace?.sync.state === 'paused';
  }
  /**
   * SM-TW-SY-15: why **Sync with the team now** is disabled, as the message id of the status line's own
   * words; `null` while it can be sent.
   */
  get syncNowBlockedBy(): string | null {
    if (this.controller.busy) return 'team-sync-syncing';
    switch (this.controller.status?.team_workspace?.sync.state) {
      case 'syncing':
        return 'team-sync-syncing';
      case 'paused':
        return 'team-sync-paused';
      case 'sign_in_needed':
        return 'team-sync-sign-in';
      case 'push_refused':
        return 'team-sync-push-refused';
      case 'needs_approval':
        return 'team-sync-needs-approval';
      default:
        return null;
    }
  }
  get folder(): string {
    const status = this.controller.status;
    return status?.header_line ?? status?.binding?.folder ?? '';
  }
}
