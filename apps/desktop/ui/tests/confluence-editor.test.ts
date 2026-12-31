// @vitest-environment happy-dom
// The Confluence page editor (ScreensModule.md SM-CE-4, SM-CE-5): the toolbar and its keys as the Markdown
// editor's, locked parts drawn as their words and deletable but not changeable, links http(s) or mailto only,
// pasted HTML cleaned, and the value given out as storage format.
//
// spec: ordin-desktop/components/ScreensModule#SM-CE-4
// spec: ordin-desktop/components/ScreensModule#SM-CE-5
import type { Editor } from '@tiptap/core';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import ConfluenceEditor from '../src/lib/editor/ConfluenceEditor.svelte';
import { stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import { settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);
const t = (id: string, args?: Record<string, string | number>) => stripIsolates(rawT(id, args));

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const MACRO = '<ac:structured-macro ac:name="jira"><ac:parameter ac:name="key">RATE-1</ac:parameter></ac:structured-macro>';
const MENTION = '<ac:link><ri:user ri:account-id="abc" /></ac:link>';
const PAGE = `<h1 local-id="h1">Rates</h1>\n<p>Before ${MENTION} words.</p>\n${MACRO}\n<p>After.</p>`;

async function draw(value: string): Promise<{ target: HTMLElement; changes: string[]; editor: () => Editor }> {
  const changes: string[] = [];
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(ConfluenceEditor as never, { target, props: { value, label: 'Rates', onchange: (s: string) => changes.push(s) } as never });
  await settle();
  flushSync();
  const surface = (): HTMLElement => target.querySelector('.md-surface[contenteditable="true"]') as HTMLElement;
  return { target, changes, editor: () => (surface() as unknown as { editor: Editor }).editor };
}
const button = (target: HTMLElement, tool: string): HTMLButtonElement => target.querySelector(`[data-tool="${tool}"]`) as HTMLButtonElement;
const last = (changes: string[]): string => changes[changes.length - 1] ?? '';

describe('SM-CE-4 — the editor', () => {
  it('draws the toolbar of the Markdown editor: eleven named buttons in one tab stop', async () => {
    const { target } = await draw(PAGE);
    const toolbar = target.querySelector('[role="toolbar"]') as HTMLElement;
    expect(toolbar.getAttribute('aria-label')).toBe(rawT('editor-toolbar', { name: 'Rates' }));
    const tools = Array.from(target.querySelectorAll<HTMLButtonElement>('[data-tool]'));
    expect(tools.map((b) => b.dataset.tool)).toEqual(['heading', 'bold', 'italic', 'bullets', 'numbers', 'link', 'quote', 'table', 'undo', 'redo', 'shortcuts']);
    expect(tools.filter((b) => b.tabIndex === 0)).toHaveLength(1);
    tools[1]!.focus();
    toolbar.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
    flushSync();
    expect(document.activeElement).toBe(tools[2]);
  });

  it('draws a locked block and a locked inline piece as their words with editor-kept, and an empty piece by its name', async () => {
    const { target } = await draw(`${PAGE}\n<p>Smile <ac:emoticon ac:name="smile" /></p>`);
    const kept = Array.from(target.querySelectorAll<HTMLElement>('.md-surface .kept'));
    expect(kept.length).toBeGreaterThanOrEqual(3);
    for (const k of kept) {
      expect(k.getAttribute('title')).toBe(rawT('editor-kept'));
      expect(k.getAttribute('contenteditable')).toBe('false');
    }
    expect(kept.some((k) => k.textContent === 'RATE-1')).toBe(true);
    expect(kept.some((k) => stripIsolates(k.textContent ?? '') === t('editor-kept-piece', { name: 'emoticon' }))).toBe(true);
  });

  it('Happy path — changing a paragraph gives the page with every other part as its source text', async () => {
    const { editor, changes } = await draw(PAGE);
    const e = editor();
    let at = -1;
    e.state.doc.descendants((node, pos) => {
      if (at < 0 && node.isText && node.text === 'After.') at = pos;
    });
    e.chain().insertContentAt({ from: at, to: at + 'After.'.length }, 'Changed.').run();
    flushSync();
    expect(last(changes)).toBe(PAGE.replace('<p>After.</p>', '<p>Changed.</p>'));
  });

  it('Happy path — a mention stays as its slice when its paragraph is changed', async () => {
    const { editor, changes } = await draw(PAGE);
    const e = editor();
    let at = -1;
    e.state.doc.descendants((node, pos) => {
      if (at < 0 && node.isText && node.text === 'Before ') at = pos;
    });
    e.chain().insertContentAt(at, 'Now ').run();
    flushSync();
    expect(last(changes)).toContain(`<p>Now Before ${MENTION} words.</p>`);
    expect(last(changes)).toContain(MACRO);
  });

  it('Happy path — a locked block can be deleted and Undo brings it back; it is never changed', async () => {
    const { editor, changes, target } = await draw(PAGE);
    const e = editor();
    let at = -1;
    e.state.doc.forEach((node, pos) => {
      if (node.type.name === 'keptStorage') at = pos;
    });
    e.chain().setNodeSelection(at).deleteSelection().run();
    flushSync();
    expect(last(changes)).toBe(`<h1 local-id="h1">Rates</h1>\n<p>Before ${MENTION} words.</p>\n<p>After.</p>`);
    button(target, 'undo').click();
    flushSync();
    expect(last(changes)).toBe(PAGE);
  });

  it('Error path — the Link box refuses another scheme and makes no link', async () => {
    const { target, changes } = await draw(PAGE);
    button(target, 'link').click();
    await settle();
    flushSync();
    const input = target.querySelector('.md-link input') as HTMLInputElement;
    input.value = 'javascript:alert(1)';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    (Array.from(target.querySelectorAll<HTMLButtonElement>('.md-link button')).find((b) => b.getAttribute('aria-label') === rawT('editor-link-apply')) as HTMLButtonElement).click();
    flushSync();
    expect(target.querySelector('.md-link [role="alert"]')?.textContent).toBe(rawT('editor-link-invalid'));
    expect(changes.join('')).not.toContain('javascript:');
  });

  it('pasted HTML holds no locked-part marker, so nothing pasted becomes an ac: or ri: element', async () => {
    const { editor, changes } = await draw('<p>One</p>');
    const e = editor();
    const html = '<p>Pasted <span data-ordin-piece="0">x</span></p><div data-ordin-kept-storage="">y</div><script>alert(1)</script>';
    const cleaned = (e.view.someProp('transformPastedHTML', (f) => f(html, e.view)) as string | undefined) ?? html;
    expect(cleaned).not.toMatch(/data-ordin|<script/);
    e.chain().focus('end').insertContent(cleaned).run();
    flushSync();
    expect(last(changes)).not.toMatch(/<ac:|<ri:/);
  });
});
