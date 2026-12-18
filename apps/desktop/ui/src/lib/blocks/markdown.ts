// A small Markdown reader that produces a typed tree, not markup: the components draw the tree with Svelte
// elements, so text is always text (ScreensModule step 6). A link to an `http:` or `https:` address is
// drawn as a link the person can follow, its address shown after its words (SM-WBL-1); any other link is
// drawn as its words only and is never followed (2C §7). Raw HTML in the source is text.

export type Inline =
  | { kind: 'text'; text: string }
  | { kind: 'strong'; text: string }
  | { kind: 'emphasis'; text: string }
  | { kind: 'code'; text: string }
  /** A link: its words and where it points, kept as text. Drawn as words only unless the view asks for targets. */
  | { kind: 'link'; text: string; target: string };

export type MdBlock =
  | { kind: 'heading'; level: 1 | 2 | 3 | 4 | 5 | 6; inlines: Inline[] }
  | { kind: 'paragraph'; inlines: Inline[] }
  | { kind: 'list'; ordered: boolean; items: Inline[][] }
  | { kind: 'quote'; inlines: Inline[] }
  | { kind: 'code'; text: string }
  /** A Mermaid block (SM-MM-1), produced only when the caller asks for diagrams (SM-MM-3). */
  | { kind: 'diagram'; text: string }
  | { kind: 'rule' }
  /** A pipe table (SM-MT-1): every row holds exactly as many cells as the header (SM-MT-4). */
  | { kind: 'table'; align: TableAlign[]; header: Inline[][]; rows: Inline[][][] };

/** A column's alignment (SM-MT-3); `---` leaves the default, the start. */
export type TableAlign = 'start' | 'center' | 'end';

/**
 * Whether a link's target is an absolute `http:` or `https:` address with a host, at most 2,048 bytes:
 * the only links Markdown text may follow. The program checks again before it opens one (DSK-OL-1).
 */
// spec: ordin-desktop/components/ScreensModule#SM-WBL-1
export function isWebLink(target: string): boolean {
  if (target.length > 2048 || !/^https?:\/\//i.test(target)) return false;
  try {
    const url = new URL(target);
    return (url.protocol === 'http:' || url.protocol === 'https:') && url.hostname !== '';
  } catch {
    return false;
  }
}

const INLINE = /(\*\*[^*\n]+\*\*|\*[^*\n]+\*|`[^`\n]+`|\[[^\]\n]*\]\([^)\n]*\))/g;

export function parseInline(source: string): Inline[] {
  const out: Inline[] = [];
  let last = 0;
  for (const m of source.matchAll(INLINE)) {
    const at = m.index ?? 0;
    if (at > last) out.push({ kind: 'text', text: source.slice(last, at) });
    const token = m[0];
    if (token.startsWith('**')) out.push({ kind: 'strong', text: token.slice(2, -2) });
    else if (token.startsWith('`')) out.push({ kind: 'code', text: token.slice(1, -1) });
    else if (token.startsWith('[')) {
      const close = token.indexOf(']');
      out.push({ kind: 'link', text: token.slice(1, close), target: token.slice(close + 2, -1) });
    }
    else out.push({ kind: 'emphasis', text: token.slice(1, -1) });
    last = at + token.length;
  }
  if (last < source.length) out.push({ kind: 'text', text: source.slice(last) });
  return out;
}

// ---- pipe tables (SM-MT-1 to SM-MT-4) ---------------------------------------------------------------

const UNESCAPED_PIPE = /(^|[^\\])\|/;
const DELIMITER_CELL = /^:?-{3,}:?$/;

/** Splits a row on `|` that is not escaped, drops one leading and one trailing `|`, trims each cell, and reads `\|` as `|` (SM-MT-2). */
export function splitRow(line: string): string[] {
  const cells: string[] = [];
  let cell = '';
  for (let i = 0; i < line.length; i++) {
    const ch = line[i] as string;
    if (ch === '\\' && line[i + 1] === '|') {
      cell += '|';
      i++;
    } else if (ch === '|') {
      cells.push(cell);
      cell = '';
    } else cell += ch;
  }
  cells.push(cell);
  const trimmed = line.trim();
  if (trimmed.startsWith('|')) cells.shift();
  if (trimmed.endsWith('|') && !trimmed.endsWith('\\|') && cells.length > 0) cells.pop();
  return cells.map((c) => c.trim());
}

/** The alignments of a delimiter row, or null when the line is not one (SM-MT-1, SM-MT-3). */
function delimiterRow(line: string): TableAlign[] | null {
  if (!UNESCAPED_PIPE.test(line)) return null;
  const cells = splitRow(line);
  if (cells.length === 0 || !cells.every((c) => DELIMITER_CELL.test(c))) return null;
  return cells.map((c) => (c.startsWith(':') && c.endsWith(':') ? 'center' : c.endsWith(':') ? 'end' : 'start'));
}

/** Whether a line starts another block, which ends a table (SM-MT-1). */
function startsOtherBlock(line: string): boolean {
  return (
    line.trimStart().startsWith('```') ||
    /^#{1,6}\s+/.test(line) ||
    /^\s*([-*_])(\s*\1){2,}\s*$/.test(line) ||
    /^\s*[-*+]\s+/.test(line) ||
    /^\s*\d+[.)]\s+/.test(line) ||
    /^\s*>/.test(line)
  );
}

/** Every row cut or filled to the header's number of cells (SM-MT-4). */
function fitRow(cells: string[], width: number): Inline[][] {
  const out: Inline[][] = [];
  for (let k = 0; k < width; k++) out.push(parseInline(cells[k] ?? ''));
  return out;
}

/** What a caller asks of the reader. */
export interface ParseOptions {
  /** Read a Mermaid block as a diagram rather than code (SM-MM-2, SM-MM-3). */
  diagrams?: boolean;
}

/** Whether a fence line's info string names Mermaid: its first word, without regard to case (SM-MM-1). */
// spec: ordin-desktop/components/ScreensModule#SM-MM-1
export function isMermaidFence(line: string): boolean {
  const info = line.trimStart().replace(/^`{3,}/, '').trim();
  return (info.split(/\s+/)[0] ?? '').toLowerCase() === 'mermaid';
}

export function parseMarkdown(source: string, options: ParseOptions = {}): MdBlock[] {
  const lines = source.replace(/\r\n?/g, '\n').split('\n');
  const blocks: MdBlock[] = [];
  let paragraph: string[] = [];
  let list: { ordered: boolean; items: Inline[][] } | null = null;
  let quote: string[] = [];

  const flushParagraph = (): void => {
    if (paragraph.length > 0) blocks.push({ kind: 'paragraph', inlines: parseInline(paragraph.join(' ')) });
    paragraph = [];
  };
  const flushList = (): void => {
    if (list !== null) blocks.push({ kind: 'list', ordered: list.ordered, items: list.items });
    list = null;
  };
  const flushQuote = (): void => {
    if (quote.length > 0) blocks.push({ kind: 'quote', inlines: parseInline(quote.join(' ')) });
    quote = [];
  };
  const flushAll = (): void => {
    flushParagraph();
    flushList();
    flushQuote();
  };

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] as string;
    if (line.trimStart().startsWith('```')) {
      flushAll();
      const code: string[] = [];
      i++;
      while (i < lines.length && !(lines[i] as string).trimStart().startsWith('```')) code.push(lines[i++] as string);
      // spec: ordin-desktop/components/ScreensModule#SM-MM-3
      const diagram = options.diagrams === true && isMermaidFence(line);
      blocks.push({ kind: diagram ? 'diagram' : 'code', text: code.join('\n') });
      continue;
    }
    if (line.trim() === '') {
      flushAll();
      continue;
    }
    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    if (heading !== null) {
      flushAll();
      blocks.push({ kind: 'heading', level: (heading[1] as string).length as 1 | 2 | 3 | 4 | 5 | 6, inlines: parseInline((heading[2] as string).trim()) });
      continue;
    }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      flushAll();
      blocks.push({ kind: 'rule' });
      continue;
    }
    const bullet = /^\s*[-*+]\s+(.*)$/.exec(line);
    const numbered = /^\s*\d+[.)]\s+(.*)$/.exec(line);
    if (bullet !== null || numbered !== null) {
      flushParagraph();
      flushQuote();
      const ordered = numbered !== null;
      if (list !== null && list.ordered !== ordered) flushList();
      list ??= { ordered, items: [] };
      list.items.push(parseInline(((bullet ?? numbered) as RegExpExecArray)[1] as string));
      continue;
    }
    const quoted = /^\s*>\s?(.*)$/.exec(line);
    if (quoted !== null) {
      flushParagraph();
      flushList();
      quote.push(quoted[1] as string);
      continue;
    }
    // spec: ordin-desktop/components/ScreensModule#SM-MT-1
    const align = UNESCAPED_PIPE.test(line) && i + 1 < lines.length ? delimiterRow(lines[i + 1] as string) : null;
    const header = align === null ? null : splitRow(line);
    if (align !== null && header !== null && header.length === align.length) {
      flushAll();
      const rows: Inline[][][] = [];
      i += 2;
      while (i < lines.length) {
        const row = lines[i] as string;
        if (row.trim() === '' || !UNESCAPED_PIPE.test(row) || startsOtherBlock(row)) break;
        rows.push(fitRow(splitRow(row), header.length));
        i++;
      }
      i--;
      blocks.push({ kind: 'table', align, header: fitRow(header, header.length), rows });
      continue;
    }
    flushList();
    flushQuote();
    paragraph.push(line.trim());
  }
  flushAll();
  return blocks;
}
