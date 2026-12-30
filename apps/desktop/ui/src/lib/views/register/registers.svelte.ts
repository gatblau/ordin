// The registers of the person, as the screens talk about them (SM-RG-31, SM-RG-32, SM-RG-37, SM-RG-51): who uses
// one, in words, and a signal that a register or a workspace's choice of one has changed, on which every
// open architecture screen reads its registers again.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-31
import type { BackendHandle } from '../../backend/backend';
import { answers } from '../../backend/groups';
import { i18n, t } from '../../i18n/fluent';
import type { RegisterSummary } from '../../service-api/register.gen';
import type { BackendState } from '../../store/backend-state.svelte';

/** The longest name a register has. */
export const REGISTER_NAME_MAX = 80;
/** The choice of a register that is still to be made. */
export const NEW_REGISTER = 'new';

let changes = $state(0);
/** Counts the changes; read it in an effect to run again after each. */
export const registerChanges = (): number => changes;
/** A register was made, renamed or deleted, or a workspace chose its own. */
export const registersChanged = (): void => void (changes += 1);

export const listWords = (parts: string[]): string => new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(parts);
/** The workspaces by name; those that are archived or in the bin are only counted. */
export function workspaceWords(ids: readonly string[], workspaces: readonly { id: string; name: string }[]): string {
  const names = ids.flatMap((id) => workspaces.find((w) => w.id === id)?.name ?? []);
  const away = ids.length - names.length;
  return listWords(away === 0 ? names : [...names, t('register-workspaces-away', { count: away })]);
}

/** The choice of the register the team of the workspace uses. */
export const TEAM_REGISTER = 'team';
/** The name of the register the team of the workspace uses, while no register of this computer is shared there. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-68
export async function sharedHere(handle: BackendHandle, workspaceId: string, registers: readonly RegisterSummary[]): Promise<string | null> {
  const got = await handle.call('team_knowledge.status', { ws: workspaceId });
  const named = got.kind === 'ok' ? got.result.team_workspace?.register : null;
  if (named == null) return null;
  const label = `${named.place.repository} › ${named.place.folder}`;
  return registers.some((r) => r.shared === label) ? null : named.name;
}

/** The repository of a team workspace, where its architecture can be shared. */
export interface TeamPlace {
  repository: string;
  address: string;
  /** Ordin is connecting it by itself, so nothing is asked. */
  waits: boolean;
}
/** Where the architecture of a workspace can be shared; `null` when it is no team workspace, the person may
 * only read its repository, or the team shares an architecture there already. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-73
export async function teamPlaceOf(backend: BackendState, workspaceId: string): Promise<TeamPlace | null> {
  if (!answers(backend, 'team_knowledge.status') || !answers(backend, 'register.connect_folder')) return null;
  const got = await backend.handle.call('team_knowledge.status', { ws: workspaceId });
  if (got.kind !== 'ok') return null;
  const { binding, team_workspace: team } = got.result;
  if (team?.state !== 'team' || team.register != null || !binding?.host || !binding.repository || binding.access !== 'read_write') return null;
  return { repository: binding.repository, address: `https://${binding.host}/${binding.repository}`, waits: team.register_waits === true };
}
