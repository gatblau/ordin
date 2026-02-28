// @vitest-environment happy-dom
// An HTML file drawn as a page in a sandboxed frame, with Show the source / Show the page
// (ScreensModule.md SM-HP-1 to SM-HP-3).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import PreviewPane from '../src/lib/blocks/PreviewPane.svelte';
import type { Preview } from '../src/lib/service-api/types.gen';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: { target: HTMLElement; part: ReturnType<typeof mount> } | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn.part);
  drawn?.target.remove();
  drawn = null;
});

function draw(preview: Preview): HTMLElement {
  const target = document.createElement('div');
  document.body.append(target);
  const part = mount(PreviewPane, { target, props: { preview, label: 'page.html', onDocumentPage: true } });
  drawn = { target, part };
  flushSync();
  return target;
}

const PAGE: Preview = { kind: 'page', html: '<h1>Rates</h1><p>Up in Q3.</p>', source: '<h1>Rates</h1><script>x()</script>', truncated: false };

describe('PreviewPane — HTML pages', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-HP-1
  it('Happy path — a page is drawn in a frame without scripts (SM-HP-1)', () => {
    const target = draw(PAGE);
    const frames = target.querySelectorAll('iframe');
    expect(frames).toHaveLength(1);
    const frame = frames[0]!;
    expect(frame.getAttribute('sandbox')).toBe('');
    const doc = frame.getAttribute('srcdoc') ?? '';
    expect(doc).toContain(`<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'">`);
    expect(doc.indexOf('Content-Security-Policy')).toBeLessThan(doc.indexOf('<h1>Rates</h1>'));
    expect(doc).toContain('<h1>Rates</h1><p>Up in Q3.</p>');
    // The page's elements are never in the pane's own document.
    expect(target.querySelector('h1')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-HP-2
  it('Happy path — Show the source, then Show the page (SM-HP-2)', () => {
    const target = draw(PAGE);
    const button = target.querySelector('button') as HTMLButtonElement;
    expect(button.textContent).toContain('Show the source');
    button.click();
    flushSync();
    expect(target.querySelector('iframe')).toBeNull();
    expect(target.querySelector('pre')?.textContent).toBe('<h1>Rates</h1><script>x()</script>');
    expect(target.querySelector('script')).toBeNull();
    expect(button.textContent).toContain('Show the page');
    button.click();
    flushSync();
    expect(target.querySelector('iframe')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-HP-3
  it('Edge case — an older backend answers text: the source, and no switch (SM-HP-3)', () => {
    const target = draw({ kind: 'text', text: '<h1>Rates</h1>', markdown: false, truncated: false });
    expect(target.querySelector('pre')?.textContent).toBe('<h1>Rates</h1>');
    expect(target.querySelector('iframe')).toBeNull();
    expect(target.querySelector('button')).toBeNull();
  });
});
