// @vitest-environment happy-dom
// Links offered while typing `[[` in the knowledge page's editor (ADR-143, ScreensModule.md SM-KN-OB-4 to
// SM-KN-OB-7): the list, the text a choice writes, headings after `#`, Escape, an error, and an automated
// accessibility check with the list open.
//
// spec: ordin-desktop/components/ScreensModule#SM-KN-OB-4
// spec: ordin-desktop/components/ScreensModule#SM-KN-OB-5
// spec: ordin-desktop/components/ScreensModule#SM-KN-OB-6
// spec: ordin-desktop/components/ScreensModule#SM-KN-OB-7
import type { Editor } from '@tiptap/core';
import axe from 'axe-core';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import MarkdownEditor from '../src/lib/editor/MarkdownEditor.svelte';
import { linkText, openLink, type LinkSource } from '../src/lib/editor/link-typing';
import { getMarkdown } from '../src/lib/editor/setup';
import type { HeadingView, LinkTarget } from '../src/lib/service-api/types.gen';
import { settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

vi.mock('pele', () => import('./support/mermaid-double').then((m) => m.peleModule));
vi.mock('dompurify', () => import('./support/mermaid-double').then((m) => m.purifyModule));

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const RATES: LinkTarget = { page_id: 'p-rates', shown: 'Supplier rates', stem: 'Supplier rates', title: 'Supplier rates' };
const KESTREL: LinkTarget = { page_id: 'p-kestrel', shown: 'Supplier Kestrel', stem: 'Kestrel', title: 'Kestrel' };
const SUPPORT: LinkTarget = { page_id: 'p-support', shown: 'Customer support', stem: 'Customer support', title: 'Customer support' };
const HEADINGS: HeadingView[] = [
  { level: 1, text: 'Supplier rates' },
  { level: 2, text: 'Review cycle' },
  { level: 2, text: 'Exceptions' },
];

/** A fake of the two commands, recording each query. */
function source(over: Partial<{ targets: LinkTarget[] | null; headings: HeadingView[] | null }> = {}) {
  const asked: string[] = [];
  const headingsAsked: string[] = [];
  const s: LinkSource = {
    targets: (q) => {
      asked.push(q);
      return Promise.resolve(over.targets === undefined ? [KESTREL, RATES, SUPPORT] : over.targets);
    },
    headings: (id) => {
      headingsAsked.push(id);
      return Promise.resolve(over.headings === undefined ? HEADINGS : over.headings);
    },
  };
  return { s, asked, headingsAsked };
}

async function draw(links: LinkSource | undefined) {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(MarkdownEditor as never, { target, props: { value: '', label: 'Body', links } as never });
  await settle();
  flushSync();
  const surface = (): HTMLElement => target.querySelector('.md-surface[contenteditable="true"]') as HTMLElement;
  const editor = (): Editor => (surface() as unknown as { editor: Editor }).editor;
  const type = async (text: string): Promise<void> => {
    editor().commands.insertContent(text);
    for (let i = 0; i < 3; i++) {
      await settle();
      flushSync();
    }
  };
  const key = async (k: string): Promise<void> => {
    surface().dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));
    flushSync();
    for (let i = 0; i < 3; i++) {
      await settle();
      flushSync();
    }
  };
  /** The text as the person reads it; `markdown` is what is saved. */
  const text = (): string => editor().state.doc.textContent;
  const markdown = (): string => getMarkdown(editor()).trim();
  const rows = (): string[] => [...target.querySelectorAll('[role="option"]')].map((o) => (o.textContent ?? '').replace(/\s+/g, ' ').trim());
  return { target, surface, editor, type, key, text, markdown, rows };
}

describe('the open [[ and the text a choice writes', () => {
  it('finds the [[ before the caret, and none after ]] or a line break', () => {
    expect(openLink('See [[sup')).toEqual({ at: 4, query: 'sup' });
    expect(openLink('See [[Supplier rates]] and')).toBeNull();
    expect(openLink('[[a\nb')).toBeNull();
    expect(openLink('no link')).toBeNull();
  });
  it('writes [[stem]], [[stem|shown]] and [[stem#heading]]', () => {
    expect(linkText(RATES)).toBe('[[Supplier rates]]');
    expect(linkText(KESTREL)).toBe('[[Kestrel|Supplier Kestrel]]');
    expect(linkText(RATES, 'Review cycle')).toBe('[[Supplier rates#Review cycle]]');
    expect(linkText(KESTREL, 'Owners')).toBe('[[Kestrel#Owners|Supplier Kestrel]]');
  });
});

describe('SM-KN-OB links offered while typing', () => {
  it('Happy path — choosing a page writes the link, with the caret after it', async () => {
    const { s, asked } = source();
    const d = await draw(s);
    await d.type('[[sup');
    expect(asked.at(-1)).toBe('sup');
    expect(d.rows()).toEqual(['Supplier Kestrel Kestrel', 'Supplier rates', 'Customer support']);
    // The editor is the combobox while the list is open.
    expect(d.surface().getAttribute('role')).toBe('combobox');
    expect(d.surface().getAttribute('aria-expanded')).toBe('true');
    expect(d.surface().getAttribute('aria-activedescendant')).toBe(d.target.querySelector('[role="option"]')?.id);
    await d.key('ArrowDown');
    expect(d.target.querySelector('[aria-selected="true"]')?.textContent?.trim()).toBe('Supplier rates');
    await d.key('Enter');
    expect(d.text()).toBe('[[Supplier rates]]');
    expect(d.markdown()).toBe('[[Supplier rates]]');
    const ed = d.editor();
    expect(ed.state.selection.from).toBe(ed.state.doc.content.size - 1);
    expect(d.target.querySelector('[role="listbox"]')).toBeNull();
    expect(d.surface().getAttribute('role')).toBe('textbox');
  });

  it('Happy path — choosing an other name writes the shown text', async () => {
    const d = await draw(source().s);
    await d.type('[[sup');
    await d.key('Tab');
    expect(d.markdown()).toBe('[[Kestrel|Supplier Kestrel]]');
  });

  it('a pointer press on a row chooses it', async () => {
    const d = await draw(source().s);
    await d.type('[[sup');
    (d.target.querySelectorAll('[role="option"]')[2] as HTMLElement).dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true }));
    flushSync();
    expect(d.text()).toBe('[[Customer support]]');
  });

  it('Happy path — choosing a heading writes [[page#heading]], reading the headings once', async () => {
    const { s, headingsAsked } = source();
    const d = await draw(s);
    await d.type('[[Supplier rates#');
    expect(d.rows()).toEqual(['Supplier rates', 'Review cycle', 'Exceptions']);
    await d.type('rev');
    expect(d.rows()).toEqual(['Review cycle']);
    expect(headingsAsked).toEqual(['p-rates']);
    await d.key('Enter');
    expect(d.markdown()).toBe('[[Supplier rates#Review cycle]]');
  });

  it('a part before # that names no row shows No page with that name', async () => {
    const d = await draw(source().s);
    await d.type('[[Nowhere#a');
    expect(d.rows()).toEqual([]);
    expect(d.target.querySelector('.md-links-none')?.textContent).toBe('No page with that name');
  });

  it('Edge case — Escape keeps the typed text and closes the list', async () => {
    const d = await draw(source().s);
    await d.type('[[sup');
    await d.key('Escape');
    expect(d.target.querySelector('[role="listbox"]')).toBeNull();
    expect(d.text()).toBe('[[sup');
    await d.type('p');
    expect(d.target.querySelector('[role="listbox"]')).toBeNull();
  });

  it('typing ]] closes the list', async () => {
    const d = await draw(source().s);
    await d.type('[[sup');
    await d.type(']]');
    expect(d.target.querySelector('.md-links')).toBeNull();
  });

  it('the queries are sent at most once every 150 ms, and the last one is sent', async () => {
    const { s, asked } = source();
    const d = await draw(s);
    // Three keys inside 150 ms: one query at once, then the latest when the 150 ms are up.
    d.editor().commands.insertContent('[[s');
    d.editor().commands.insertContent('u');
    d.editor().commands.insertContent('p');
    expect(asked).toEqual(['s']);
    await new Promise((r) => setTimeout(r, 200));
    await settle();
    flushSync();
    expect(asked).toEqual(['s', 'sup']);
  });

  it('Error case — the command fails: no list is shown and the text stays', async () => {
    const d = await draw(source({ targets: null }).s);
    await d.type('[[sup');
    expect(d.target.querySelector('.md-links')).toBeNull();
    expect(d.text()).toBe('[[sup');
  });

  it('without the command (an older server) typing [[ works as before', async () => {
    const d = await draw(undefined);
    await d.type('[[sup');
    expect(d.target.querySelector('.md-links')).toBeNull();
    expect(d.surface().getAttribute('role')).toBe('textbox');
  });

  it('Accessibility — no violations with the list open with three rows', async () => {
    const d = await draw(source().s);
    await d.type('[[sup');
    expect(d.rows()).toHaveLength(3);
    const result = await axe.run(d.target, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html).join(' | ')}`)).toEqual([]);
  });
});
