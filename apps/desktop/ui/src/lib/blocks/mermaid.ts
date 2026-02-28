// Mermaid diagrams drawn on the device by Pele (ScreensModule.md SM-MM-6 to SM-MM-9, amended 2026-02-28).
// The library is loaded the first time a diagram is to be drawn, so a document without one never loads it.
// Drawings run one at a time in the order they were asked for, each bounded by Pele's size limits, and
// every SVG passes through DOMPurify before it reaches the page.

/** Why a diagram was not drawn (the Error Table of SM-MM-1 to SM-MM-10). */
export type NotDrawnReason = 'invalid' | 'too_large' | 'load_failed';

/** A drawn diagram is nodes, never markup: DOMPurify is the only parser (source scan, no markup from text). */
export type DrawResult = { ok: true; svg: DocumentFragment } | { ok: false; reason: NotDrawnReason };

interface Library {
  render: (text: string, options: Record<string, unknown>) => { svg: string };
  sanitize: (svg: string) => DocumentFragment;
}

/** SM-MM-6: links and images off, and the bounds on the text, the drawing and the edges. */
// spec: ordin-desktop/components/ScreensModule#SM-MM-6
const DRAW_OPTIONS = { links: false, images: false, limit: 50_000, outputLimit: 4_000_000, maxEdges: 5_000 } as const;

let library: Promise<Library> | null = null;
let queue: Promise<unknown> = Promise.resolve();
let nextId = 0;

// spec: ordin-desktop/components/ScreensModule#SM-MM-8
/** Calls `onChange` whenever the theme the diagrams are drawn with may have changed; returns the stop function (SM-MM-8). */
export function watchTheme(onChange: () => void): () => void {
  const observer = typeof MutationObserver === 'function' ? new MutationObserver(onChange) : null;
  observer?.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  const query = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null;
  query?.addEventListener('change', onChange);
  return () => {
    observer?.disconnect();
    query?.removeEventListener('change', onChange);
  };
}

// SPEC-GAP-2 (as SM-DG-8): the screens have no log channel to the core, so the line goes to the WebView's
// console only. The diagram's text and the error's own message are never logged (SM-MM-7).
function notDrawn(reason: NotDrawnReason): DrawResult {
  console.warn('screens.mermaid_not_drawn', { reason });
  return { ok: false, reason };
}

// spec: ordin-desktop/components/ScreensModule#SM-MM-6
function load(): Promise<Library> {
  library ??= Promise.all([import('pele'), import('dompurify')]).then(([p, d]) => {
    const purify = d.default;
    return {
      render: p.render as unknown as Library['render'],
      // The SVG profile without foreignObject: no script, no event handler, no `javascript:` link.
      sanitize: (svg: string) => purify.sanitize(svg, { USE_PROFILES: { svg: true, svgFilters: true }, FORBID_TAGS: ['foreignObject'], RETURN_DOM_FRAGMENT: true }) ?? document.createDocumentFragment(),
    };
  });
  // A failed load is tried again for the next diagram rather than remembered.
  library.catch(() => {
    library = null;
  });
  return library;
}

/** Pele refuses a diagram over one of its limits with an error whose `code` is `limit`. */
const overLimit = (error: unknown): boolean => typeof error === 'object' && error !== null && (error as { code?: unknown }).code === 'limit';

// spec: ordin-desktop/components/ScreensModule#SM-MM-7
async function drawNow(text: string): Promise<DrawResult> {
  let lib: Library;
  try {
    lib = await load();
  } catch {
    return notDrawn('load_failed');
  }
  try {
    const { svg } = lib.render(text, { ...DRAW_OPTIONS, idPrefix: `ordin-diagram-${++nextId}-` });
    return { ok: true, svg: lib.sanitize(svg) };
  } catch (error) {
    return notDrawn(overLimit(error) ? 'too_large' : 'invalid');
  }
}

/** Draws one diagram after every drawing asked for before it (SM-MM-9). */
// spec: ordin-desktop/components/ScreensModule#SM-MM-7
// spec: ordin-desktop/components/ScreensModule#SM-MM-9
export function drawDiagram(text: string): Promise<DrawResult> {
  const result = queue.then(() => drawNow(text));
  queue = result.catch(() => undefined);
  return result;
}
