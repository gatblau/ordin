// @vitest-environment happy-dom
// A draw.io diagram drawn by the bundled viewer page in a frame, with page tabs, the hand-off by
// message, and the line when it cannot be drawn (ScreensModule.md SM-DG-1 to SM-DG-8).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import PreviewPane from '../src/lib/blocks/PreviewPane.svelte';
import type { Preview } from '../src/lib/service-api/types.gen';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: { target: HTMLElement; part: ReturnType<typeof mount> } | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn.part);
  drawn?.target.remove();
  drawn = null;
  vi.useRealTimers();
});

const XML = '<mxfile><diagram name="Overview"/><diagram name="Detail"/></mxfile>';
const ONE: Preview = { kind: 'diagram', xml: XML, pages: ['Overview'] };
const TWO: Preview = { kind: 'diagram', xml: XML, pages: ['Overview', 'Detail'] };

interface Fake {
  sent: unknown[];
  win: { postMessage: (m: unknown) => void };
}

function draw(preview: Preview): HTMLElement {
  const target = document.createElement('div');
  document.body.append(target);
  const part = mount(PreviewPane, { target, props: { preview, label: 'flow.drawio', onDocumentPage: true } });
  drawn = { target, part };
  flushSync();
  return target;
}

/** Stands in for the viewer page: records what the pane sends, then fires the frame's load. */
function load(target: HTMLElement): Fake {
  const frame = target.querySelector('iframe') as HTMLIFrameElement;
  const fake: Fake = { sent: [], win: { postMessage: (m: unknown) => fake.sent.push(m) } };
  Object.defineProperty(frame, 'contentWindow', { value: fake.win, configurable: true });
  frame.dispatchEvent(new Event('load'));
  flushSync();
  return fake;
}

function answer(source: unknown, type: string): void {
  window.dispatchEvent(new MessageEvent('message', { data: { type }, source: source as Window }));
  flushSync();
}

const NOT_DRAWN = "This diagram can't be drawn here. It opens in its own app.";

describe('PreviewPane — draw.io diagrams', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-DG-4
  // spec: ordin-desktop/components/ScreensModule#SM-DG-5
  it('Happy path — a diagram is drawn in a frame (SM-DG-4, SM-DG-5)', () => {
    const target = draw(ONE);
    const frame = target.querySelector('iframe') as HTMLIFrameElement;
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts');
    expect(frame.getAttribute('src')).toBe('/drawio-viewer.html');
    const fake = load(target);
    expect(fake.sent).toHaveLength(1);
    expect(fake.sent[0]).toMatchObject({ type: 'ordin-diagram', xml: XML, page: 0 });
    expect(['light', 'dark']).toContain((fake.sent[0] as { theme: string }).theme);
    expect(target.querySelector('[role="tablist"]')).toBeNull();
    // The diagram's text is never in the pane's own document.
    expect(target.textContent).not.toContain('<mxfile');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DG-7
  it('Happy path — choosing a page sends it again without reloading (SM-DG-7)', () => {
    const target = draw(TWO);
    const fake = load(target);
    const frame = target.querySelector('iframe');
    const tabs = target.querySelectorAll('[role="tab"]');
    expect(Array.from(tabs).map((t) => t.textContent)).toEqual(['Overview', 'Detail']);
    expect(tabs[0]!.getAttribute('aria-selected')).toBe('true');
    (tabs[1] as HTMLButtonElement).click();
    flushSync();
    expect(fake.sent.at(-1)).toMatchObject({ type: 'ordin-diagram', page: 1 });
    expect(target.querySelector('iframe')).toBe(frame);
    expect(tabs[1]!.getAttribute('aria-selected')).toBe('true');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DG-7
  it('Edge case — the tabs work from the keyboard (SM-DG-7)', () => {
    const target = draw(TWO);
    const fake = load(target);
    const tabs = target.querySelectorAll('[role="tab"]');
    tabs[0]!.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    flushSync();
    tabs[1]!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    flushSync();
    expect(fake.sent.at(-1)).toMatchObject({ page: 1 });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DG-8
  it('Error case — the viewer cannot draw it (SM-DG-8)', () => {
    const target = draw(ONE);
    const fake = load(target);
    answer(fake.win, 'ordin-diagram-failed');
    expect(target.textContent).toContain(NOT_DRAWN);
    expect(target.querySelector('iframe')).toBeNull();
    expect(target.querySelector('pre')?.textContent).toBe(XML);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DG-8
  it('Error case — the viewer does not answer within 10 s (SM-DG-8)', () => {
    vi.useFakeTimers();
    const target = draw(ONE);
    load(target);
    vi.advanceTimersByTime(9_999);
    flushSync();
    expect(target.textContent).not.toContain(NOT_DRAWN);
    vi.advanceTimersByTime(1);
    flushSync();
    expect(target.textContent).toContain(NOT_DRAWN);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DG-8
  it('Happy path — a drawn answer stops the wait (SM-DG-8)', () => {
    vi.useFakeTimers();
    const target = draw(ONE);
    const fake = load(target);
    answer(fake.win, 'ordin-diagram-drawn');
    vi.advanceTimersByTime(20_000);
    flushSync();
    expect(target.textContent).not.toContain(NOT_DRAWN);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DG-5
  it('Edge case — a message from elsewhere is ignored (SM-DG-5)', () => {
    const target = draw(ONE);
    load(target);
    answer({}, 'ordin-diagram-failed');
    answer(window, 'ordin-diagram-failed');
    expect(target.textContent).not.toContain(NOT_DRAWN);
    expect(target.querySelector('iframe')).not.toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DG-8
  it('Edge case — Show the source (SM-DG-8)', () => {
    const target = draw(ONE);
    load(target);
    const button = target.querySelector('button') as HTMLButtonElement;
    expect(button.textContent).toContain('Show the source');
    button.click();
    flushSync();
    expect(target.querySelector('iframe')).toBeNull();
    expect(target.querySelector('pre')?.textContent).toBe(XML);
    expect(button.textContent).toContain('Show the page');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DG-2
  // spec: ordin-desktop/components/ScreensModule#SM-DG-3
  it('Edge case — the app policy frames only the viewer, and the viewer page has its own (SM-DG-2, SM-DG-3)', () => {
    const conf = JSON.parse(readFileSync(join(__dirname, '../../tauri.conf.json'), 'utf8')) as {
      app: { security: { csp: string } };
    };
    const csp = conf.app.security.csp;
    expect(csp).toContain("frame-src 'self'");
    expect(csp).not.toContain("frame-src 'none'");
    // SM-DG-1: the app's two origins, so the sandboxed viewer's scripts run in WebKit (OrdinDesktop.md, amended February 2026).
    expect(csp).toContain("script-src 'self' tauri://localhost http://tauri.localhost;");
    expect(csp).toContain("object-src 'none'");
    const page = readFileSync(join(__dirname, '../public/drawio-viewer.html'), 'utf8');
    expect(page).toContain(
      `content="default-src 'none'; script-src tauri://localhost http://tauri.localhost; style-src 'unsafe-inline'; img-src data: blob:; font-src data:"`,
    );
    const policy = /http-equiv="Content-Security-Policy"[^>]*content="([^"]*)"/i.exec(page)?.[1] ?? '';
    expect(policy).toContain("default-src 'none'");
    expect(policy).not.toMatch(/connect-src/);
  });
});
