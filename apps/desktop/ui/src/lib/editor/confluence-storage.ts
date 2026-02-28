// A linked Confluence page read into the editor and written back in Confluence storage format
// (ScreensModule.md SM-CE-2, SM-CE-3, SM-CE-5). The page is cut into top-level parts, each an exact slice of
// its text. A part the person did not change is written back as its slice; only changed or new blocks are
// written from the editor's content. Parts the editor cannot show are kept and never re-serialised.
//
// spec: ordin-desktop/components/ScreensModule#SM-CE-2
import { Extension, generateJSON, getSchema, Node, type AnyExtension, type JSONContent } from '@tiptap/core';
import { TableKit } from '@tiptap/extension-table';
import StarterKit from '@tiptap/starter-kit';

/** One element of the page, with its place in the source text. */
export interface StorageElement {
  name: string;
  attrs: [string, string][];
  start: number;
  end: number;
  children: StorageElement[];
  /** It holds a comment or a CDATA section, which the editor cannot keep inside an edited block. */
  opaque: boolean;
}

/** A top-level part: an exact slice of the page. */
export type Part =
  | { kind: 'space'; raw: string }
  | { kind: 'kept'; raw: string; reason: string }
  | { kind: 'editable'; raw: string; element: StorageElement };

/** Elements the editor shows and edits (SM-CE-2). */
const EDITABLE = new Set(['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'ul', 'ol', 'li', 'blockquote', 'pre', 'hr', 'table', 'tbody', 'tr', 'th', 'td', 'strong', 'em', 'u', 's', 'code', 'br', 'a']);
/** Elements whose content is inline: an element the editor cannot show here is a locked inline piece. */
const INLINE_HOST = new Set(['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'strong', 'em', 'u', 's', 'code', 'a']);
const VOID = new Set(['br', 'hr', 'col']);
/** Elements that may stand at the top of the page as an editable block. */
const TOP_BLOCK = new Set(['p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'ul', 'ol', 'blockquote', 'pre', 'hr', 'table']);

// A tag: a name, then attributes each preceded by space. Linear: names and spaces never overlap.
const TOKEN = /<!--[\s\S]*?-->|<!\[CDATA\[[\s\S]*?\]\]>|<\/?[A-Za-z][\w:.-]*(?:\s+[\w:.-]+(?:\s*=\s*(?:"[^"]*"|'[^']*'))?)*\s*\/?>/g;
const ATTR = /([\w:.-]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'))?/g;

function attrsOf(tag: string): [string, string][] {
  const inner = tag.replace(/^<\/?[A-Za-z][\w:.-]*/, '').replace(/\/?>$/, '');
  const out: [string, string][] = [];
  for (const m of inner.matchAll(ATTR)) out.push([m[1] ?? '', m[2] ?? m[3] ?? '']);
  return out;
}

const VALID_REF = /^&(?:[A-Za-z][A-Za-z0-9]*|#[0-9]+|#x[0-9A-Fa-f]+);/;

/** Text between tags is well formed: no `<`, and every `&` starts a reference. */
function textWellFormed(text: string): boolean {
  if (text.includes('<')) return false;
  for (let i = text.indexOf('&'); i >= 0; i = text.indexOf('&', i + 1)) {
    if (!VALID_REF.test(text.slice(i, i + 40))) return false;
  }
  return true;
}

type Item = { type: 'element'; element: StorageElement } | { type: 'other'; start: number; end: number; what: string };

/** The page's top-level items. A closing tag that does not close the element open last, or an element left open, is an error. */
function topLevel(source: string): Item[] {
  const items: Item[] = [];
  const stack: StorageElement[] = [];
  let last = 0;
  const between = (start: number, end: number): void => {
    if (end <= start) return;
    if (!textWellFormed(source.slice(start, end))) throw new Error(`text that is not well formed at ${start}`);
    if (stack.length === 0) items.push({ type: 'other', start, end, what: 'text' });
  };
  for (const m of source.matchAll(TOKEN)) {
    const at = m.index;
    const tag = m[0];
    between(last, at);
    last = at + tag.length;
    if (tag.startsWith('<!--') || tag.startsWith('<![CDATA[')) {
      const top = stack.at(-1);
      if (top === undefined) items.push({ type: 'other', start: at, end: last, what: tag.startsWith('<!--') ? 'comment' : 'cdata' });
      // Only the element that holds it directly: a locked piece around it is kept whole and never read.
      else top.opaque = true;
      continue;
    }
    const name = (/^<\/?([A-Za-z][\w:.-]*)/.exec(tag)?.[1] ?? '').toLowerCase();
    if (tag.startsWith('</')) {
      const element = stack.pop();
      if (element === undefined || element.name !== name) throw new Error(`</${name}> does not close the open element at ${at}`);
      element.end = last;
      if (stack.length === 0) items.push({ type: 'element', element });
      continue;
    }
    const element: StorageElement = { name, attrs: attrsOf(tag), start: at, end: last, children: [], opaque: false };
    stack.at(-1)?.children.push(element);
    if (tag.endsWith('/>') || VOID.has(name)) {
      if (stack.length === 0) items.push({ type: 'element', element });
    } else stack.push(element);
  }
  between(last, source.length);
  if (stack[0] !== undefined) throw new Error(`<${stack[0].name}> is not closed`);
  return items;
}

/** Storage format that Confluence's own reader accepts: balanced, matching tags and valid references (SM-CE-5). */
export function wellFormed(text: string): boolean {
  try {
    topLevel(text);
    return true;
  } catch {
    return false;
  }
}

const linkAllowed = (element: StorageElement): boolean => {
  const href = element.attrs.find(([a]) => a.toLowerCase() === 'href')?.[1] ?? '';
  return /^(https?:|mailto:)/i.test(href.trim());
};

/** Whether `element` may be shown in the editor; its pieces are listed in `pieces`. Null when it may, else why not. */
function lockedBecause(element: StorageElement, pieces: StorageElement[]): string | null {
  if (element.opaque) return 'comment or CDATA';
  for (const child of element.children) {
    const editable = EDITABLE.has(child.name) && (child.name !== 'a' || linkAllowed(child));
    if (child.name === 'colgroup' && element.name === 'table') continue;
    if (!editable) {
      if (!INLINE_HOST.has(element.name)) return `<${child.name}>`;
      pieces.push(child);
      continue;
    }
    const why = lockedBecause(child, pieces);
    if (why !== null) return why;
  }
  return null;
}

/** The page as parts; their slices joined in order are the page (SM-CE-2). Throws when the page does not split. */
export function splitStorage(source: string): Part[] {
  const parts: Part[] = [];
  for (const item of topLevel(source)) {
    if (item.type === 'other') {
      const raw = source.slice(item.start, item.end);
      parts.push(item.what === 'text' && raw.trim() === '' ? { kind: 'space', raw } : { kind: 'kept', raw, reason: item.what });
      continue;
    }
    const raw = source.slice(item.element.start, item.element.end);
    const top = item.element;
    const why = TOP_BLOCK.has(top.name) ? lockedBecause(top, []) : `<${top.name}>`;
    parts.push(why === null ? { kind: 'editable', raw, element: top } : { kind: 'kept', raw, reason: why });
  }
  return parts;
}

export function joinStorage(parts: readonly Part[]): string {
  return parts.map((p) => p.raw).join('');
}

/** What a locked part is drawn as: its words, or, with none, its element's name without a prefix (SM-CE-4). */
export function keptReading(raw: string): { words: string } | { name: string } {
  const words = raw
    .replace(/<!\[CDATA\[([\s\S]*?)\]\]>/g, '$1')
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/<[^>]*>/g, ' ')
    .replace(/&nbsp;/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/\s+/g, ' ')
    .trim();
  if (words !== '') return { words };
  const name = /^<([\w:.-]+)/.exec(raw.trim())?.[1] ?? 'part';
  return { name: name.replace(/^(ac|ri):/, '') };
}

export interface StorageLabels {
  /** The tooltip of a locked part (`editor-kept`). */
  kept: string;
  /** A locked part with no words, by its element name (`editor-kept-piece`). */
  piece: (name: string) => string;
}

const reading = (raw: string, labels: StorageLabels): string => {
  const r = keptReading(raw);
  return 'words' in r ? r.words : labels.piece(r.name);
};

/** A locked block: written back as its slice, never changed (SM-CE-4). */
const KeptStorage = Node.create<StorageLabels>({
  name: 'keptStorage',
  group: 'block',
  atom: true,
  selectable: true,
  draggable: false,
  addOptions: () => ({ kept: '', piece: (name: string) => name }),
  addAttributes: () => ({ raw: { default: '', rendered: false } }),
  parseHTML: () => [{ tag: 'div[data-ordin-kept-storage]' }],
  renderHTML({ node }) {
    return ['div', { 'data-ordin-kept-storage': '', class: 'kept', contenteditable: 'false', title: this.options.kept }, reading(node.attrs.raw as string, this.options)];
  },
});

/** A locked inline piece inside an editable block: written back as its slice (SM-CE-2). */
const KeptPiece = Node.create<StorageLabels & { pieces: string[] }>({
  name: 'keptPiece',
  group: 'inline',
  inline: true,
  atom: true,
  selectable: true,
  draggable: false,
  addOptions: () => ({ kept: '', piece: (name: string) => name, pieces: [] }),
  addAttributes: () => ({ raw: { default: '', rendered: false } }),
  parseHTML() {
    return [{ tag: 'span[data-ordin-piece]', getAttrs: (el) => ({ raw: this.options.pieces[Number((el as HTMLElement).dataset.ordinPiece)] ?? '' }) }];
  },
  renderHTML({ node }) {
    return ['span', { class: 'kept', contenteditable: 'false', title: this.options.kept }, reading(node.attrs.raw as string, this.options)];
  },
});

const BLOCK_TYPES = ['paragraph', 'heading', 'bulletList', 'orderedList', 'listItem', 'blockquote', 'codeBlock', 'horizontalRule', 'table', 'tableRow', 'tableHeader', 'tableCell', 'hardBreak'];
const MARK_TYPES = ['bold', 'italic', 'underline', 'strike', 'code', 'link'];
/** Attributes the editor models itself; every other attribute is carried as read. */
const NATIVE = new Set(['colspan', 'rowspan', 'colwidth', 'start', 'href', 'data-ordin-piece', 'data-ordin-table']);

/** Each element's own attributes, carried and written back unchanged; where each block came from; a list item or cell without a `p`. */
const StorageAttributes = Extension.create<{ colgroups: string[] }>({
  name: 'storageAttributes',
  addOptions: () => ({ colgroups: [] }),
  addGlobalAttributes() {
    return [
      {
        types: [...BLOCK_TYPES, ...MARK_TYPES, 'keptStorage'],
        attributes: {
          storage: {
            default: null,
            rendered: false,
            keepOnSplit: false,
            parseHTML: (el: HTMLElement) => {
              const out: [string, string][] = [];
              for (const a of Array.from(el.attributes)) if (!NATIVE.has(a.name.toLowerCase())) out.push([a.name, a.value]);
              return out.length > 0 ? out : null;
            },
          },
          storageIndex: { default: null, rendered: false, keepOnSplit: false, parseHTML: () => null },
        },
      },
      {
        types: ['listItem', 'tableCell', 'tableHeader'],
        attributes: {
          storageBare: {
            // Null for an item or cell the person added; true or false for one read from the page.
            default: null,
            rendered: false,
            keepOnSplit: false,
            parseHTML: (el: HTMLElement) => !Array.from(el.children).some((c) => c.tagName === 'P'),
          },
        },
      },
      {
        types: ['table'],
        attributes: {
          storageColgroup: {
            default: '',
            rendered: false,
            keepOnSplit: false,
            parseHTML: (el: HTMLElement) => this.options.colgroups[Number(el.dataset.ordinTable)] ?? '',
          },
        },
      },
    ];
  },
});

/** The extensions of the Confluence editor; `pieces` and `colgroups` are filled while a page is read. */
export function storageExtensions(labels: StorageLabels, pieces: string[] = [], colgroups: string[] = []): AnyExtension[] {
  return [
    StarterKit.configure({
      heading: { levels: [1, 2, 3, 4, 5, 6] },
      link: { openOnClick: false, autolink: false, linkOnPaste: false, protocols: [], isAllowedUri: (url: string) => /^(https?:|mailto:)/i.test(url), HTMLAttributes: { rel: null, target: null, class: null } },
    }),
    TableKit.configure({ table: { resizable: false } }),
    KeptStorage.configure(labels),
    KeptPiece.configure({ ...labels, pieces }),
    StorageAttributes.configure({ colgroups }),
  ];
}

/** What writing the page back needs: the parts, the space before each, and each block's content at load. */
export interface StorageContext {
  parts: Part[];
  /** Space before the part of that index. */
  lead: string[];
  /** Space after the last part. */
  tail: string;
  /** The editor content of each part at load, as JSON text without its index. */
  initial: (string | null)[];
}

const withoutIndex = (node: JSONContent): string => JSON.stringify({ ...node, attrs: { ...node.attrs, storageIndex: null } });

/** An editable block as HTML for the editor: each locked piece a placeholder, each table's colgroup set aside. */
function forEditor(part: Extract<Part, { kind: 'editable' }>, pieces: string[], colgroups: string[]): string {
  const marks: { start: number; end: number; text: string }[] = [];
  const found: StorageElement[] = [];
  lockedBecause(part.element, found);
  for (const piece of found) {
    marks.push({ start: piece.start, end: piece.end, text: `<span data-ordin-piece="${pieces.length}"></span>` });
    pieces.push(part.raw.slice(piece.start - part.element.start, piece.end - part.element.start));
  }
  const tables = (e: StorageElement): void => {
    if (e.name === 'table') {
      const colgroup = e.children.find((c) => c.name === 'colgroup');
      // The table's start tag ends where its first child or its text begins: mark it after the name.
      const nameEnd = e.start + 1 + e.name.length;
      marks.push({ start: nameEnd, end: nameEnd, text: ` data-ordin-table="${colgroups.length}"` });
      colgroups.push(colgroup === undefined ? '' : part.raw.slice(colgroup.start - part.element.start, colgroup.end - part.element.start));
      if (colgroup !== undefined) marks.push({ start: colgroup.start, end: colgroup.end, text: '' });
    }
    for (const c of e.children) tables(c);
  };
  tables(part.element);
  marks.sort((a, b) => b.start - a.start);
  let html = part.raw;
  const base = part.element.start;
  for (const m of marks) html = html.slice(0, m.start - base) + m.text + html.slice(m.end - base);
  return html;
}

/** The page read into editor content (SM-CE-2). Throws when the page does not split. */
export function loadStorage(source: string, labels: StorageLabels): { content: JSONContent; context: StorageContext; extensions: AnyExtension[] } {
  const parts = splitStorage(source);
  const pieces: string[] = [];
  const colgroups: string[] = [];
  // Every editable part's HTML first, so the extensions are made with every piece and colgroup known.
  const html = new Map<Part, string>();
  for (const part of parts) if (part.kind === 'editable') html.set(part, forEditor(part, pieces, colgroups));
  const extensions = storageExtensions(labels, pieces, colgroups);
  const schema = getSchema(extensions);
  const lead: string[] = [];
  const blocks: JSONContent[] = [];
  const order: number[] = [];
  let space = '';
  for (const part of parts) {
    if (part.kind === 'space') {
      space += part.raw;
      continue;
    }
    const index = lead.length;
    lead.push(space);
    space = '';
    if (part.kind === 'kept') {
      blocks.push({ type: 'keptStorage', attrs: { raw: part.raw, storageIndex: index } });
      order.push(index);
      continue;
    }
    const json = generateJSON(html.get(part) ?? '', extensions);
    for (const node of json.content ?? []) {
      blocks.push({ ...node, attrs: { ...node.attrs, storageIndex: index } });
      order.push(index);
    }
  }
  const content = schema.nodeFromJSON({ type: 'doc', content: blocks.length > 0 ? blocks : [{ type: 'paragraph' }] }).toJSON() as JSONContent;
  const initial: (string | null)[] = lead.map(() => null);
  // A part read as more than one block is never written back as its slice: the exactness check then refuses the page.
  const counts = new Map<number, number>();
  for (const i of order) counts.set(i, (counts.get(i) ?? 0) + 1);
  (content.content ?? []).forEach((node, n) => {
    const i = order[n];
    if (i !== undefined && counts.get(i) === 1) initial[i] = withoutIndex(node);
  });
  return { content, context: { parts: parts.filter((p) => p.kind !== 'space'), lead, tail: space, initial }, extensions };
}

const escapeText = (text: string): string => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const escapeAttr = (text: string): string => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');

/** Attributes as written: the carried ones, less the page ids of a copy, then the modelled ones. */
function attrText(node: { attrs?: Record<string, unknown> }, extra: [string, string][], copy: boolean): string {
  const carried = (node.attrs?.storage as [string, string][] | null) ?? [];
  const kept = copy ? carried.filter(([a]) => !/(^|:)local-id$|^ac:macro-id$/i.test(a)) : carried;
  return [...kept, ...extra].map(([a, v]) => ` ${a}="${escapeAttr(v)}"`).join('');
}

const MARK_TAG: Record<string, string> = { bold: 'strong', italic: 'em', underline: 'u', strike: 's', code: 'code', link: 'a' };

function inlineText(nodes: readonly JSONContent[] | undefined, copy: boolean): string {
  let out = '';
  for (const node of nodes ?? []) {
    if (node.type === 'keptPiece') out += String(node.attrs?.raw ?? '');
    else if (node.type === 'hardBreak') out += '<br />';
    else if (node.type === 'text') {
      let text = escapeText(node.text ?? '');
      for (const mark of [...(node.marks ?? [])].reverse()) {
        const tag = MARK_TAG[mark.type] ?? 'span';
        const extra: [string, string][] = mark.type === 'link' ? [['href', String(mark.attrs?.href ?? '')]] : [];
        text = `<${tag}${attrText(mark, extra, copy)}>${text}</${tag}>`;
      }
      out += text;
    }
  }
  return out;
}

function blockText(node: JSONContent, copy: boolean): string {
  const inner = (nodes: readonly JSONContent[] | undefined): string => (nodes ?? []).map((n) => blockText(n, copy)).join('');
  const a = (extra: [string, string][] = []): string => attrText(node, extra, copy);
  switch (node.type) {
    case 'paragraph':
      return `<p${a()}>${inlineText(node.content, copy)}</p>`;
    case 'heading': {
      const level = Number(node.attrs?.level ?? 1);
      return `<h${level}${a()}>${inlineText(node.content, copy)}</h${level}>`;
    }
    case 'bulletList':
      return `<ul${a()}>${inner(node.content)}</ul>`;
    case 'orderedList': {
      const start = Number(node.attrs?.start ?? 1);
      return `<ol${a(start !== 1 ? [['start', String(start)]] : [])}>${inner(node.content)}</ol>`;
    }
    case 'blockquote':
      return `<blockquote${a()}>${inner(node.content)}</blockquote>`;
    case 'codeBlock':
      return `<pre${a()}>${escapeText((node.content ?? []).map((t) => t.text ?? '').join(''))}</pre>`;
    case 'horizontalRule':
      return `<hr${a()} />`;
    case 'listItem':
    case 'tableCell':
    case 'tableHeader': {
      const tag = node.type === 'listItem' ? 'li' : node.type === 'tableCell' ? 'td' : 'th';
      const extra: [string, string][] = [];
      if (Number(node.attrs?.colspan ?? 1) > 1) extra.push(['colspan', String(node.attrs?.colspan)]);
      if (Number(node.attrs?.rowspan ?? 1) > 1) extra.push(['rowspan', String(node.attrs?.rowspan)]);
      const [first, ...rest] = node.content ?? [];
      // A new item or cell is written without a `p`, as Confluence writes a list item; a cell keeps the `p` Confluence gives it.
      const bare = node.type === 'listItem' ? node.attrs?.storageBare !== false : node.attrs?.storageBare === true;
      const body = bare && first?.type === 'paragraph' ? inlineText(first.content, copy) + inner(rest) : inner(node.content);
      return `<${tag}${a(extra)}>${body}</${tag}>`;
    }
    case 'table':
      return `<table${a()}>${String(node.attrs?.storageColgroup ?? '')}<tbody>${inner(node.content)}</tbody></table>`;
    case 'tableRow':
      return `<tr${a()}>${inner(node.content)}</tr>`;
    case 'keptStorage':
      return String(node.attrs?.raw ?? '');
    default:
      return inlineText([node], copy);
  }
}

/** The editor's content written back as storage format (SM-CE-5): each unchanged part as its slice. */
export function writeStorage(doc: JSONContent, context: StorageContext): string {
  const blocks = doc.content ?? [];
  if (blocks.length === 1 && blocks[0]?.type === 'paragraph' && (blocks[0].content ?? []).length === 0 && blocks[0].attrs?.storageIndex == null) {
    return context.lead.length === 0 ? context.tail : '';
  }
  const used = new Set<number>();
  let out = '';
  for (const node of blocks) {
    const index = node.attrs?.storageIndex as number | null | undefined;
    const first = index != null && !used.has(index);
    if (index != null) used.add(index);
    const lead = first ? (context.lead[index] ?? '') : '';
    const part = index != null ? context.parts[index] : undefined;
    if (first && part !== undefined && context.initial[index] !== null && withoutIndex(node) === context.initial[index]) {
      out += lead + part.raw;
      continue;
    }
    if (node.type === 'keptStorage') {
      out += lead + String(node.attrs?.raw ?? '');
      continue;
    }
    out += lead + blockText(node, !first);
  }
  return out + context.tail;
}

/** The exactness check (SM-CE-3): the page read and written back with no change is the page, byte for byte. */
// spec: ordin-desktop/components/ScreensModule#SM-CE-3
export function exact(source: string, labels: StorageLabels = { kept: '', piece: (n) => n }): boolean {
  try {
    const { content, context } = loadStorage(source, labels);
    return writeStorage(content, context) === source;
  } catch {
    return false;
  }
}
