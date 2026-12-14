// @vitest-environment happy-dom
// The message box grows with its text and shrinks back after sending (SM-MB-1).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import MessageBox, { maxBoxHeight } from '../src/lib/shell/MessageBox.svelte';
import { settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

async function flush(): Promise<void> {
  for (let i = 0; i < 3; i++) {
    await settle();
    flushSync();
  }
}

describe('The message box grows with its text (SM-MB-1)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MB-1
  it('Happy path — the tallest is 12 lines or 40% of the pane, whichever is smaller', () => {
    expect(maxBoxHeight(20, 20, 1000)).toBe(260);
    expect(maxBoxHeight(20, 20, 500)).toBe(200);
    expect(maxBoxHeight(20, 20, 0)).toBe(260);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MB-1
  it('Happy path — typing grows the box, past the limit it scrolls, and sending shrinks it back', async () => {
    const pane = document.createElement('div');
    Object.defineProperty(pane, 'clientHeight', { configurable: true, get: () => 1000 });
    document.body.appendChild(pane);
    drawn = mount(MessageBox as never, { target: pane, props: { onsend: async () => true } as never });
    await flush();
    const box = pane.querySelector('textarea') as HTMLTextAreaElement;
    box.style.lineHeight = '20px';
    box.style.padding = '10px 12px';
    Object.defineProperty(box, 'scrollHeight', { configurable: true, get: () => 20 * Math.max(1, box.value.split('\n').length) + 20 });
    expect(box.getAttribute('rows')).toBe('1');
    // Enter alone adds a line; it never sends.
    box.value = 'one\ntwo\nthree';
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    expect(box.style.height).toBe('80px');
    expect(box.style.overflowY).toBe('hidden');
    box.value = Array.from({ length: 30 }, (_, i) => `line ${i}`).join('\n');
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    expect(box.style.height).toBe('260px');
    expect(box.style.overflowY).toBe('auto');
    box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, bubbles: true }));
    await flush();
    expect(box.value).toBe('');
    expect(box.style.height).toBe('40px');
  });
});
