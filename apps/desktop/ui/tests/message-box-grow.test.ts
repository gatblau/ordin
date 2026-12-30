// @vitest-environment happy-dom
// The message box grows with its text and shrinks back after sending (SM-MB-1).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import MessageBox, { MESSAGE_MAX_CHARS, maxBoxHeight } from '../src/lib/shell/MessageBox.svelte';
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

describe('A message that is too long (SM-MB-2)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MB-2
  it('Error path — nothing is cut, the count is shown and Send is off until it is shortened', async () => {
    const pane = document.createElement('div');
    document.body.appendChild(pane);
    const sent: string[] = [];
    drawn = mount(MessageBox as never, { target: pane, props: { onsend: async (x: string) => (sent.push(x), true) } as never });
    await flush();
    const box = pane.querySelector('textarea') as HTMLTextAreaElement;
    const button = pane.querySelector('button') as HTMLButtonElement;
    const type = async (value: string): Promise<void> => {
      box.value = value;
      box.dispatchEvent(new Event('input', { bubbles: true }));
      await flush();
    };
    const send = async (): Promise<void> => {
      box.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, bubbles: true }));
      await flush();
    };
    await type('x'.repeat(MESSAGE_MAX_CHARS + 616));
    expect(box.hasAttribute('maxlength')).toBe(false);
    expect(box.value).toHaveLength(17_000);
    expect((pane.querySelector('[role=status]')?.textContent ?? '').replace(/[\u2068\u2069]/g, '')).toBe('This message has 17,000 characters. The most is 16,384. Shorten it, or send it in parts.');
    expect(box.getAttribute('aria-invalid')).toBe('true');
    expect(button.disabled).toBe(true);
    await send();
    expect(sent).toEqual([]);
    // Characters are counted as the service counts them: an emoji is one.
    await type('😀'.repeat(MESSAGE_MAX_CHARS));
    expect(pane.querySelector('[role=status]')).toBeNull();
    expect(button.disabled).toBe(false);
    await send();
    expect(sent).toHaveLength(1);
  });
});
