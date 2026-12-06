// @vitest-environment happy-dom
// Focus on this screen (ScreensModule.md SM-WL-4; G-WL-2 closed by the user's decision of 2026-12-06: `i-expand`).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import App from '../src/App.svelte';
import { startApp } from '../src/lib/app/bootstrap';
import { FocusScreen } from '../src/lib/shell/focus-screen.svelte';
import '../src/lib/shell/load-registrations';
import { KEYS, ViewPrefs, type StorageLike } from '../src/lib/store/view-prefs';
import { FakeTransport, ok, settle } from './support/fake-backend';

let drawn: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const d of drawn) void unmount(d);
  drawn = [];
  document.body.innerHTML = '';
});

const store = (): { data: Map<string, string>; storage: StorageLike } => {
  const data = new Map<string, string>();
  return { data, storage: { getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v) } };
};
const flush = async (): Promise<void> => {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
};
async function window_(storage: StorageLike) {
  Object.defineProperty(window, 'innerWidth', { value: 1400, configurable: true });
  const transport = new FakeTransport();
  transport.on('setup.update_offer', ok({ offer: null })).on('setup.whats_new', ok({ whats_new: null }));
  const app = await startApp(transport, { document: null, storage });
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn.push(mount(App, { target, props: { app } }));
  await flush();
  return { app, target };
}
const button = (target: HTMLElement): HTMLButtonElement => target.querySelector<HTMLButtonElement>('#focus-screen-toggle')!;
const expanded = (target: HTMLElement, which: 'rail' | 'conversation'): string | null =>
  target.querySelector(`#pane-toggle-${which}`)!.getAttribute('aria-expanded');

describe('SM-WL-4 — Focus on this screen', () => {
  it('the button sits at the end of the screen tabs row with the expand icon and its words', async () => {
    const { target } = await window_(store().storage);
    const b = button(target);
    expect(b.closest('.screen-tabs-row')).not.toBeNull();
    expect(b.querySelector('use')?.getAttribute('href')).toBe('#i-expand');
    expect(b.getAttribute('aria-label')).toBe('Focus on this screen');
    expect(b.getAttribute('title')).toBe('Focus on this screen');
    expect(b.getAttribute('aria-pressed')).toBe('false');
  });

  // Smoke test 2026-12-06: the button was drawn at a plain button's 36 px. It takes the pane toggles' size
  // class, as the other icon buttons of the panes' top rows do.
  it('the button is the same size class as the pane toggles beside the panes', async () => {
    const { target } = await window_(store().storage);
    const b = button(target);
    expect(b.classList.contains('pane-toggle')).toBe(true);
    expect(b.querySelector('.icon')?.getAttribute('class')).toBe(
      target.querySelector('#pane-toggle-rail .icon')?.getAttribute('class'),
    );
  });

  it('Happy path — focus and back', async () => {
    const { storage, data } = store();
    const { target } = await window_(storage);
    button(target).click();
    await flush();
    expect(button(target).getAttribute('aria-pressed')).toBe('true');
    expect(expanded(target, 'rail')).toBe('false');
    expect(expanded(target, 'conversation')).toBe('false');
    expect(JSON.parse(data.get(KEYS.focus)!)).toEqual({ on: true, restore: { rail: false, conversation: false } });
    button(target).click();
    await flush();
    expect(expanded(target, 'rail')).toBe('true');
    expect(expanded(target, 'conversation')).toBe('true');
    expect(JSON.parse(data.get(KEYS.focus)!)).toEqual({ on: false });
  });

  it("a strip's Show button restores both panes exactly", async () => {
    const { storage } = store();
    new ViewPrefs(storage).setCollapsed({ rail: true, conversation: false });
    const { target } = await window_(storage);
    button(target).click();
    await flush();
    target.querySelector<HTMLButtonElement>('#pane-toggle-conversation')!.click();
    await flush();
    expect(expanded(target, 'rail')).toBe('false');
    expect(expanded(target, 'conversation')).toBe('true');
    expect(button(target).getAttribute('aria-pressed')).toBe('false');
  });

  it('pressing it while the agent layout is on leaves the agent layout', async () => {
    const { storage, data } = store();
    new ViewPrefs(storage).setAgentWork({ restore: { rail: false, conversation: false } });
    const { target } = await window_(storage);
    button(target).click();
    await flush();
    expect(JSON.parse(data.get(KEYS.agentWork)!)).toEqual({ on: false });
    expect(expanded(target, 'conversation')).toBe('false');
  });

  it('is remembered across a restart', async () => {
    const { storage } = store();
    new ViewPrefs(storage).setFocus({ restore: { rail: false, conversation: false } });
    new ViewPrefs(storage).setCollapsed({ rail: true, conversation: true });
    const { target } = await window_(storage);
    expect(button(target).getAttribute('aria-pressed')).toBe('true');
  });

  it('Edge — in a narrow window only the side panel folds', () => {
    const model = new FocusScreen(new ViewPrefs(store().storage), 0);
    expect(model.enter({ rail: false, conversation: false }, true, 0)).toEqual({ rail: true, conversation: false });
    expect(model.leave()).toEqual({ rail: false, conversation: false });
    expect(model.leave()).toBeNull();
  });

  it('Edge — something waits while focused: arrivals are counted, nothing while off', () => {
    const model = new FocusScreen(new ViewPrefs(store().storage), 2);
    expect(model.waiting(3)).toBe(0);
    model.enter({ rail: false, conversation: false }, false, 2);
    expect(model.waiting(2)).toBe(0);
    expect(model.waiting(3)).toBe(1);
    expect(model.waiting(4)).toBe(2);
    expect(model.waiting(1)).toBe(0);
  });

  it('an unreadable stored value reads as off', () => {
    const { storage, data } = store();
    data.set(KEYS.focus, '{"on":true}');
    expect(new ViewPrefs(storage).focus()).toBeNull();
  });
});
