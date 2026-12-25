// The what-you-see Markdown editor's engine (TipTap, MIT): the extensions it is built from, the kept part (a
// block the editor cannot show as formatted text, written back word for word), and Markdown in and out.
//
// spec: ordin-desktop/components/ScreensModule#SM-NS-4
import { Editor, Extension, Node, type JSONContent } from '@tiptap/core';
import { Markdown } from '@tiptap/markdown';
import { Fragment, Slice, type Node as PmNode } from '@tiptap/pm/model';
import StarterKit from '@tiptap/starter-kit';
import { TableKit } from '@tiptap/extension-table';
import { Placeholder } from '@tiptap/extensions';

import { drawDiagram, watchTheme } from '../blocks/mermaid';
import { diagramMarkdown, documentHrefAllowed, escapeText, typedHrefAllowed, keptReading, sanitisePastedHtml, splitParts, tidyMarkdown, type MdToken } from './markdown';

/** A block kept word for word: shown as its words, never as codes, and not changed by the editor. */
export const KeptBlock = Node.create({
  name: 'keptBlock',
  group: 'block',
  atom: true,
  selectable: true,
  draggable: false,
  addOptions() {
    return { label: '' };
  },
  addAttributes() {
    return { raw: { default: '', rendered: false } };
  },
  parseHTML() {
    return [{ tag: 'div[data-ordin-kept]', getAttrs: (el) => ({ raw: (el as HTMLElement).dataset.ordinKept ?? '' }) }];
  },
  renderHTML({ node }) {
    return ['div', { 'data-ordin-kept': node.attrs.raw as string, class: 'kept', contenteditable: 'false', title: this.options.label as string }, keptReading(node.attrs.raw as string)];
  },
  renderMarkdown: (node: JSONContent) => String(node.attrs?.raw ?? ''),
});

/** The words the diagram node shows (SM-MM-10). */
export interface DiagramLabels {
  /** `editor-diagram`: the node's name. */
  label: string;
  /** `editor-diagram-tip`: its tooltip. */
  tip: string;
  /** `editor-diagram-text`: the text box's name. */
  text: string;
  /** `markdown-diagram-failed`: the line shown when it cannot be drawn. */
  failed: string;
}

/** SM-MM-5: the drawing follows the text this long after the person stops typing. */
const REDRAW_AFTER_MS = 400;

/**
 * A Mermaid diagram (SM-MM-4): an atom block holding the whole fenced block as read (`raw`) and its text. It is
 * drawn, and its text is changed in a plain text box the block itself opens (SM-MM-5). Its Markdown is `raw`
 * unchanged while the text is unchanged, so an untouched file is written back byte for byte.
 */
// spec: ordin-desktop/components/ScreensModule#SM-MM-4
export const DiagramBlock = Node.create<DiagramLabels>({
  name: 'diagramBlock',
  group: 'block',
  atom: true,
  selectable: true,
  draggable: false,
  addOptions() {
    return { label: '', tip: '', text: '', failed: '' };
  },
  addAttributes() {
    return { raw: { default: '', rendered: false }, text: { default: '', rendered: false } };
  },
  parseHTML() {
    return [{ tag: 'div[data-ordin-diagram]', getAttrs: (el) => ({ raw: (el as HTMLElement).dataset.ordinDiagram ?? '', text: (el as HTMLElement).dataset.ordinDiagramText ?? '' }) }];
  },
  renderHTML({ node }) {
    return ['div', { 'data-ordin-diagram': node.attrs.raw as string, 'data-ordin-diagram-text': node.attrs.text as string, class: 'diagram-node' }];
  },
  renderMarkdown: (node: JSONContent) => diagramMarkdown(String(node.attrs?.raw ?? ''), String(node.attrs?.text ?? '')),
  addNodeView() {
    const labels = this.options;
    return ({ node, editor, getPos }) => diagramView(node, editor, getPos, labels);
  },
});

// spec: ordin-desktop/components/ScreensModule#SM-MM-5
function diagramView(first: PmNode, editor: Editor, getPos: () => number | undefined, labels: DiagramLabels) {
  let node = first;
  const dom = document.createElement('div');
  dom.className = 'diagram-node';
  dom.contentEditable = 'false';
  dom.tabIndex = 0;
  dom.setAttribute('aria-label', labels.label);
  dom.title = labels.tip;
  const box = document.createElement('textarea');
  box.className = 'diagram-text';
  box.setAttribute('aria-label', labels.text);
  box.spellcheck = false;
  const drawing = document.createElement('div');
  drawing.className = 'diagram-drawing';
  dom.append(drawing);

  let asked = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const text = (): string => String(node.attrs.text ?? '');

  async function draw(): Promise<void> {
    const mine = ++asked;
    const source = text();
    const result = await drawDiagram(source);
    if (mine !== asked) return;
    if (result.ok) {
      const figure = document.createElement('figure');
      figure.className = 'diagram';
      figure.setAttribute('role', 'img');
      figure.setAttribute('aria-label', labels.label);
      // DOMPurify's nodes, never markup (SM-MM-6, `blocks/mermaid.ts`).
      figure.append(result.svg.cloneNode(true));
      drawing.replaceChildren(figure);
      return;
    }
    // SM-MM-7: the line and the text as code.
    const line = document.createElement('p');
    line.textContent = labels.failed;
    const pre = document.createElement('pre');
    const code = document.createElement('code');
    code.textContent = source;
    pre.append(code);
    drawing.replaceChildren(line, pre);
  }

  function setText(next: string): void {
    const pos = getPos();
    if (pos === undefined || next === text()) return;
    editor.view.dispatch(editor.state.tr.setNodeMarkup(pos, undefined, { ...node.attrs, text: next }));
  }

  function fitRows(): void {
    box.rows = Math.max(2, box.value.split('\n').length);
  }

  function open(): void {
    if (!editor.isEditable || box.isConnected) return;
    box.value = text();
    fitRows();
    dom.insertBefore(box, drawing);
    box.focus();
  }

  function close(): void {
    if (!box.isConnected) return;
    setText(box.value);
    box.remove();
    if (timer !== undefined) {
      clearTimeout(timer);
      timer = undefined;
      void draw();
    }
  }

  dom.addEventListener('click', (e) => {
    if (e.target !== box) open();
  });
  dom.addEventListener('keydown', (e) => {
    if (e.target === dom && e.key === 'Enter') {
      e.preventDefault();
      open();
    }
  });
  box.addEventListener('input', () => {
    fitRows();
    setText(box.value);
    clearTimeout(timer);
    timer = setTimeout(() => {
      timer = undefined;
      void draw();
    }, REDRAW_AFTER_MS);
  });
  box.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    // The box closes; the screen's own Escape (leave the editor) is not run.
    e.preventDefault();
    e.stopPropagation();
    close();
    dom.focus();
  });
  dom.addEventListener('focusout', (e) => {
    if (!dom.contains(e.relatedTarget as globalThis.Node | null)) close();
  });

  void draw();
  // spec: ordin-desktop/components/ScreensModule#SM-MM-8
  const stopWatching = watchTheme(() => void draw());

  return {
    dom,
    update(next: PmNode): boolean {
      if (next.type !== node.type) return false;
      const redraw = next.attrs.text !== node.attrs.text && timer === undefined && !box.isConnected;
      node = next;
      if (redraw) void draw();
      return true;
    },
    // The block handles its own clicks and keys; the editor does not read them as editing.
    stopEvent: () => true,
    ignoreMutation: () => true,
    destroy(): void {
      clearTimeout(timer);
      stopWatching();
      asked++;
    },
  };
}

/** Pasted content with every link that is not http(s) or mailto turned back into its words. */
export function pastedLinksOnly(fragment: Fragment): Fragment {
  const out: PmNode[] = [];
  fragment.forEach((node) => {
    if (node.isText) out.push(node.mark(node.marks.filter((m) => m.type.name !== 'link' || typedHrefAllowed(String(m.attrs.href ?? '')))));
    else out.push(node.copy(pastedLinksOnly(node.content)));
  });
  return Fragment.from(out);
}

export interface EditorHooks {
  label: string;
  placeholder: string;
  keptLabel: string;
  diagram: DiagramLabels;
  onlink: () => void;
  onchange: () => void;
  onselection: () => void;
  /** Every transaction, saying whether it changed the text (the link list while typing, SM-KN-OB-4). */
  ontransaction?: (docChanged: boolean) => void;
  /** A key pressed in the text; true when it was used and the editor must not act on it. */
  onkey?: (event: KeyboardEvent) => boolean;
  /** Attributes laid over the editable area's own (the combobox state of SM-KN-OB-7). */
  attrs?: () => Record<string, string>;
}

/** Cmd/Ctrl+K opens the link box. */
const LinkKey = (onlink: () => void) =>
  Extension.create({
    name: 'ordinLinkKey',
    addKeyboardShortcuts() {
      return {
        'Mod-k': () => {
          onlink();
          return true;
        },
      };
    },
  });

/** The editor in `element`, holding `markdown`. */
export function createEditor(element: HTMLElement, markdown: string, hooks: EditorHooks): Editor {
  const editor = new Editor({
    element,
    injectCSS: false,
    extensions: [
      StarterKit.configure({
        underline: false,
        heading: { levels: [1, 2, 3, 4, 5, 6] },
        link: {
          openOnClick: false,
          autolink: true,
          linkOnPaste: true,
          protocols: [],
          isAllowedUri: (url: string) => documentHrefAllowed(url),
          HTMLAttributes: { rel: 'noopener noreferrer nofollow', target: null },
        },
      }),
      TableKit.configure({ table: { resizable: false } }),
      Placeholder.configure({ placeholder: hooks.placeholder }),
      KeptBlock.configure({ label: hooks.keptLabel }),
      DiagramBlock.configure(hooks.diagram),
      LinkKey(hooks.onlink),
      Markdown,
    ],
    editorProps: {
      attributes: () => {
        const extra = hooks.attrs?.() ?? {};
        const own: Record<string, string> = { role: 'textbox', 'aria-multiline': 'true', 'aria-label': hooks.label, class: 'md-surface', spellcheck: 'true' };
        // A combobox has no aria-multiline (SM-KN-OB-7: the editor is one while the link list is open).
        if (extra.role === 'combobox') delete own['aria-multiline'];
        return { ...own, ...extra };
      },
      handleKeyDown: (_view, event) => hooks.onkey?.(event) ?? false,
      transformPastedHTML: (html) => sanitisePastedHtml(html),
      // A pasted link that is not http(s) or mailto loses its link and keeps its words.
      transformPasted: (slice) => new Slice(pastedLinksOnly(slice.content), slice.openStart, slice.openEnd),
    },
    onUpdate: () => hooks.onchange(),
    onSelectionUpdate: () => hooks.onselection(),
    onTransaction: ({ transaction }) => {
      hooks.onselection();
      hooks.ontransaction?.(transaction.docChanged);
    },
  });
  // Text is written back escaping only what would read again as formatting (see `escapeText`).
  const manager = editor.markdown as unknown as { encodeTextForMarkdown: (text: string, node: JSONContent, parent?: JSONContent) => string; codeTypes: Set<string> } | undefined;
  if (manager !== undefined) {
    const codeTypes = manager.codeTypes;
    Object.defineProperty(manager, 'encodeTextForMarkdown', {
      configurable: true,
      writable: true,
      value: (text: string, node: JSONContent, parent?: JSONContent): string => {
        if ((parent?.type !== undefined && codeTypes.has(parent.type)) || (node.marks ?? []).some((m) => codeTypes.has(m.type))) return text;
        return escapeText(text, parent?.content?.[0] === node);
      },
    });
  }
  setMarkdown(editor, markdown);
  return editor;
}

/** Replaces the editor's content with `markdown`; blocks it cannot show are kept word for word. */
export function setMarkdown(editor: Editor, markdown: string, emitUpdate = false): void {
  const manager = editor.markdown;
  if (manager === undefined) return;
  const lex = (md: string): MdToken[] => manager.instance.lexer(md) as unknown as MdToken[];
  const content: JSONContent[] = [];
  for (const part of splitParts(markdown.replace(/\r\n/g, '\n'), lex)) {
    if (part.kind === 'kept') content.push({ type: 'keptBlock', attrs: { raw: part.raw } });
    else if (part.kind === 'diagram') content.push({ type: 'diagramBlock', attrs: { raw: part.raw, text: part.text } });
    else content.push(...(manager.parse(part.markdown).content ?? []));
  }
  const doc = editor.schema.nodeFromJSON({ type: 'doc', content: content.length > 0 ? content : [{ type: 'paragraph' }] });
  // Loading is not a change a person can undo.
  const tr = editor.state.tr.replaceWith(0, editor.state.doc.content.size, doc.content).setMeta('addToHistory', false).setMeta('preventUpdate', !emitUpdate);
  editor.view.dispatch(tr);
}

/** The editor's content as Markdown. */
export function getMarkdown(editor: Editor): string {
  if (editor.isEmpty) return '';
  return tidyMarkdown(editor.getMarkdown());
}
