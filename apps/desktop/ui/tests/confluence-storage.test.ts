// @vitest-environment happy-dom
// A linked Confluence page read into the editor and written back in storage format (ScreensModule.md SM-CE-2,
// SM-CE-3, SM-CE-5), over the corpus of plan 12 Phase 1 and the Gherkin rows of SM-CE at module level.
//
// spec: ordin-desktop/components/ScreensModule#SM-CE-2
// spec: ordin-desktop/components/ScreensModule#SM-CE-3
// spec: ordin-desktop/components/ScreensModule#SM-CE-5
import type { JSONContent } from '@tiptap/core';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import { exact, joinStorage, keptReading, loadStorage, splitStorage, wellFormed, writeStorage } from '../src/lib/editor/confluence-storage';

const DIR = join(__dirname, 'fixtures', 'confluence-storage');
const PAGES = readdirSync(DIR)
  .filter((f) => f.endsWith('.xhtml'))
  .sort()
  .map((f) => ({ name: f, text: readFileSync(join(DIR, f), 'utf8') }));
const LABELS = { kept: 'kept', piece: (n: string) => `Confluence ${n}` };

const load = (source: string) => loadStorage(source, LABELS);
const blocks = (doc: JSONContent): JSONContent[] => doc.content ?? [];
/** The doc with the words of the first text node in block `n` replaced. */
function changeWords(doc: JSONContent, n: number, words: string): JSONContent {
  const copy = structuredClone(doc);
  const walk = (node: JSONContent): boolean => {
    for (const child of node.content ?? []) {
      if (child.type === 'text') {
        child.text = words;
        return true;
      }
      if (walk(child)) return true;
    }
    return false;
  };
  const block = blocks(copy)[n];
  if (block === undefined || !walk(block)) throw new Error(`block ${n} has no text`);
  return copy;
}

describe('SM-CE-2 — parts', () => {
  it.each(PAGES.map((p) => [p.name, p.text]))('%s: the parts joined are the page', (_n, text) => {
    expect(joinStorage(splitStorage(text))).toBe(text);
  });

  it('a mention, an emoticon or a page link inside a paragraph leaves the paragraph editable', () => {
    for (const name of ['16-emoticons.xhtml', '17-mentions.xhtml', '10-page-link.xhtml', '29-attachment-link.xhtml']) {
      const page = PAGES.find((p) => p.name === name)!;
      expect(splitStorage(page.text).map((p) => p.kind), name).toContain('editable');
    }
  });

  it('macros, layouts and task lists at the top are locked blocks', () => {
    for (const name of ['11-code-macro.xhtml', '15-layout.xhtml', '13-task-list.xhtml', '12-panels.xhtml']) {
      const page = PAGES.find((p) => p.name === name)!;
      expect(splitStorage(page.text).some((p) => p.kind === 'kept' && p.raw.startsWith('<ac:')), name).toBe(true);
    }
  });

  it('a closing tag that closes nothing, or an element left open, does not split', () => {
    expect(() => splitStorage('<p>one</p></p>')).toThrow();
    expect(() => splitStorage('<p><strong>one</p>')).toThrow();
    expect(() => splitStorage('<p>one')).toThrow();
  });

  it('a locked part with no words is named by its element without prefix', () => {
    expect(keptReading('<ac:emoticon ac:name="tick" />')).toEqual({ name: 'emoticon' });
    expect(keptReading('<ac:link><ac:plain-text-link-body><![CDATA[the list]]></ac:plain-text-link-body></ac:link>')).toEqual({ words: 'the list' });
  });
});

describe('SM-CE-3 — the exactness check', () => {
  it.each(PAGES.map((p) => [p.name, p.text]))('%s: read and written back with no change is the page', (_n, text) => {
    expect(exact(text)).toBe(true);
  });

  it('a page that does not split is not exact', () => {
    expect(exact('<p>one')).toBe(false);
  });
});

describe('SM-CE-5 — writing the page back', () => {
  it('Happy path — one paragraph changed, the rest written back as it was', () => {
    const source = '<h1 local-id="a1">Rates</h1><p>Old line.</p><p><ac:structured-macro ac:name="status"><ac:parameter ac:name="title">AGREED</ac:parameter></ac:structured-macro></p>';
    const { content, context } = load(source);
    const out = writeStorage(changeWords(content, 1, 'Kestrel Freight: 1,100 GBP.'), context);
    expect(out).toBe('<h1 local-id="a1">Rates</h1><p>Kestrel Freight: 1,100 GBP.</p><p><ac:structured-macro ac:name="status"><ac:parameter ac:name="title">AGREED</ac:parameter></ac:structured-macro></p>');
  });

  it.each(PAGES.map((p) => [p.name, p.text]))('%s: an edit changes only its own block, and the page stays well formed', (_n, text) => {
    const { content, context } = load(text);
    const n = blocks(content).findIndex((b) => b.type !== 'keptStorage' && JSON.stringify(b).includes('"type":"text"'));
    if (n < 0) return;
    const out = writeStorage(changeWords(content, n, 'Changed words'), context);
    expect(wellFormed(out)).toBe(true);
    expect(out).toContain('Changed words');
    // Every other part is in the result as its own slice.
    const parts = splitStorage(text).filter((p) => p.kind !== 'space');
    const changed = parts.filter((p) => !out.includes(p.raw));
    expect(changed.length, `${changed.map((p) => p.raw).join('\n')}`).toBeLessThanOrEqual(1);
  });

  it('Happy path — a mention stays inside an edited paragraph as its slice', () => {
    const mention = '<ac:link><ri:user ri:account-id="5b10a2844c20165700ede21g" /></ac:link>';
    const { content, context } = load(`<p local-id="p1">Owner: ${mention}, today.</p>`);
    const out = writeStorage(changeWords(content, 0, 'Owner now: '), context);
    expect(out).toBe(`<p local-id="p1">Owner now: ${mention}, today.</p>`);
  });

  it('Happy path — a locked block deleted is not written; the paragraphs are', () => {
    const jira = '<ac:structured-macro ac:name="jira"><ac:parameter ac:name="key">PROC-123</ac:parameter></ac:structured-macro>';
    const { content, context } = load(`<p>Before.</p>${jira}<p>After.</p>`);
    const without = { ...content, content: blocks(content).filter((b) => b.type !== 'keptStorage') };
    expect(writeStorage(without, context)).toBe('<p>Before.</p><p>After.</p>');
  });

  it('a block split in two keeps its page id on the first half only', () => {
    const { content, context } = load('<p local-id="p1">One two</p>');
    const [first] = blocks(content);
    const second: JSONContent = { ...structuredClone(first!), content: [{ type: 'text', text: 'two' }] };
    const doc = { ...content, content: [changeWords(content, 0, 'One')!.content![0]!, second] };
    expect(writeStorage(doc, context)).toBe('<p local-id="p1">One</p><p>two</p>');
  });

  it('changed blocks follow storage format: pre without code, list items without p, tables without editor widths, characters for entities', () => {
    const source = '<pre>a &lt; b</pre><ul><li>One</li></ul><table data-layout="default"><colgroup><col style="width: 340.0px;" /></colgroup><tbody><tr><td><p>x</p></td></tr></tbody></table><p>Caf&eacute;</p>';
    const { content, context } = load(source);
    let doc = content;
    for (let n = 0; n < blocks(doc).length; n += 1) {
      const text = JSON.stringify(blocks(doc)[n]).match(/"text":"([^"]*)"/)?.[1] ?? '';
      doc = changeWords(doc, n, `${text}!`);
    }
    expect(writeStorage(doc, context)).toBe(
      '<pre>a &lt; b!</pre><ul><li>One!</li></ul><table data-layout="default"><colgroup><col style="width: 340.0px;" /></colgroup><tbody><tr><td><p>x!</p></td></tr></tbody></table><p>Café!</p>',
    );
  });

  it('a list item the person adds is written without a p', () => {
    const { content, context } = load('<ul><li>One</li></ul>');
    const doc = structuredClone(content);
    blocks(doc)[0]!.content!.push({ type: 'listItem', content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Two' }] }] });
    expect(writeStorage(doc, context)).toBe('<ul><li>One</li><li>Two</li></ul>');
  });

  it('a page emptied by the person is written as nothing', () => {
    const { context } = load('<p>One</p>');
    expect(writeStorage({ type: 'doc', content: [{ type: 'paragraph' }] }, context)).toBe('');
  });

  it('text the person types with markup characters is written as entities', () => {
    const { content, context } = load('<p>x</p>');
    expect(writeStorage(changeWords(content, 0, '<script> & "q"'), context)).toBe('<p>&lt;script&gt; &amp; "q"</p>');
  });

  it('wellFormed accepts named entities as Confluence does and refuses mismatched tags or a bare ampersand', () => {
    expect(wellFormed('<p>a&nbsp;b &amp; &#160;</p>')).toBe(true);
    expect(wellFormed('<p><em>a</p></em>')).toBe(false);
    expect(wellFormed('<p>a & b</p>')).toBe(false);
    expect(wellFormed('<p>a < b</p>')).toBe(false);
  });
});

describe('FU-003 — a page of 256 KiB', () => {
  it('splits in under 200 ms, and an unclosed tag full of attributes does not stall the scanner', () => {
    const page = '<p local-id="x">Kestrel Freight: 1,240 GBP per container.</p>'.repeat(4200).slice(0, 256 * 1024 - 4);
    const whole = page.slice(0, page.lastIndexOf('</p>') + 4);
    let started = performance.now();
    splitStorage(whole);
    expect(performance.now() - started).toBeLessThan(200);
    const hostile = `<p a${' b="c"'.repeat(40000)}`;
    started = performance.now();
    expect(wellFormed(hostile)).toBe(false);
    expect(performance.now() - started).toBeLessThan(200);
  });
});
