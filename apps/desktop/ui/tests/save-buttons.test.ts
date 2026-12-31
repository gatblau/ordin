// @vitest-environment happy-dom
// **Save** and **Cancel** as icons (ScreensModule.md SM-IB-1): their names, Enter, and what stands beside
// them while a save runs. That every screen draws them so is read from the source in `source-scan.test.ts`.
//
// spec: ordin-desktop/components/ScreensModule#SM-IB-1
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import SaveButtons from '../src/lib/views/SaveButtons.svelte';
import { settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);
let part: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (part !== null) void unmount(part);
  part = null;
  document.body.innerHTML = '';
});
function draw(props: { onsave: () => unknown; oncancel?: () => void; blocked?: boolean; main?: boolean }, inForm: boolean) {
  const target = document.createElement(inForm ? 'form' : 'div');
  document.body.appendChild(target);
  part = mount(SaveButtons, { target, props: { verb: 'Save', ...props } });
  flushSync();
  const [save, cancel] = Array.from(target.querySelectorAll('button'));
  return { target, save: save as HTMLButtonElement, cancel };
}

describe('Save and Cancel', () => {
  it('are a tick then a cross, each with its verb as name and tooltip', () => {
    const { target, save, cancel } = draw({ onsave: () => undefined, oncancel: () => undefined }, false);
    expect([save, cancel].map((b) => [b?.getAttribute('aria-label'), b?.title, b?.querySelector('use')?.getAttribute('href')])).toEqual([['Save', 'Save', '#i-check'], ['Cancel', 'Cancel', '#i-remove']]);
    expect(save.dataset.default).toBe('true');
    expect(target.textContent?.trim()).toBe('');
  });

  it.each([true, false])('saves once and says "Saving…" until it is done (in a form: %s)', async (inForm) => {
    let done: () => void = () => undefined;
    const onsave = vi.fn(() => new Promise<void>((resolve) => { done = resolve; }));
    const { target, save } = draw({ onsave }, inForm);
    save.click();
    save.click();
    await settle();
    flushSync();
    expect(onsave).toHaveBeenCalledTimes(1);
    expect(save.disabled).toBe(true);
    expect(target.querySelector('[role="status"]')?.textContent).toBe('Saving…');
    done();
    await settle();
    flushSync();
    expect(save.disabled).toBe(false);
    expect(target.querySelector('[role="status"]')?.textContent).toBe('');
  });

  it('Enter in a form saves, and nothing is saved while there is nothing to save', async () => {
    const onsave = vi.fn();
    const { target } = draw({ onsave }, true);
    const sent = new Event('submit', { cancelable: true });
    target.dispatchEvent(sent);
    expect(sent.defaultPrevented).toBe(true);
    expect(onsave).toHaveBeenCalledTimes(1);
    const blocked = vi.fn();
    draw({ onsave: blocked, blocked: true }, true).target.dispatchEvent(new Event('submit', { cancelable: true }));
    expect(blocked).not.toHaveBeenCalled();
  });
});
