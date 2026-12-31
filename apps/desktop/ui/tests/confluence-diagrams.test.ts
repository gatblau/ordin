// @vitest-environment happy-dom
// Diagrams on a linked Confluence page drawn in the editor and the reading view (ScreensModule.md SM-CE-DG-1 to
// SM-CE-DG-7), over the sample page of eight `mermaid-cloud` macros (fixture 31) and a fake `files.preview`.
//
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-1
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-2
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-3
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-4
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-5
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-6
// spec: ordin-desktop/components/ScreensModule#SM-CE-DG-7
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import ConfluenceEditor from '../src/lib/editor/ConfluenceEditor.svelte';
import ConfluencePageView from '../src/lib/editor/ConfluencePageView.svelte';
import { diagramDrawing, diagramPart, diagramPaths, drawioPages, exact, hasDiagrams, mermaidText, splitStorage, type DiagramPreview } from '../src/lib/editor/confluence-storage';
import { stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import { settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

// Pele and DOMPurify are doubles here, as in markdown-diagram.test.ts: DOMPurify cannot sanitise SVG under
// happy-dom. The real library is checked by diagram-pele.test.ts under jsdom.
vi.mock('pele', () => ({
  render: (text: string) => {
    if (text.startsWith('this is not')) throw Object.assign(new Error('syntax'), { code: 'syntax' });
    return { svg: '<svg xmlns="http://www.w3.org/2000/svg"><g><text>B</text></g></svg>' };
  },
}));
vi.mock('dompurify', () => ({
  default: {
    sanitize: (svg: string) => {
      const template = document.createElement('template');
      template.innerHTML = svg;
      return template.content;
    },
  },
}));

beforeAll(loadWindowCatalogue);
const t = (id: string) => stripIsolates(rawT(id));

const SAMPLE = readFileSync(join(__dirname, 'fixtures', 'confluence-storage', '31-mermaid-cloud.xhtml'), 'utf8');
const PAGE_PATH = 'Space/Architecture.confluence.xhtml';
const unnamed = (n: number) => `Page ${n}`;
const macro = (name: string, params: Record<string, string>) =>
  `<ac:structured-macro ac:name="${name}">${Object.entries(params)
    .map(([k, v]) => `<ac:parameter ac:name="${k}">${v}</ac:parameter>`)
    .join('')}</ac:structured-macro>`;

describe('SM-CE-DG-1 — which parts are diagrams', () => {
  it('every macro of the sample is a Mermaid diagram named by its filename', () => {
    const kept = splitStorage(SAMPLE).filter((p) => p.kind === 'kept');
    const parts = kept.map((p) => diagramPart(p.raw));
    expect(parts).toHaveLength(8);
    expect(parts[0]).toEqual({ kind: 'mermaid', name: 'asxcd fve' });
    expect(parts[1]).toEqual({ kind: 'mermaid', name: 'asxxsaxsxs' });
    expect(hasDiagrams(SAMPLE)).toBe(true);
  });

  it.each([
    ['mermaid-cloud', { filename: ' A ' }, { kind: 'mermaid', name: 'A' }],
    ['Mermaid-Macro', { name: 'B' }, { kind: 'mermaid', name: 'B' }],
    ['drawio', { diagramName: 'Flow' }, { kind: 'drawio', name: 'Flow' }],
    ['inc-drawio', { diagramName: 'Flow', name: 'other' }, { kind: 'drawio', name: 'Flow' }],
    ['DRAWIO', { filename: 'F', diagramName: 'G' }, { kind: 'drawio', name: 'F' }],
    ['mermaid-cloud', { filename: 'a &amp; b' }, { kind: 'mermaid', name: 'a & b' }],
  ])('%s %j → %j', (name, params, want) => {
    expect(diagramPart(macro(name, params))).toEqual(want);
  });

  it.each([
    ['jira', macro('jira', { filename: 'x' })],
    ['no name parameter', macro('mermaid-cloud', { revision: '1' })],
    ['a paragraph', '<p>mermaid</p>'],
    ['two elements', macro('drawio', { diagramName: 'a' }) + macro('drawio', { diagramName: 'b' })],
  ])('%s is not a diagram', (_n, raw) => {
    expect(diagramPart(raw)).toBeNull();
  });
});

describe('SM-CE-DG-2 — where the diagram is', () => {
  it('a Mermaid diagram is the attachment of its name beside the page; a slash becomes ∕', () => {
    expect(diagramPaths(PAGE_PATH, { kind: 'mermaid', name: 'plan/phase' })).toEqual(['Space/Architecture/plan∕phase']);
  });
  it('a draw.io diagram tries the bare name, then .drawio, then .png', () => {
    expect(diagramPaths(PAGE_PATH, { kind: 'drawio', name: 'Flow' })).toEqual(['Space/Architecture/Flow', 'Space/Architecture/Flow.drawio', 'Space/Architecture/Flow.png']);
  });
});

describe('SM-CE-DG-3 — Mermaid text', () => {
  it.each([
    ['flowchart LR\nA-->B', 'flowchart LR\nA-->B'],
    ['{"diagram":"graph TD; A-->B","version":3}', 'graph TD; A-->B'],
    ['{"meta":{"title":"x"},"data":[{"code":"%%{init: {}}%%\\nsequenceDiagram\\nA->>B: hi"}]}', '%%{init: {}}%%\nsequenceDiagram\nA->>B: hi'],
    ['{"title":"Flow","x":"stateDiagram-v2\\n[*] --> A"}', 'stateDiagram-v2\n[*] --> A'],
  ])('%j → %j', (text, want) => {
    expect(mermaidText(text)).toBe(want);
  });
  it.each(['{"title":"no diagram here"}', '{not json', '   '])('%j holds no Mermaid text', (text) => {
    expect(mermaidText(text)).toBeNull();
  });
});

describe('SM-CE-DG-4 — draw.io', () => {
  const mermaid = { kind: 'mermaid' as const, name: 'm' };
  const drawio = { kind: 'drawio' as const, name: 'd' };
  it('a diagram preview is drawn with its xml and pages', () => {
    expect(diagramDrawing(drawio, { kind: 'diagram', xml: '<mxfile/>', pages: ['One'] }, unnamed)).toEqual({ kind: 'drawio', xml: '<mxfile/>', pages: ['One'] });
  });
  it('a text preview starting <mxfile is drawn with its <diagram> names, "Page <n>" for one without', () => {
    const xml = '  <mxfile><diagram name="Overview" id="a"></diagram><diagram id="b"></diagram></mxfile>';
    expect(drawioPages(xml, unnamed)).toEqual(['Overview', 'Page 2']);
    expect(diagramDrawing(drawio, { kind: 'text', text: xml }, unnamed)).toEqual({ kind: 'drawio', xml, pages: ['Overview', 'Page 2'] });
  });
  it('an image preview is shown as the image', () => {
    expect(diagramDrawing(drawio, { kind: 'image', media_type: 'image/png', bytes_b64: 'AA==' }, unnamed)).toEqual({ kind: 'image', mediaType: 'image/png', bytes: 'AA==' });
  });
  it('a Mermaid diagram reads text only; other text is not a draw.io diagram', () => {
    expect(diagramDrawing(mermaid, { kind: 'image', media_type: 'image/png', bytes_b64: 'AA==' }, unnamed)).toBeNull();
    expect(diagramDrawing(drawio, { kind: 'text', text: 'flowchart LR' }, unnamed)).toBeNull();
  });
});

// ---- The editor and the reading view ----

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

/** A fake `files.preview` over a map of paths; a path not in it is not found. */
function files(map: Record<string, DiagramPreview>) {
  const asked: string[] = [];
  const readFile = async (path: string): Promise<DiagramPreview | null> => {
    asked.push(path);
    return map[path] ?? null;
  };
  return { asked, readFile };
}

async function open(component: unknown, props: Record<string, unknown>): Promise<HTMLElement> {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(component as never, { target, props: props as never });
  for (let i = 0; i < 5; i++) {
    await settle();
    flushSync();
  }
  return target;
}

const SVG_PREFIX = 'Space/Architecture/';

describe('SM-CE-DG-5 — the editor draws the sample and writes it back unchanged', () => {
  it('each Mermaid macro is drawn in its locked block; the page is written back byte for byte', async () => {
    const map: Record<string, DiagramPreview> = {};
    for (const name of ['asxcd fve', 'asxxsaxsxs', 'flow one', 'sequence', 'states', 'entity map', 'timeline 2026', 'plan∕phase']) map[SVG_PREFIX + name] = { kind: 'text', text: 'flowchart LR\nA-->B' };
    map[SVG_PREFIX + 'asxxsaxsxs'] = { kind: 'text', text: '{"diagram":"graph TD; A-->B","version":3}' };
    const { readFile, asked } = files(map);
    const changes: string[] = [];
    const debug = vi.spyOn(console, 'debug').mockImplementation(() => {});
    const target = await open(ConfluenceEditor, { value: SAMPLE, label: 'Architecture', pagePath: PAGE_PATH, readFile, onchange: (s: string) => changes.push(s) });
    expect(asked).toHaveLength(8);
    const figures = target.querySelectorAll('.kept-diagram figure.diagram svg');
    expect(figures).toHaveLength(8);
    expect(target.querySelector('.diagram-unavailable')).toBeNull();
    expect(changes).toEqual([]);
    expect(exact(SAMPLE)).toBe(true);
    // SM-CE-DG-6: the outcome is logged, never the name or the text.
    expect(debug).toHaveBeenCalledWith('screens.confluence_diagram', { kind: 'mermaid', outcome: 'drawn' });
    expect(JSON.stringify(debug.mock.calls)).not.toContain('asxcd');
  });
});

describe('SM-CE-DG-6 — when it cannot be drawn', () => {
  it.each([
    ['no file', {}, 'no_file'],
    ['no Mermaid text', { [SVG_PREFIX + 'A']: { kind: 'text', text: '{"title":"x"}' } }, 'no_text'],
    ['an unreadable preview kind', { [SVG_PREFIX + 'A']: { kind: 'none' } }, 'no_text'],
    ['a draw failure', { [SVG_PREFIX + 'A']: { kind: 'text', text: 'this is not a diagram' } }, 'failed'],
  ])('%s: the words stay with the line, and the page opens', async (_n, map, outcome) => {
    const debug = vi.spyOn(console, 'debug').mockImplementation(() => {});
    const page = `<p>Before.</p>${macro('mermaid-cloud', { filename: 'A', revision: '1' })}<p>After.</p>`;
    const target = await open(ConfluenceEditor, { value: page, label: 'P', pagePath: PAGE_PATH, readFile: files(map as Record<string, DiagramPreview>).readFile });
    const block = target.querySelector('[data-ordin-kept-storage]') as HTMLElement;
    expect(block.textContent).toContain('A 1');
    expect(block.querySelector('.diagram-unavailable')?.textContent).toBe(t('editor-diagram-unavailable'));
    expect(target.textContent).toContain('After.');
    expect(debug).toHaveBeenCalledWith('screens.confluence_diagram', { kind: 'mermaid', outcome });
  });
});

describe('SM-CE-DG-4 — draw.io in the editor', () => {
  it('a drawio macro whose file is only Flow.drawio is drawn by the draw.io viewer', async () => {
    const page = macro('drawio', { diagramName: 'Flow' });
    const { readFile, asked } = files({ [SVG_PREFIX + 'Flow.drawio']: { kind: 'diagram', xml: '<mxfile><diagram name="One"/></mxfile>', pages: ['One', 'Two'] } });
    vi.spyOn(console, 'debug').mockImplementation(() => {});
    const target = await open(ConfluenceEditor, { value: page, label: 'P', pagePath: PAGE_PATH, readFile });
    expect(asked).toEqual([SVG_PREFIX + 'Flow', SVG_PREFIX + 'Flow.drawio']);
    expect(target.querySelector('.kept-diagram iframe')).not.toBeNull();
  });
  it('a .png is shown as the image', async () => {
    const page = macro('drawio', { diagramName: 'Flow' });
    vi.spyOn(console, 'debug').mockImplementation(() => {});
    const target = await open(ConfluenceEditor, { value: page, label: 'P', pagePath: PAGE_PATH, readFile: files({ [SVG_PREFIX + 'Flow.png']: { kind: 'image', media_type: 'image/png', bytes_b64: 'AA==' } }).readFile });
    expect(target.querySelector('.kept-diagram img')?.getAttribute('src')).toBe('data:image/png;base64,AA==');
  });
});

describe('SM-CE-DG-7 — the reading view', () => {
  it('draws the sample diagrams in place, not editable', async () => {
    const map: Record<string, DiagramPreview> = {};
    for (const name of ['asxcd fve', 'asxxsaxsxs', 'flow one', 'sequence', 'states', 'entity map', 'timeline 2026', 'plan∕phase']) map[SVG_PREFIX + name] = { kind: 'text', text: 'graph TD\nA-->B' };
    vi.spyOn(console, 'debug').mockImplementation(() => {});
    const target = await open(ConfluencePageView, { source: SAMPLE, label: 'Architecture', pagePath: PAGE_PATH, readFile: files(map).readFile });
    expect(target.querySelectorAll('.kept-diagram figure.diagram svg')).toHaveLength(8);
    expect(target.querySelector('[contenteditable="true"]')).toBeNull();
    expect(target.textContent).toContain('Notes after diagram 3.');
  });
});
