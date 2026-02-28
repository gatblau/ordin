// @vitest-environment happy-dom
// Mermaid diagrams drawn in Markdown, reader side (ScreensModule.md SM-MM-1 to SM-MM-8, SM-MM-10; Pele since
// the amendment of 2026-02-28). The library is replaced by a test double here; everything around it — the
// lazy load, the queue, the limits, DOMPurify, the theme and the figure — is the real code. The real Pele and
// DOMPurify are checked under jsdom in `diagram-pele.test.ts`, and in the window by the journey of plan 21, Phase 5.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import { parseMarkdown } from '../src/lib/blocks/markdown';
import MarkdownView from '../src/lib/blocks/MarkdownView.svelte';
import PreviewPane from '../src/lib/blocks/PreviewPane.svelte';
import Message from '../src/lib/blocks/kinds/Message.svelte';
import Knowledge from '../src/lib/views/fixed/Knowledge.svelte';
import { ok, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { loadWindowCatalogue } from './support/ssr';
import { backendWith, WS } from './fixed-support';

const lib = vi.hoisted(() => {
  const state = {
    loads: 0,
    /** The options of every drawing. */
    options: [] as Record<string, unknown>[],
    rendered: [] as string[],
    /** Every DOMPurify call: the SVG it was given and its settings. */
    purified: [] as { svg: string; config: unknown }[],
    /** What the double's render answers for a text; the default draws a labelled box per text. */
    render: (text: string): { svg: string } => ({ svg: `<svg xmlns="http://www.w3.org/2000/svg"><g><text>${text.includes('A-->C') ? 'C' : 'B'}</text></g></svg>` }),
  };
  return state;
});

vi.mock('pele', () => {
  lib.loads++;
  return {
    render: (text: string, options: Record<string, unknown>) => {
      lib.options.push(options);
      if (text.startsWith('not a diagram')) throw Object.assign(new Error(`Syntax error near ${text}`), { code: 'syntax' });
      if (text.startsWith('too big')) throw Object.assign(new Error(`Over the limit: ${text}`), { code: 'limit' });
      lib.rendered.push(text);
      return lib.render(text);
    },
  };
});

// DOMPurify cannot sanitise SVG under happy-dom (it drops the root or its children), so it is a double here
// that records each call and marks its output. Its real behaviour with these settings was checked in
// Chromium (plan 21 Trail, Phase 2) and is checked again by the Phase 5 journey.
vi.mock('dompurify', () => ({
  default: {
    sanitize: (svg: string, config: unknown) => {
      lib.purified.push({ svg, config });
      // The double parses with a template, as tests may; the screens' own source never builds markup from text.
      const template = document.createElement('template');
      template.innerHTML = svg.replace('<svg ', '<svg data-purified="yes" ');
      return template.content;
    },
  },
}));

beforeAll(loadWindowCatalogue);

const DIAGRAM = '```mermaid\nflowchart TD; A-->B\n```';
let parts: ReturnType<typeof mount>[] = [];
let warn: ReturnType<typeof vi.spyOn>;

beforeEach(() => {
  warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
  // SM-MM-6: nothing leaves the machine — any fetch or XMLHttpRequest fails the test.
  vi.stubGlobal('fetch', () => {
    throw new Error('fetch was called');
  });
  vi.stubGlobal('XMLHttpRequest', function NoRequest() {
    throw new Error('XMLHttpRequest was called');
  });
});
afterEach(() => {
  for (const p of parts) void unmount(p);
  parts = [];
  document.body.innerHTML = '';
  document.documentElement.removeAttribute('data-theme');
  vi.unstubAllGlobals();
  vi.useRealTimers();
  warn.mockRestore();
  lib.rendered.length = 0;
  lib.options.length = 0;
  lib.purified.length = 0;
});

function place(component: unknown, props: Record<string, unknown>): HTMLElement {
  const target = document.createElement('div');
  document.body.append(target);
  parts.push(mount(component as never, { target, props: props as never }));
  flushSync();
  return target;
}

async function drawn(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    await settle();
    flushSync();
  }
}

const markdownPreview = (text: string) => ({ preview: { kind: 'text', text, markdown: true, truncated: false }, label: 'design.md', onDocumentPage: true });

describe('SM-MM-6 no diagram, no library', () => {
  // This case runs first: the library, once loaded, stays loaded for the file.
  // spec: ordin-desktop/components/ScreensModule#SM-MM-6
  it('a document without a mermaid block never loads the library', async () => {
    const target = place(PreviewPane, markdownPreview('# Plan\n\n```js\nlet a = 1;\n```\n'));
    await drawn();
    expect(target.querySelector('pre code')?.textContent).toBe('let a = 1;');
    expect(lib.loads).toBe(0);
  });
});

describe('SM-MM-1 what a diagram block is', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MM-1
  it.each([
    ['```mermaid', 'diagram'],
    ['```Mermaid', 'diagram'],
    ['```  MERMAID  title="x"', 'diagram'],
    ['```js', 'code'],
    ['```', 'code'],
    ['```mermaidx', 'code'],
  ])('the fence %s is read as %s', (fence, kind) => {
    const [block] = parseMarkdown(`${fence}\nflowchart TD; A-->B\n\`\`\``, { diagrams: true });
    expect(block).toEqual({ kind, text: 'flowchart TD; A-->B' });
  });

  it('without diagrams asked for, a mermaid block stays code (SM-MM-3)', () => {
    expect(parseMarkdown(DIAGRAM)).toEqual([{ kind: 'code', text: 'flowchart TD; A-->B' }]);
  });
});

describe('SM-MM-2, SM-MM-3 where diagrams are drawn', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MM-2
  it("the document page draws the diagram as a figure labelled Diagram, and no pre holds its text", async () => {
    const target = place(PreviewPane, markdownPreview(`# Plan\n\n${DIAGRAM}\n`));
    await drawn();
    const figure = target.querySelector('figure[role="img"]');
    expect(figure?.getAttribute('aria-label')).toBe('Diagram');
    expect(figure?.querySelector('svg')).not.toBeNull();
    expect([...target.querySelectorAll('pre, code')].some((e) => e.textContent?.includes('flowchart TD'))).toBe(false);
    expect(lib.loads).toBe(1);
    expect(lib.options[0]).toEqual({ links: false, images: false, limit: 50_000, outputLimit: 4_000_000, maxEdges: 5_000, idPrefix: expect.stringMatching(/^ordin-diagram-\d+-$/) });
  });

  // SM-ZM-2: the drawing's width becomes a CSS length, which a zoomed pane scales with its text.
  it('a drawn diagram carries its width as a CSS length, so zoom scales it with the text', async () => {
    const before = lib.render;
    lib.render = () => ({ svg: '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120" viewBox="0 0 320 120"><g><text>B</text></g></svg>' });
    try {
      const target = place(PreviewPane, markdownPreview(`# Plan\n\n${DIAGRAM}\n`));
      await drawn();
      expect(target.querySelector<SVGSVGElement>('figure[role="img"] svg')?.style.inlineSize).toBe('320px');
    } finally {
      lib.render = before;
    }
  });

  it('a js fence on the document page stays code', async () => {
    const target = place(PreviewPane, markdownPreview('```js\nlet a = 1;\n```'));
    await drawn();
    expect(target.querySelector('figure')).toBeNull();
    expect(target.querySelector('pre code')?.textContent).toBe('let a = 1;');
  });

  it.each([
    ['a message', Message, { backend: null, workspaceId: WS, block: { kind: 'message', text: DIAGRAM, attachments: [] } }],
    ['MarkdownView without diagrams', MarkdownView, { source: DIAGRAM }],
  ])('%s keeps a mermaid block as code', async (_name, component, props) => {
    const target = place(component, props);
    await drawn();
    expect(target.querySelector('figure')).toBeNull();
    expect(target.querySelector('pre code')?.textContent).toBe('flowchart TD; A-->B');
  });

  const PAGE = uid('page-flow');
  const view = (extra: Record<string, unknown>) => ({
    page: { id: PAGE, title: 'Order flow', body_markdown: `# Order flow\n\n${DIAGRAM}\n\nAfter the diagram.\n`, last_changed_at: '2026-01-12T10:00:00Z' },
    relative_path: 'knowledge/Order flow.md',
    aliases: [], tags: [], links_in: [], links_out: [], links_truncated: 0, suggestions: [], unregistered_aliases: [], changes: [],
    cites_other_computer: false, read_only: false, past_stale_after: false, pending_update: false,
    ...extra,
  });

  it.each([
    ['a knowledge page', {}],
    ['an adopted page', { adopted_from: 'Finance', read_only: true }],
  ])('%s, when read, draws the diagram and the paragraph after it', async (_name, extra) => {
    const b = await backendWith({ setup: (t) => t.on('knowledge.list', ok({ this_workspace: [], from_other_teams: [], from_agents: [], not_adopted: [] })).on('knowledge.get', ok(view(extra))) });
    const target = place(Knowledge, { backend: b.state, workspaceId: WS, instance: PAGE });
    await drawn();
    const body = target.querySelector('.page-body');
    expect(body?.querySelector('figure[aria-label="Diagram"] svg')).not.toBeNull();
    expect(body?.querySelector('pre')).toBeNull();
    expect(body?.querySelector('p')?.textContent).toBe('After the diagram.');
  });
});

describe('SM-MM-7 when a diagram cannot be drawn', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MM-7
  it('invalid text shows the line and the text as code; the paragraph after it is drawn; the log holds the reason only', async () => {
    const target = place(PreviewPane, markdownPreview('```mermaid\nnot a diagram\n```\n\nThe next paragraph.'));
    await drawn();
    expect(target.textContent).toContain("This diagram can't be drawn. Its text is shown below.");
    expect(target.querySelector('pre code')?.textContent).toBe('not a diagram');
    expect(target.querySelector('figure')).toBeNull();
    expect([...target.querySelectorAll('p')].some((p) => p.textContent === 'The next paragraph.')).toBe(true);
    expect(warn).toHaveBeenCalledWith('screens.mermaid_not_drawn', { reason: 'invalid' });
    expect(JSON.stringify(warn.mock.calls)).not.toContain('not a diagram');
  });

  it('a diagram over a limit is not drawn, with reason too_large, and the next diagram is still drawn', async () => {
    const { drawDiagram } = await import('../src/lib/blocks/mermaid');
    expect(await drawDiagram('too big flowchart')).toEqual({ ok: false, reason: 'too_large' });
    expect((await drawDiagram('flowchart TD; A-->B')).ok).toBe(true);
    expect(warn).toHaveBeenCalledWith('screens.mermaid_not_drawn', { reason: 'too_large' });
    expect(JSON.stringify(warn.mock.calls)).not.toContain('too big flowchart');
  });

  it('each drawing has its own id prefix', async () => {
    const { drawDiagram } = await import('../src/lib/blocks/mermaid');
    await drawDiagram('flowchart TD; A-->B');
    await drawDiagram('flowchart TD; A-->B');
    const [a, b] = lib.options.slice(-2).map((o) => o.idPrefix);
    expect(a).not.toBe(b);
  });

  it('a library that cannot be loaded gives reason load_failed on every diagram', async () => {
    vi.resetModules();
    vi.doMock('pele', () => {
      throw new Error('chunk missing');
    });
    try {
      const { drawDiagram } = await import('../src/lib/blocks/mermaid');
      expect(await drawDiagram('flowchart TD; A-->B')).toEqual({ ok: false, reason: 'load_failed' });
      expect(await drawDiagram('flowchart TD; B-->C')).toEqual({ ok: false, reason: 'load_failed' });
      expect(warn).toHaveBeenCalledWith('screens.mermaid_not_drawn', { reason: 'load_failed' });
    } finally {
      vi.doUnmock('pele');
      vi.resetModules();
    }
  });
});

describe('SM-MM-6 security', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MM-6
  it("every drawing passes through DOMPurify's SVG profile without foreignObject before it reaches the page", async () => {
    const target = place(PreviewPane, markdownPreview('```mermaid\nflowchart TD; A["<script>"]; click A "javascript:alert(1)"\n```'));
    await drawn();
    expect(lib.purified).toHaveLength(1);
    expect(lib.purified[0]?.config).toEqual({ USE_PROFILES: { svg: true, svgFilters: true }, FORBID_TAGS: ['foreignObject'], RETURN_DOM_FRAGMENT: true });
    expect(lib.purified[0]?.svg).toBe(lib.render('flowchart TD; A["<script>"]; click A "javascript:alert(1)"').svg);
    // What the page shows is DOMPurify's output, not the library's.
    expect(target.querySelector('figure svg')?.getAttribute('data-purified')).toBe('yes');
    expect(target.querySelectorAll('script')).toHaveLength(0);
  });

  it('three diagrams are drawn in document order without any request, and the app policy is unchanged', async () => {
    const target = place(PreviewPane, markdownPreview(['```mermaid\nflowchart TD; one\n```', '```mermaid\nflowchart TD; two\n```', '```mermaid\nflowchart TD; three\n```'].join('\n\n')));
    await drawn();
    expect(target.querySelectorAll('figure svg')).toHaveLength(3);
    expect(lib.rendered).toEqual(['flowchart TD; one', 'flowchart TD; two', 'flowchart TD; three']);
    const conf = JSON.parse(readFileSync(join(__dirname, '..', '..', 'tauri.conf.json'), 'utf8')) as { app: { security: { csp: string } } };
    const directive = (name: string) => conf.app.security.csp.split(';').map((d) => d.trim()).find((d) => d.startsWith(`${name} `));
    // The app's two origins are named for the draw.io viewer's sandboxed frame (OrdinDesktop.md, amended February 2026).
    expect(directive('script-src')).toBe("script-src 'self' tauri://localhost http://tauri.localhost");
    expect(directive('connect-src')).toBe('connect-src ipc: http://ipc.localhost');
  });
});

describe('SM-MM-8 theme', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MM-8
  it("when the theme changes to dark, the diagram is drawn again, in colours taken from the app's tokens", async () => {
    document.documentElement.setAttribute('data-theme', 'light');
    const target = place(PreviewPane, markdownPreview(DIAGRAM));
    await drawn();
    expect(target.querySelector('figure svg')).not.toBeNull();
    const drawnBefore = lib.rendered.length;
    document.documentElement.setAttribute('data-theme', 'dark');
    await drawn();
    expect(lib.rendered.length).toBe(drawnBefore + 1);
    // Pele's colours come from CSS variables that MermaidFigure.svelte sets from the theme's tokens (SM-MM-8, amended).
    const figure = readFileSync(join(__dirname, '..', 'src', 'lib', 'blocks', 'MermaidFigure.svelte'), 'utf8');
    for (const name of ['--pele-bg', '--pele-fg', '--pele-muted', '--pele-line', '--pele-surface', '--pele-surface-alt', '--pele-accent', '--pele-border', '--pele-font', '--pele-font-mono']) {
      expect(figure).toMatch(new RegExp(`${name}: var\\(--`));
    }
    expect(target.querySelector('figure svg')).not.toBeNull();
  });
});
