// @vitest-environment happy-dom
// Zoom on Markdown documents and pages on the document page (ScreensModule.md SM-ZM-1 to SM-ZM-4).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import PreviewPane from '../src/lib/blocks/PreviewPane.svelte';
import type { Preview } from '../src/lib/service-api/types.gen';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const drawn: { target: HTMLElement; part: ReturnType<typeof mount> }[] = [];
afterEach(() => {
  for (const d of drawn.splice(0)) {
    void unmount(d.part);
    d.target.remove();
  }
});

function draw(preview: Preview, onDocumentPage = true): HTMLElement {
  const target = document.createElement('div');
  document.body.append(target);
  const part = mount(PreviewPane, { target, props: { preview, label: 'notes.md', onDocumentPage } });
  drawn.push({ target, part });
  flushSync();
  return target;
}

// The catalogue isolates placeables with FSI/PDI marks; the person sees the digits only.
const shown = (el: HTMLElement): string => (el.textContent ?? '').replace(/[\u2068\u2069]/g, '');
const button = (target: HTMLElement, name: string): HTMLButtonElement =>
  target.querySelector(`button[aria-label="${name}"]`) as HTMLButtonElement;
const press = (b: HTMLButtonElement): void => {
  b.click();
  flushSync();
};

const MARKDOWN: Preview = { kind: 'text', text: '# Rates\n\nUp in Q3.', markdown: true, truncated: false };
const PAGE: Preview = { kind: 'page', html: '<h1>Rates</h1>', source: '<h1>Rates</h1>', truncated: false };

describe('PreviewPane — zoom', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-ZM-1
  // spec: ordin-desktop/components/ScreensModule#SM-ZM-2
  it('Happy path — a Markdown document zooms in (SM-ZM-1, SM-ZM-2)', () => {
    const target = draw(MARKDOWN);
    expect(shown(target)).toContain('100%');
    press(button(target, 'Zoom in'));
    expect(shown(target)).toContain('125%');
    const body = target.querySelector('.zoom-body') as HTMLElement;
    expect(body.style.getPropertyValue('zoom')).toBe('1.25');
    expect(body.textContent).toContain('Rates');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ZM-2
  it('Happy path — a page zooms in its frame (SM-ZM-2)', () => {
    const target = draw(PAGE);
    expect(target.querySelector('iframe')?.getAttribute('srcdoc')).toContain('html{zoom:1}');
    press(button(target, 'Zoom in'));
    const doc = target.querySelector('iframe')?.getAttribute('srcdoc') ?? '';
    expect(doc).toContain('html{zoom:1.25}');
    expect(doc.indexOf('Content-Security-Policy')).toBeLessThan(doc.indexOf('html{zoom'));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ZM-1
  it('Edge case — the limits (SM-ZM-1)', () => {
    const target = draw(MARKDOWN);
    press(button(target, 'Zoom out'));
    press(button(target, 'Zoom out'));
    expect(shown(target)).toContain('50%');
    expect(button(target, 'Zoom out').disabled).toBe(true);
    for (let i = 0; i < 6; i++) press(button(target, 'Zoom in'));
    expect(shown(target)).toContain('300%');
    expect(button(target, 'Zoom in').disabled).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ZM-1
  it('Edge case — no zoom while the source is shown (SM-ZM-1)', () => {
    const target = draw(PAGE);
    press(target.querySelector('button.link') as HTMLButtonElement);
    expect(button(target, 'Zoom in')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ZM-3
  it('Edge case — not remembered (SM-ZM-3)', () => {
    const target = draw(MARKDOWN);
    press(button(target, 'Zoom in'));
    expect(shown(target)).toContain('125%');
    const again = draw({ ...MARKDOWN, text: '# Other' });
    expect(shown(again)).toContain('100%');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ZM-1
  it('Edge case — no zoom outside the document page (SM-ZM-1)', () => {
    const target = draw(MARKDOWN, false);
    expect(button(target, 'Zoom in')).toBeNull();
    expect(target.querySelector('iframe')).toBeNull();
    const page = draw(PAGE, false);
    expect(page.querySelector('iframe')?.getAttribute('srcdoc')).not.toContain('zoom');
  });
});
