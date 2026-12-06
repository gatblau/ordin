// @vitest-environment happy-dom
// The window's text size (ScreensModule.md SM-TS-1 to SM-TS-4).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import TextSizeMenu from '../src/lib/shell/TextSizeMenu.svelte';
import { TextSize, type ZoomTarget } from '../src/lib/shell/text-size.svelte';
import { Diagnostics } from '../src/lib/store/diagnostics.svelte';
import { KEYS, ViewPrefs, type StorageLike } from '../src/lib/store/view-prefs';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

class MemoryStorage implements StorageLike {
  data = new Map<string, string>();
  getItem(key: string) {
    return this.data.get(key) ?? null;
  }
  setItem(key: string, value: string) {
    this.data.set(key, value);
  }
}
const target = (): ZoomTarget => ({ style: { zoom: '' } });
const key = (k: string, mods: Partial<{ ctrlKey: boolean; metaKey: boolean; altKey: boolean }> = { ctrlKey: true }) => ({ key: k, ctrlKey: false, metaKey: false, altKey: false, ...mods });

let mounted: Record<string, unknown> | null = null;
afterEach(() => {
  if (mounted !== null) unmount(mounted);
  mounted = null;
  document.body.innerHTML = '';
});

describe('the text size view preference (SM-TS-3)', () => {
  it('defaults to 100 and keeps a step', () => {
    const storage = new MemoryStorage();
    const prefs = new ViewPrefs(storage);
    expect(prefs.textSize()).toBe(100);
    prefs.setTextSize(130);
    expect(storage.data.get(KEYS.textSize)).toBe('130');
    expect(new ViewPrefs(storage).textSize()).toBe(130);
  });

  // Scenario: Edge case — the withdrawn 115% (SM-TS-3)
  it('reads the withdrawn 115 as 120', () => {
    const storage = new MemoryStorage();
    storage.data.set(KEYS.textSize, '115');
    const diagnostics = new Diagnostics();
    const root = target();
    const size = new TextSize(new ViewPrefs(storage, diagnostics), root);
    expect(size.percent).toBe(120);
    expect(root.style.zoom).toBe('1.2');
    expect(diagnostics.entries.filter((e) => e.code === 'UI_STORAGE_UNAVAILABLE')).toHaveLength(0);
  });

  it('reads a value that is not a step as 100 and records UI_STORAGE_UNAVAILABLE once', () => {
    const storage = new MemoryStorage();
    storage.data.set(KEYS.textSize, '400');
    const diagnostics = new Diagnostics();
    const prefs = new ViewPrefs(storage, diagnostics);
    expect(prefs.textSize()).toBe(100);
    expect(prefs.textSize()).toBe(100);
    expect(diagnostics.entries.filter((e) => e.code === 'UI_STORAGE_UNAVAILABLE')).toHaveLength(1);
  });
});

describe('TextSize (SM-TS-2, SM-TS-4)', () => {
  it('applies the stored step when it is made, and removes the zoom at 100%', () => {
    const storage = new MemoryStorage();
    storage.data.set(KEYS.textSize, '110');
    const root = target();
    const size = new TextSize(new ViewPrefs(storage), root);
    expect(size.percent).toBe(110);
    expect(root.style.zoom).toBe('1.1');
    size.reset();
    expect(root.style.zoom).toBe('');
    expect(storage.data.get(KEYS.textSize)).toBe('100');
  });

  it('steps through 90, 100, 110, 120, 130 and 150 and stops at the ends', () => {
    const size = new TextSize(new ViewPrefs(new MemoryStorage()), target());
    const seen: number[] = [];
    for (let i = 0; i < 6; i++) {
      size.larger();
      seen.push(size.percent);
    }
    expect(seen).toEqual([110, 120, 130, 150, 150, 150]);
    expect(size.canGrow).toBe(false);
    for (let i = 0; i < 7; i++) size.smaller();
    expect(size.percent).toBe(90);
    expect(size.canShrink).toBe(false);
  });

  it('takes Ctrl or ⌘ with +, =, −, _ and 0, and leaves other keys and Alt alone', () => {
    const root = target();
    const size = new TextSize(new ViewPrefs(new MemoryStorage()), root);
    expect(size.key(key('+'))).toBe(true);
    expect(size.percent).toBe(110);
    expect(size.key(key('=', { metaKey: true }))).toBe(true);
    expect(size.percent).toBe(120);
    expect(root.style.zoom).toBe('1.2');
    expect(size.key(key('-'))).toBe(true);
    expect(size.key(key('_', { metaKey: true }))).toBe(true);
    expect(size.percent).toBe(100);
    expect(size.key(key('-'))).toBe(true);
    expect(size.percent).toBe(90);
    expect(size.key(key('0'))).toBe(true);
    expect(size.percent).toBe(100);
    expect(size.key(key('+', {}))).toBe(false);
    expect(size.key(key('+', { ctrlKey: true, altKey: true }))).toBe(false);
    expect(size.key(key('k'))).toBe(false);
    expect(size.percent).toBe(100);
  });
});

describe('the Text size button (SM-TS-1)', () => {
  function draw() {
    const root = target();
    const size = new TextSize(new ViewPrefs(new MemoryStorage()), root);
    const host = document.createElement('div');
    document.body.append(host);
    mounted = mount(TextSizeMenu, { target: host, props: { size } });
    flushSync();
    return { host, size, root };
  }
  const button = (host: HTMLElement) => host.querySelector('.rail-text-size') as HTMLButtonElement;
  const items = (host: HTMLElement) => [...host.querySelectorAll<HTMLButtonElement>('[role="menu"] [role^="menuitem"]')];
  const label = (b: HTMLElement) => plain(b.textContent).replace('✓', '');
  const plain = (s: string | null | undefined) => (s ?? '').replace(/[⁨⁩]/g, '');

  it('is an icon button named with the size in use, closed at first', () => {
    const { host } = draw();
    const b = button(host);
    expect(plain(b.getAttribute('aria-label'))).toBe('Text size, 100%');
    expect(plain(b.getAttribute('title'))).toBe('Text size, 100%');
    expect(b.getAttribute('aria-haspopup')).toBe('menu');
    expect(b.getAttribute('aria-expanded')).toBe('false');
    expect(b.querySelector('use')?.getAttribute('href')).toBe('#i-heading');
    expect(host.querySelector('[role="menu"]')).toBeNull();
  });

  // Scenario: Happy path — the menu makes the text larger (SM-TS-1, SM-TS-2)
  it('lists every size with the one in use checked; a size keeps the menu open; Default size resets and closes it', async () => {
    const { host, root } = draw();
    button(host).click();
    await Promise.resolve();
    flushSync();
    expect(items(host).map(label)).toEqual(['90%', '100%', '110%', '120%', '130%', '150%', 'Default size']);
    expect(items(host).slice(0, 6).every((b) => b.getAttribute('role') === 'menuitemradio')).toBe(true);
    expect(items(host)[1]!.getAttribute('aria-checked')).toBe('true');
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(document.activeElement).toBe(items(host)[1]);
    expect(host.querySelector('[role="menu"]')?.getAttribute('aria-label')).toBe('Text size');
    items(host)[3]!.click();
    flushSync();
    expect(root.style.zoom).toBe('1.2');
    expect(plain(button(host).getAttribute('aria-label'))).toBe('Text size, 120%');
    expect(items(host)[3]!.getAttribute('aria-checked')).toBe('true');
    expect(items(host)[1]!.getAttribute('aria-checked')).toBe('false');
    expect(host.querySelector('[role="menu"]')).not.toBeNull();
    items(host)[6]!.click();
    flushSync();
    expect(root.style.zoom).toBe('');
    expect(host.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(button(host));
  });

  it('Escape closes the menu and gives focus back', async () => {
    const { host, size } = draw();
    size.set(150);
    button(host).click();
    await Promise.resolve();
    flushSync();
    expect(items(host)[5]!.getAttribute('aria-checked')).toBe('true');
    host.querySelector('[role="menu"]')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    flushSync();
    expect(host.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(button(host));
  });
});
