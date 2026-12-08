// A diagram on a linked Confluence page drawn in its locked block (ScreensModule.md SM-CE-DG-2 to SM-CE-DG-6):
// the page's attachment of the diagram's name is read with `files.preview`, and drawn with `drawDiagram`
// (Mermaid) or `DiagramView` (draw.io), or shown as its image. When it cannot be drawn, the block keeps its
// words and gains the line `editor-diagram-unavailable`; the page opens as usual.
//
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-2
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-6
import { mount, unmount } from 'svelte';

import DiagramView from '../blocks/DiagramView.svelte';
import { drawDiagram, watchTheme } from '../blocks/mermaid';
import { diagramDrawing, diagramPaths, type DiagramPart, type DiagramPreview } from './confluence-storage';

/** Reads one file of the page's place: its preview, or null when there is none (not found, or an error). */
export type ReadFile = (path: string) => Promise<DiagramPreview | null>;

export interface DiagramLabels {
  /** `editor-diagram-unavailable`. */
  unavailable: string;
  /** `markdown-diagram`: the drawing's accessible name. */
  diagram: string;
  /** A draw.io page with no name: "Page <n>". */
  unnamed: (n: number) => string;
}

export type DiagramOutcome = 'drawn' | 'no_file' | 'no_text' | 'failed';

const IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];

/** SM-CE-DG-6: the outcome only; never the diagram's name or text. The screens have no log channel to the core
 *  (as DiagramView's SPEC-GAP-2), so the line goes to the WebView's console. */
function logged(kind: DiagramPart['kind'], outcome: DiagramOutcome): void {
  console.debug('screens.confluence_diagram', { kind, outcome });
}

/** The first preview of the paths tried in order (SM-CE-DG-2), or null when no file answers. */
async function firstPreview(read: ReadFile, paths: string[]): Promise<DiagramPreview | null> {
  for (const path of paths) {
    let preview: DiagramPreview | null;
    try {
      preview = await read(path);
    } catch {
      preview = null;
    }
    if (preview !== null) return preview;
  }
  return null;
}

/** The function the Confluence editor and reading view draw diagram parts with (StorageLabels `diagram`). */
export function diagramDrawer(read: ReadFile, pagePath: string, labels: DiagramLabels, onOutcome: (outcome: DiagramOutcome) => void = () => {}): (block: HTMLElement, part: DiagramPart) => () => void {
  return (block, part) => {
    let stopped = false;
    let stopWatching: (() => void) | undefined;
    let viewer: ReturnType<typeof mount> | undefined;
    const finish = (outcome: DiagramOutcome): void => {
      logged(part.kind, outcome);
      onOutcome(outcome);
      if (outcome === 'drawn') return;
      // SM-CE-DG-6: the words stay, with the line.
      const line = document.createElement('p');
      line.className = 'diagram-unavailable';
      line.textContent = labels.unavailable;
      block.append(line);
    };
    const show = (child: HTMLElement): void => {
      block.classList.add('kept-diagram');
      block.replaceChildren(child);
    };

    void (async () => {
      const preview = await firstPreview(read, diagramPaths(pagePath, part));
      if (stopped) return;
      if (preview === null) return finish('no_file');
      const drawing = diagramDrawing(part, preview, labels.unnamed);
      if (drawing === null) return finish('no_text');
      if (drawing.kind === 'image') {
        if (!IMAGE_TYPES.includes(drawing.mediaType)) return finish('failed');
        const img = document.createElement('img');
        img.src = `data:${drawing.mediaType};base64,${drawing.bytes}`;
        img.alt = labels.diagram;
        show(img);
        return finish('drawn');
      }
      if (drawing.kind === 'drawio') {
        const host = document.createElement('div');
        show(host);
        try {
          viewer = mount(DiagramView, { target: host, props: { xml: drawing.xml, pages: drawing.pages, label: labels.diagram } });
        } catch {
          // SM-CE-DG-6: a draw failure leaves the block as it was, with the line.
          block.classList.remove('kept-diagram');
          return finish('failed');
        }
        return finish('drawn');
      }
      // SM-CE-DG-3: drawn as a Markdown diagram is (SM-MM-6), and again when the theme changes (SM-MM-8).
      let first = true;
      const draw = async (): Promise<void> => {
        const result = await drawDiagram(drawing.text);
        if (stopped) return;
        if (!result.ok) {
          if (first) {
            first = false;
            finish('failed');
          }
          return;
        }
        const figure = document.createElement('figure');
        figure.className = 'diagram';
        figure.setAttribute('role', 'img');
        figure.setAttribute('aria-label', labels.diagram);
        // DOMPurify's nodes, never markup (SM-MM-6, `blocks/mermaid.ts`).
        figure.append(result.svg.cloneNode(true));
        show(figure);
        if (first) {
          first = false;
          finish('drawn');
        }
      };
      await draw();
      if (!stopped) stopWatching = watchTheme(() => void draw());
    })();

    return () => {
      stopped = true;
      stopWatching?.();
      if (viewer !== undefined) void unmount(viewer);
    };
  };
}
