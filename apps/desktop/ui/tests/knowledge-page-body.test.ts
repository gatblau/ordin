// @vitest-environment happy-dom
// A knowledge page drawn as a formatted page, and which of its links are page links (SM-KN-1). Plan 04,
// FU-089: the page "Paying suppliers" was shown as its Markdown source.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { keptMarkdownLink, pageBlocks } from '../src/lib/views/fixed/wikilinks';
import Knowledge from '../src/lib/views/fixed/Knowledge.svelte';
import { ok, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { loadWindowCatalogue } from './support/ssr';
import { backendWith, WS } from './fixed-support';

// Mermaid cannot draw under happy-dom (plan 21, OA-2): the library and DOMPurify are test doubles here.
vi.mock('pele', () => import('./support/mermaid-double').then((m) => m.peleModule));
vi.mock('dompurify', () => import('./support/mermaid-double').then((m) => m.purifyModule));

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const PAGE = uid('page-paying');
const OTHER = uid('page-day-rates');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();

const view = (body: string, linksOut: unknown[] = []) => ({
  page: { id: PAGE, title: 'Paying suppliers', body_markdown: body, last_changed_at: '2026-01-12T10:00:00Z' },
  relative_path: 'knowledge/Paying suppliers.md',
  aliases: [], tags: [], links_in: [], links_out: linksOut, links_truncated: 0, suggestions: [], unregistered_aliases: [], changes: [],
  cites_other_computer: false, read_only: false, past_stale_after: false, pending_update: false,
});

async function draw(page: ReturnType<typeof view>) {
  const b = await backendWith({ setup: (t) => t.on('knowledge.list', ok({ this_workspace: [], from_other_teams: [], from_agents: [], not_adopted: [] })).on('knowledge.get', ok(page)) });
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(Knowledge as never, { target, props: { backend: b.state, workspaceId: WS, instance: PAGE } as never });
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
  const body = target.querySelector('.page-body');
  if (body === null) throw new Error('no page body');
  const linksOut = target.querySelector('section[aria-labelledby="knowledge-links-out"] ul');
  return { ...b, target, body, linksOut };
}

describe('SM-KN-1 a knowledge page is drawn formatted', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-KN-1
  it('FU-089 — the page Ordin wrote shows a heading and a paragraph, not its source; [Rates](Rates) is words only and not listed', async () => {
    const { body, linksOut } = await draw(view("# Paying suppliers\n\nSupplier invoices are due within 30 days. Kestrel Freight's rate is in [Rates](Rates).\n"));
    expect(clean(body.querySelector('h3')?.textContent)).toBe('Paying suppliers');
    expect(clean(body.querySelector('p')?.textContent)).toBe("Supplier invoices are due within 30 days. Kestrel Freight's rate is in Rates.");
    expect(body.textContent).not.toContain('#');
    expect(body.textContent).not.toContain('](');
    expect(body.querySelectorAll('button, a, .muted-link')).toHaveLength(0);
    expect(linksOut?.children).toHaveLength(0);
  });

  it('Happy path — a Markdown link to a page file and a wiki link are links, paired with links_out in body order', async () => {
    const { body, transport } = await draw(
      view('Intro with **bold** text.\n\n- See [Day rates](Day%20rates.md#Kestrel)\n- And [[Purchasing policy]]\n\n```\n[[Not a link]]\n```\n', [
        { name: 'Day rates', section: 'Kestrel', target: { page_id: OTHER, title: 'Day rates' } },
        { name: 'Purchasing policy' },
      ]),
    );
    expect(clean(body.querySelector('strong')?.textContent)).toBe('bold');
    expect(body.querySelectorAll('li')).toHaveLength(2);
    expect(clean(body.querySelector('pre')?.textContent)).toBe('[[Not a link]]');
    const link = body.querySelector('button.link') as HTMLButtonElement;
    expect(clean(link.textContent)).toBe('Day rates');
    const missing = body.querySelector('.muted-link');
    expect(clean(missing?.textContent)).toBe('Purchasing policy');
    expect(clean(missing?.getAttribute('title'))).toBe('No page called Purchasing policy');
    transport.sent.length = 0;
    link.click();
    await settle();
    expect(transport.sentOf('knowledge.get').map((e) => e.input)).toEqual([{ page_id: OTHER }]);
  });

  it('Edge case — markup in the body stays text', async () => {
    const { body } = await draw(view('<img src=x onerror="alert(1)"> and <b>bold</b>'));
    expect(body.querySelector('img, b')).toBeNull();
    expect(body.textContent).toContain('<img src=x');
  });
});

describe('SM-KN-1 which links are page links (KnowledgeService.md §P)', () => {
  it.each([
    ['Rates', false],
    ['https://example.org/a.md', false],
    ['Day%20rates.md', true],
    ['<Day rates.md>', true],
    ['/team/Rota.md#On%20call', true],
    ['../Outside.md', false],
    ['notes.txt', false],
  ])('a Markdown link to %j is a page link: %s', (dest, kept) => {
    expect(keptMarkdownLink(dest, 'knowledge/Paying suppliers.md')).toBe(kept);
  });

  it('a link in a sub-folder may go up one level and stay under knowledge/', () => {
    expect(keptMarkdownLink('../Rates.md', 'knowledge/team/Page.md')).toBe(true);
  });

  it('wiki links with an empty target or another extension use no links_out entry', () => {
    const blocks = pageBlocks('[[#Local]] ![[Pic.png]] [[A|shown]] `[[B]]`', [{ name: 'A' }], 'knowledge/P.md');
    const para = blocks[0];
    if (para?.kind !== 'paragraph') throw new Error('expected a paragraph');
    const links = para.inlines.filter((i) => i.kind === 'page_link');
    expect(links).toEqual([{ kind: 'page_link', shown: 'shown', link: { name: 'A' } }]);
  });
});

// spec: ordin-desktop/components/ScreensModule#SM-MM-2
describe('SM-MM-2 a knowledge page draws its diagram when read and in Edit', () => {
  it('read: a figure with an svg; Edit: the editor node with an svg, which a click opens', async () => {
    const { target, body } = await draw(view('Intro.\n\n```mermaid\nflowchart TD; A-->B\n```\n'));
    for (let i = 0; i < 4; i++) {
      await settle();
      flushSync();
    }
    expect(body.querySelector('figure[role="img"] svg')).not.toBeNull();
    expect(body.querySelector('pre')).toBeNull();
    const edit = [...target.querySelectorAll('button')].find((b) => clean(b.getAttribute('aria-label') ?? b.textContent) === 'Edit');
    edit?.click();
    for (let i = 0; i < 6; i++) {
      await settle();
      flushSync();
    }
    const node = target.querySelector('.md-surface .diagram-node') as HTMLElement;
    expect(node.querySelector('svg')).not.toBeNull();
    node.click();
    flushSync();
    expect(node.querySelector('textarea')?.value).toBe('flowchart TD; A-->B');
  });
});

// ADR-143: embedded pages drawn in place, and the embeds that are not (SM-KN-OB-1 to SM-KN-OB-3).
describe('SM-KN-OB embedded pages in a knowledge page', () => {
  const RATES = uid('page-supplier-rates');
  const ratesRef = { page_id: RATES, title: 'Supplier rates' };
  const shownEmbed = (over: Record<string, unknown> = {}) => ({ link_index: 0, state: 'shown', target: ratesRef, section: 'Review cycle', body_markdown: 'Rates are reviewed **every quarter**.\n', links_out: [], embeds: [], truncated: false, ...over });
  const withEmbeds = (body: string, linksOut: unknown[], embeds: unknown[]) => ({ ...view(body, linksOut), embeds });
  const embedLink = { name: 'Supplier rates', section: 'Review cycle', target: ratesRef, embed: true };
  const opened = (transport: { sentOf: (c: 'knowledge.get') => Array<{ input: unknown }> }) => transport.sentOf('knowledge.get').map((e) => e.input);

  // spec: ordin-desktop/components/ScreensModule#SM-KN-OB-1
  it('Happy path — an embedded section is drawn in place as a labelled group with Open the page', async () => {
    const { body, transport } = await draw(withEmbeds('Before ![[Supplier rates#Review cycle]] after.\n', [embedLink], [shownEmbed()]));
    const group = body.querySelector('[role="group"]') as HTMLElement;
    expect(clean(group.getAttribute('aria-label'))).toBe('From Supplier rates › Review cycle');
    expect(clean(group.querySelector('strong')?.textContent)).toBe('every quarter');
    // The paragraph ends before the block and a new one starts after it.
    const paras = [...body.children].filter((el) => el.tagName === 'P').map((p) => clean(p.textContent));
    expect(paras).toEqual(['Before', 'after.']);
    expect(group.parentElement).toBe(body);
    transport.sent.length = 0;
    (group.querySelector('button[aria-label="Open the page"]') as HTMLButtonElement).click();
    await settle();
    expect(opened(transport)).toEqual([{ page_id: RATES }]);
  });

  it('a nested embed is drawn one level in, and a cut embed says so with Open the page', async () => {
    const inner = shownEmbed({ section: null, target: { page_id: OTHER, title: 'Day rates' }, body_markdown: 'Inner text.\n' });
    const outer = shownEmbed({ body_markdown: 'Outer text.\n\n![[Day rates]]\n', links_out: [{ name: 'Day rates', target: { page_id: OTHER, title: 'Day rates' }, embed: true }], embeds: [inner], truncated: true });
    const { body } = await draw(withEmbeds('![[Supplier rates#Review cycle]]\n', [embedLink], [outer]));
    const groups = body.querySelectorAll('[role="group"]');
    expect(groups).toHaveLength(2);
    expect(clean(groups[1]?.getAttribute('aria-label'))).toBe('From Day rates');
    expect(groups[0]?.contains(groups[1] as Node)).toBe(true);
    expect(clean(groups[0]?.textContent)).toContain('This part is too long to show here. Open the page to read the rest.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-KN-OB-2
  it('Edge case — a repeated embed is a muted link with its tooltip, and opens the page', async () => {
    const { body, transport } = await draw(withEmbeds('See ![[Supplier rates]] here.\n', [{ name: 'Supplier rates', target: ratesRef, embed: true }], [{ link_index: 0, state: 'repeated', target: ratesRef, links_out: [], embeds: [], truncated: false }]));
    expect(body.querySelector('[role="group"]')).toBeNull();
    const link = body.querySelector('.muted-link') as HTMLButtonElement;
    expect(clean(link.getAttribute('title'))).toBe('Supplier rates is already shown above');
    transport.sent.length = 0;
    link.click();
    await settle();
    expect(opened(transport)).toEqual([{ page_id: RATES }]);
  });

  it.each([
    ['section_missing', 'Owners', 'Supplier rates has no heading called Owners'],
    ['too_deep', null, "Supplier rates isn't shown here. Open it to read it."],
    ['too_many', null, "Supplier rates isn't shown here. Open it to read it."],
  ])('an embed with state %s is a muted link with its tooltip', async (state, section, tip) => {
    const { body } = await draw(withEmbeds('![[Supplier rates]]\n', [{ name: 'Supplier rates', section, target: ratesRef, embed: true }], [{ link_index: 0, state, section, target: ratesRef, links_out: [], embeds: [], truncated: false }]));
    expect(clean(body.querySelector('.muted-link')?.getAttribute('title'))).toBe(tip);
  });

  it('Error case — an embed of a missing page is an unresolved link', async () => {
    const { body } = await draw(withEmbeds('![[Nowhere]]\n', [{ name: 'Nowhere', embed: true }], [{ link_index: 0, state: 'missing', links_out: [], embeds: [], truncated: false }]));
    const missing = body.querySelector('.muted-link') as HTMLElement;
    expect(missing.tagName).toBe('SPAN');
    expect(clean(missing.getAttribute('title'))).toBe('No page called Nowhere');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-KN-OB-3
  it('an image embed stays as its text', async () => {
    const { body } = await draw(withEmbeds('A picture: ![[diagram.png]]\n', [], []));
    expect(clean(body.textContent)).toBe('A picture: ![[diagram.png]]');
    expect(body.querySelector('[role="group"], button')).toBeNull();
  });
});
