// @vitest-environment happy-dom
// Markdown pipe tables are drawn as tables when reading (ScreensModule.md SM-MT-1 to SM-MT-6, plan 13 Phase 8).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import MarkdownView from '../src/lib/blocks/MarkdownView.svelte';
import { parseMarkdown, splitRow, type Inline, type MdBlock } from '../src/lib/blocks/markdown';
import { pageBlocks } from '../src/lib/views/fixed/wikilinks';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const words = (cell: Inline[]): string => cell.map((i) => i.text).join('');
type Table = Extract<MdBlock, { kind: 'table' }>;
const tableOf = (source: string): Table => {
  const t = parseMarkdown(source).find((b) => b.kind === 'table');
  if (t === undefined) throw new Error('no table');
  return t as Table;
};
const grid = (t: Table): string[][] => [t.header.map(words), ...t.rows.map((r) => r.map(words))];

describe('SM-MT-1 what a table is', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MT-1
  it('Happy path — a pipe table is a table, and no paragraph holds the delimiter row', () => {
    const tree = parseMarkdown('| Name | Size |\n|---|---|\n| a.md | 2 KB |');
    expect(tree.map((b) => b.kind)).toEqual(['table']);
    expect(grid(tree[0] as Table)).toEqual([['Name', 'Size'], ['a.md', '2 KB']]);
  });

  it.each([
    ['a table at the end of input, no newline after its last row', 'x\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |', ['paragraph', 'table'], 2],
    ['a table right after a paragraph line ends the paragraph', 'Intro\n| a | b |\n| --- | --- |\n| 1 | 2 |', ['paragraph', 'table'], 1],
    ['a blank line ends the table', '| a |\n|---|\n| 1 |\n\nafter', ['table', 'paragraph'], 1],
    ['a line without a pipe ends the table', '| a |\n|---|\n| 1 |\nafter', ['table', 'paragraph'], 1],
    ['a heading ends the table', '| a |\n|---|\n| 1 |\n# H | x', ['table', 'heading'], 1],
    ['a list item ends the table', '| a |\n|---|\n- b | c', ['table', 'list'], 0],
    ['no leading or trailing pipes', 'a | b\n--- | :---:\n1 | 2', ['table'], 1],
  ])('%s', (_name, source, kinds, bodyRows) => {
    const tree = parseMarkdown(source);
    expect(tree.map((b) => b.kind)).toEqual(kinds);
    expect((tree.find((b) => b.kind === 'table') as Table).rows).toHaveLength(bodyRows);
  });

  it.each([
    ['a pipe with no delimiter row after it', 'Use a | b to pipe.', 'Use a | b to pipe.'],
    ['header and delimiter disagree', '| a | b |\n|---|', '| a | b | |---|'],
    ['two dashes are no delimiter', '| a |\n|--|', '| a | |--|'],
    ['an escaped pipe is no table', 'a \\| b\n---', null],
  ])('Edge case — %s', (_name, source, text) => {
    const tree = parseMarkdown(source);
    expect(tree.some((b) => b.kind === 'table')).toBe(false);
    if (text !== null) expect(tree).toEqual([{ kind: 'paragraph', inlines: [{ kind: 'text', text }] }]);
  });
});

describe('SM-MT-2 cells, SM-MT-3 alignment, SM-MT-4 ragged rows', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MT-2
  it.each([
    ['| a \\| b | c |', ['a | b', 'c']],
    ['|  x  |', ['x']],
    ['a|b', ['a', 'b']],
    ['| a | \\|', ['a', '|']],
    ['| | b |', ['', 'b']],
  ])('splitRow(%j)', (line, cells) => {
    expect(splitRow(line)).toEqual(cells);
  });

  it('Escaped pipe — the first cell reads "a | b" and the second "c"', () => {
    expect(grid(tableOf('| h1 | h2 |\n|---|---|\n| a \\| b | c |'))[1]).toEqual(['a | b', 'c']);
  });

  it('cells take inline marks; markup stays text', () => {
    const t = tableOf('| A | B |\n|---|---|\n| **bold** `code` | <b>x</b> [w](u) |');
    expect(t.rows[0]?.[0]?.map((i) => i.kind)).toEqual(['strong', 'text', 'code']);
    expect(t.rows[0]?.[1]).toEqual([{ kind: 'text', text: '<b>x</b> ' }, { kind: 'link', text: 'w', target: 'u' }]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MT-3
  it('Alignment — start, centre, end, default start', () => {
    expect(tableOf('| a | b | c | d |\n| :--- | :---: | ---: | --- |').align).toEqual(['start', 'center', 'end', 'start']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MT-4
  it('Ragged rows — short rows filled, long rows cut, header only kept', () => {
    expect(grid(tableOf('| a | b | c |\n|---|---|---|\n| 1 |\n| 1 | 2 | 3 | 4 |'))).toEqual([
      ['a', 'b', 'c'],
      ['1', '', ''],
      ['1', '2', '3'],
    ]);
    expect(tableOf('| a | b |\n|---|---|').rows).toEqual([]);
  });
});

describe('SM-MT-5 drawing', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MT-5
  const draw = (source: string): HTMLElement => {
    const target = document.createElement('div');
    document.body.appendChild(target);
    drawn = mount(MarkdownView as never, { target, props: { source } as never });
    flushSync();
    return target;
  };

  it('a mounted view draws <table> with column headers, in a labelled region that scrolls', () => {
    const target = draw('| Name | Size |\n| :--- | ---: |\n| a.md | 2 KB |');
    const region = target.querySelector('[role="region"]') as HTMLElement;
    expect(region.getAttribute('aria-label')).toBe('Table');
    expect(region.getAttribute('tabindex')).toBe('0');
    expect(region.classList.contains('table-wrap')).toBe(true);
    const ths = [...region.querySelectorAll('table thead th')];
    expect(ths.map((th) => th.textContent?.trim())).toEqual(['Name', 'Size']);
    expect(ths.every((th) => th.getAttribute('scope') === 'col')).toBe(true);
    const tds = [...region.querySelectorAll('table tbody td')] as HTMLElement[];
    expect(tds.map((td) => td.textContent?.trim())).toEqual(['a.md', '2 KB']);
    expect(tds.map((td) => td.style.textAlign)).toEqual(['start', 'end']);
    expect(target.querySelector('p')).toBeNull();
    expect(target.textContent).not.toContain('|---|');
  });

  it('a twelve-column table is drawn whole inside its region', () => {
    const cols = Array.from({ length: 12 }, (_, k) => `c${k}`);
    const target = draw(`| ${cols.join(' | ')} |\n|${' --- |'.repeat(12)}\n| ${cols.join(' | ')} |`);
    expect(target.querySelectorAll('[role="region"] th')).toHaveLength(12);
    expect(target.querySelectorAll('[role="region"] td')).toHaveLength(12);
  });
});

describe('SM-MT-6 knowledge pages keep page links in cells', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MT-6
  it('a cell link is paired with links_out in body order', () => {
    const rates = { name: 'Rates' };
    const suppliers = { name: 'Suppliers' };
    const blocks = pageBlocks('[[Rates]]\n\n| Topic | Page |\n|---|---|\n| Pay | [[Suppliers]] |', [rates, suppliers], 'knowledge/P.md');
    expect(blocks.map((b) => b.kind)).toEqual(['paragraph', 'table']);
    const table = blocks[1];
    if (table?.kind !== 'table') throw new Error('expected a table');
    expect(table.rows[0]?.[1]).toEqual([{ kind: 'page_link', shown: 'Suppliers', link: suppliers }]);
  });

  it('header cells pair before body rows, and cells cut by SM-MT-4 pair no link', () => {
    const blocks = pageBlocks('| [[A]] | B |\n|---|---|\n| [[C]] | x | [[Dropped]] |\nThen [[D]]', [{ name: 'A' }, { name: 'C' }, { name: 'D' }], 'knowledge/P.md');
    const links = JSON.stringify(blocks).match(/"name":"\w"/g);
    expect(links).toEqual(['"name":"A"', '"name":"C"', '"name":"D"']);
  });
});
