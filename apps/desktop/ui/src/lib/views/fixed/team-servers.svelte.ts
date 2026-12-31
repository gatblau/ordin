// Team servers on the screens (ScreensModule.md, *Team workspaces through a team server*): the teams of the
// connected team servers, how a team workspace is shared, and moving it. A server answers `team.mine` and
// `team_sync.workspaces` itself, so each is asked on that server's own handle; one that does not answer
// just now offers nothing. A build without the local `team` commands offers none of it.
//
// spec: ordin-desktop/components/ScreensModule#SM-TSV-1
// spec: ordin-desktop/components/ScreensModule#SM-TSV-2
// spec: ordin-desktop/components/ScreensModule#SM-TSV-3
import { answers } from '../../backend/groups';
import { t } from '../../i18n/fluent';
import type { TeamCarrierRef, TeamRole, TeamSyncWorkspace } from '../../service-api/team-server.gen';
import type { ServiceError, TeamFolderChoice } from '../../service-api/types.gen';
import type { BackendState } from '../../store/backend-state.svelte';
import type { Outcome } from './team-workspace.svelte';
import { splitFolderAddress, splitRepositoryAddress } from './team.svelte';
import type { Handle } from './util';

/** One team of one connected team server. */
export interface TeamOnServer {
  backend: string;
  server: string;
  team_id: string;
  team: string;
  role: TeamRole;
}

/** One workspace a team server carries, as **Open a team workspace…** lists it. */
export interface WorkspaceOnServer extends TeamOnServer {
  workspace_id: string;
  name: string;
}

/** The key of a team or of a workspace on it, for a list's value. */
export const teamKey = (team: TeamOnServer): string => `${team.backend}/${team.team_id}`;
export const workspaceKey = (w: WorkspaceOnServer): string => `${teamKey(w)}/${w.workspace_id}`;

type Teams = Pick<BackendState, 'kind' | 'groups' | 'handle' | 'connection' | 'displayName' | 'id'>;

export const ROLE_MESSAGE: Readonly<Record<TeamRole, string>> = {
  owner: 'team-server-role-owner',
  member: 'team-server-role-member',
  reader: 'team-server-role-reader',
};

/** This desktop's build carries workspaces through team servers (SVC-TS-1). */
export function carriesThroughServers(local: Pick<BackendState, 'groups'>): boolean {
  return answers(local, 'team.carrier');
}

/** The teams of one server, or none when it is not a team server or does not answer. */
export async function teamsOf(server: Teams): Promise<TeamOnServer[]> {
  if (server.kind !== 'server' || server.connection !== 'connected' || !answers(server, 'team.mine')) return [];
  const out = await server.handle.call('team.mine', {});
  if (out.kind !== 'ok') return [];
  return out.result.map((m) => ({ backend: server.id, server: server.displayName, team_id: m.team_id, team: m.name, role: m.role }));
}

/** The teams of every connected team server, in the servers' order; the servers are asked together. */
export async function teamsOnServers(states: readonly Teams[]): Promise<TeamOnServer[]> {
  const local = states.find((s) => s.kind === 'local');
  if (local === undefined || !carriesThroughServers(local)) return [];
  return (await Promise.all(states.map(teamsOf))).flat();
}

/** The workspaces the teams carry; one moved to another place is not listed. */
export async function workspacesOnServers(states: readonly Teams[], teams: readonly TeamOnServer[]): Promise<WorkspaceOnServer[]> {
  const lists = await Promise.all(
    teams.map(async (team) => {
      const out = await states.find((s) => s.id === team.backend)?.handle.call('team_sync.workspaces', { team_id: team.team_id });
      if (out === undefined || out.kind !== 'ok') return [];
      return out.result.filter((w: TeamSyncWorkspace) => w.carrier_state === 'active').map((w: TeamSyncWorkspace) => ({ ...team, workspace_id: w.workspace_id, name: w.name }));
    }),
  );
  return lists.flat();
}

/** The share dialog's choice for a team. */
export function teamChoice(team: TeamOnServer): TeamFolderChoice {
  return { kind: 'team_server', backend: team.backend, team_id: team.team_id };
}

/** A team as a list names it: "Payments · Northwind server". */
export const teamLine = (team: TeamOnServer): string => t('team-server-team', { team: team.team, server: team.server });

/** SM-TSV-2: the line of a workspace's details that says how it is shared. */
export function carrierLine(carrier: TeamCarrierRef): string {
  return carrier.kind === 'team_server' ? t('team-ws-through-server', { server: carrier.server_name }) : t('team-ws-through-repository');
}

/** The move a workspace's ⋯ menu offers (SM-TSV-2), or `null`. */
export type MoveOffer = 'to_server' | 'to_repository' | null;

/**
 * SM-TSV-2: owners only. On a team server the owner is the team's; a repository has no owners, so there it is
 * someone who can change it, with a team they own to move to (TeamCarrier.md *Internal Logic* 7).
 */
export function moveOffer(carrier: TeamCarrierRef | null, canChange: boolean, teams: readonly TeamOnServer[]): MoveOffer {
  if (carrier === null) return null;
  if (carrier.kind === 'team_server') {
    const own = teams.find((x) => x.backend === carrier.backend && x.team_id === carrier.team_id);
    return own?.role === 'owner' ? 'to_repository' : null;
  }
  return canChange && teams.some((x) => x.role === 'owner') ? 'to_server' : null;
}

/** A pasted address as the repository and folder a workspace moves to; `null` when it is not one. */
export function repositoryCarrier(address: string): TeamCarrierRef | null {
  const parsed = splitFolderAddress(address) ?? splitRepositoryAddress(address);
  return parsed === null ? null : { kind: 'git_folder', repository: parsed.url, folder: parsed.path };
}

/** `team.carrier`; `null` when the workspace has none or the command is not answered. */
export async function carrierOf(handle: Handle, workspaceId: string): Promise<TeamCarrierRef | null> {
  const out = await handle.call('team.carrier', { workspace_id: workspaceId });
  return out.kind === 'ok' ? out.result : null;
}

/** `team.move`: the refusal, or `null` once moved. */
export async function moveWorkspace(handle: Handle, workspaceId: string, to: TeamCarrierRef): Promise<ServiceError | null> {
  const out = await handle.call('team.move', { workspace_id: workspaceId, to });
  return out.kind === 'ok' ? null : out.error;
}

/** `team.open_from_server`: the new workspace's id. */
export async function openFromServer(handle: Handle, w: WorkspaceOnServer): Promise<Outcome<string>> {
  const out = await handle.call('team.open_from_server', { backend: w.backend, team_id: w.team_id, workspace_id: w.workspace_id });
  return out.kind === 'ok' ? { ok: true, value: out.result.id } : { ok: false, error: out.error };
}
