// @vitest-environment happy-dom
// The side rail's Language button (SM-RAIL-2, amended February 2026; user decision).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import LanguageMenu from '../src/lib/shell/LanguageMenu.svelte';
import { ok, R1_GROUPS, settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';
import { loaded } from './settings-support';

beforeAll(loadWindowCatalogue);

let mounted: Record<string, unknown> | null = null;
afterEach(() => {
  if (mounted !== null) unmount(mounted);
  mounted = null;
  document.body.innerHTML = '';
});

const offered = (locale: string, native_name: string) => ({ locale, native_name, direction: 'ltr' });

async function draw() {
  const t = await loaded(R1_GROUPS, (tr) => {
    tr.on('localisation.get_settings', ok({ active: { locale: 'en-GB', source: 'person', direction: 'ltr', fallback_chain: ['en-GB'] }, following_operating_system: false, offered: [offered('en-GB', 'English (UK)'), offered('es-ES', 'Español')] }));
    tr.on('localisation.list_languages', ok({ areas: [], languages: [] }));
    tr.on('localisation.set_locale', ok({ locale: 'es-ES', source: 'person', direction: 'ltr', fallback_chain: ['es-ES', 'en-GB'] }));
  });
  const onsettings = vi.fn();
  const target = document.createElement('div');
  document.body.append(target);
  mounted = mount(LanguageMenu, { target, props: { handle: t.handle, onsettings } });
  flushSync();
  return { t, target, onsettings };
}

const open = async (target: HTMLElement) => {
  (target.querySelector('.rail-language') as HTMLButtonElement).click();
  await settle();
  flushSync();
};

describe('the Language button (SM-RAIL-2)', () => {
  it('is an icon button named Language, closed at first', async () => {
    const { target } = await draw();
    const button = target.querySelector('.rail-language') as HTMLButtonElement;
    expect(button.getAttribute('aria-label')).toBe('Language');
    expect(button.getAttribute('title')).toBe('Language');
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(button.querySelector('use')?.getAttribute('href')).toBe('#i-globe');
    expect(target.querySelector('[role="menu"]')).toBeNull();
  });

  it('opens a menu of the offered languages with the one in use checked; choosing one sends set_locale', async () => {
    const { t, target } = await draw();
    await open(target);
    const items = [...target.querySelectorAll<HTMLButtonElement>('[role="menu"] [role^="menuitem"]')];
    expect(items.map((b) => b.textContent?.replace(/[⁨⁩]/g, ''))).toEqual(['Same as this computer', 'English (UK) — en-GB', 'Español — es-ES', 'Language settings…']);
    expect(items[1]?.getAttribute('aria-checked')).toBe('true');
    items[2]?.click();
    await settle();
    flushSync();
    expect(t.transport.sentOf('localisation.set_locale').map((e) => e.input)).toEqual([{ locale: 'es-ES' }]);
    expect(target.querySelector('[role="menu"]')).toBeNull();
  });

  it('Language settings… opens Settings; Escape closes the menu and gives focus back', async () => {
    const { target, onsettings } = await draw();
    await open(target);
    const menu = target.querySelector('[role="menu"]') as HTMLElement;
    menu.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    flushSync();
    expect(target.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(target.querySelector('.rail-language'));
    await open(target);
    [...target.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')].at(-1)?.click();
    flushSync();
    expect(onsettings).toHaveBeenCalledOnce();
  });
});
