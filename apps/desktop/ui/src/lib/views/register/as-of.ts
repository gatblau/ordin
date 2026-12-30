// How current this computer's copy of the shared register is, for the header of every widget of the screen
// (SM-RG-64). The screen reads it once with the status; the widgets below it only show it.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-64
import { getContext, setContext } from 'svelte';

import { i18n, stripIsolates, t } from '../../i18n/fluent';

const KEY = Symbol('register-as-of');
type AsOf = () => string | null;
export const provideSharedAsOf = (asOf: AsOf): void => void setContext(KEY, asOf);
export const sharedAsOf = (): AsOf => getContext<AsOf | undefined>(KEY) ?? (() => null);

/** A moment as "28 December, 14:05", with the year when it is not this one. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-64
export function momentWords(at: string, now = new Date()): string {
  const on = new Date(at);
  if (Number.isNaN(on.getTime())) return at;
  const words = (options: Intl.DateTimeFormatOptions): string => new Intl.DateTimeFormat(i18n.locale, options).format(on);
  const day = words({ day: 'numeric', month: 'long', ...(on.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) });
  return stripIsolates(t('register-moment', { day, time: words({ hour: '2-digit', minute: '2-digit' }) }));
}
