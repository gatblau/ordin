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
    storage.data.set(KEYS.textSize, '115');
    const root = target();
    const size = new TextSize(new ViewPrefs(storage), root);
    expect(size.percent).toBe(115);
    expect(root.style.zoom).toBe('1.15');
    size.reset();
    expect(root.style.zoom).toBe('');
    expect(storage.data.get(KEYS.textSize)).toBe('100');
  });

  it('steps through 90, 100, 115, 130 and 150 and stops at the ends', () => {
    const size = new TextSize(new ViewPrefs(new MemoryStorage()), target());
    const seen: number[] = [];
    for (let i = 0; i < 5; i++) {
      size.larger();
      seen.push(size.percent);
    }
    expect(seen).toEqual([115, 130, 150, 150, 150]);
    expect(size.canGrow).toBe(false);
    for (let i = 0; i < 6; i++) size.smaller();
    expect(size.percent).toBe(90);
    expect(size.canShrink).toBe(false);
  });

  it('takes Ctrl or ⌘ with +, =, −, _ and 0, and leaves other keys and Alt alone', () => {
    const root = target();
    const size = new TextSize(new ViewPrefs(new MemoryStorage()), root);
    expect(size.key(key('+'))).toBe(true);
    expect(size.percent).toBe(115);
    expect(size.key(key('=', { metaKey: true }))).toBe(true);
    expect(size.percent).toBe(130);
    expect(root.style.zoom).toBe('1.3');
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
  const items = (host: HTMLElement) => [...host.querySelectorAll<HTMLButtonElement>('[role="menu"] [role="menuitem"]')];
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

  it('Larger text steps up and keeps the menu open; Default size resets and closes it', async () => {
    const { host, root } = draw();
    button(host).click();
    await Promise.resolve();
    flushSync();
    expect(items(host).map((b) => b.textContent)).toEqual(['Larger text', 'Smaller text', 'Default size']);
    expect(host.querySelector('[role="menu"]')?.getAttribute('aria-label')).toBe('Text size');
    items(host)[0]!.click();
    flushSync();
    expect(root.style.zoom).toBe('1.15');
    expect(plain(button(host).getAttribute('aria-label'))).toBe('Text size, 115%');
    expect(host.querySelector('[role="menu"]')).not.toBeNull();
    items(host)[2]!.click();
    flushSync();
    expect(root.style.zoom).toBe('');
    expect(host.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(button(host));
  });

  it('marks Larger text disabled at 150% and Escape closes the menu', async () => {
    const { host, size } = draw();
    size.set(150);
    button(host).click();
    await Promise.resolve();
    flushSync();
    expect(items(host)[0]!.getAttribute('aria-disabled')).toBe('true');
    expect(items(host)[1]!.getAttribute('aria-disabled')).toBe('false');
    items(host)[0]!.click();
    expect(size.percent).toBe(150);
    host.querySelector('[role="menu"]')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    flushSync();
    expect(host.querySelector('[role="menu"]')).toBeNull();
    expect(document.activeElement).toBe(button(host));
  });
});
