// The registers of the person, as the screens talk about them (SM-RG-31 to SM-RG-33, SM-RG-37): who uses
// one, in words, and a signal that a register or a workspace's choice of them has changed, on which every
// open architecture screen reads its registers again.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-31
import { i18n, t } from '../../i18n/fluent';

/** The longest name a register has. */
export const REGISTER_NAME_MAX = 80;
/** The most registers a workspace shows beside its main one. */
export const REGISTERS_SHOWN_MAX = 4;

let changes = $state(0);
/** Counts the changes; read it in an effect to run again after each. */
export const registerChanges = (): number => changes;
/** A register was made, renamed or deleted, or a workspace chose its registers. */
export const registersChanged = (): void => void (changes += 1);

export const listWords = (parts: string[]): string => new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(parts);
/** The workspaces by name; those that are archived or in the bin are only counted. */
export function workspaceWords(ids: readonly string[], workspaces: readonly { id: string; name: string }[]): string {
  const names = ids.flatMap((id) => workspaces.find((w) => w.id === id)?.name ?? []);
  const away = ids.length - names.length;
  return listWords(away === 0 ? names : [...names, t('register-workspaces-away', { count: away })]);
}
