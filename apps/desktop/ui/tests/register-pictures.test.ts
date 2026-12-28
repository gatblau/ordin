// The layout of the architecture pictures, without a window (ScreensModule.md SM-RG-21, SM-RG-23, SM-RG-30).
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-21
// spec: ordin-desktop/components/ScreensModule#SM-RG-23
import { describe, expect, it, onTestFinished, vi } from 'vitest';

import type { PatternLink, PatternRole } from '../src/lib/service-api/register.gen';
import { APPLICATION, GRID, nextFree, patternPicture, places } from '../src/lib/views/register/pattern-picture';
import type { LineRow, ViewLink, ViewNode } from '../src/lib/views/register/planning-model';
import type { Picture, PictureLine } from '../src/lib/views/register/picture';
import { drawioOf, drawPicture, pngOf, type Shot } from '../src/lib/views/register/picture-files';
import { fileNameOf } from '../src/lib/views/register/register-model';
import { arrange, outcomeWords, replacedBy, targetPicture } from '../src/lib/views/register/target-picture';

const pattern = { id: 'p', name: 'Web app', status: 'active' as const };
const role = (id: string, more: Partial<PatternRole> = {}): PatternRole => ({ id, pattern: 'p', name: id, required: true, expects: 'it_component', ...more });
const link = (from: string | null, to: string | null, more: Partial<PatternLink> = {}): PatternLink => ({ id: `${from}-${to}`, pattern: 'p', from, to, link: 'calls', ...more });
/** Whether a line runs through the inside of a block it does not join. */
const crosses = (p: Picture, l: PictureLine): boolean => p.blocks.some((b) => b.key !== l.from && b.key !== l.to && l.points.slice(1).some((q, n) => {
  const o = l.points[n] as [number, number];
  return Math.min(o[0], q[0]) < b.x + b.width && Math.max(o[0], q[0]) > b.x && Math.min(o[1], q[1]) < b.y + b.height && Math.max(o[1], q[1]) > b.y;
}));

describe('the layout of a pattern', () => {
  it('stands blocks by their distance from the application, and the unconnected ones last', () => {
    const { cells, apart } = places([APPLICATION, 'a', 'b', 'c', 'd'].map((key) => ({ key, name: key, place: null })), [{ from: APPLICATION, to: 'a' }, { from: 'b', to: 'a' }, { from: 'c', to: APPLICATION }]);
    expect(['a', 'b', 'c', 'd', APPLICATION].map((k) => cells.get(k)?.column)).toEqual([1, 2, 1, 3, 0]);
    expect(apart).toBe(3);
  });

  it('keeps a stored place, moves the other block down, and leaves the rest where they are', () => {
    const blocks = [APPLICATION, 'a', 'b', 'c'].map((key) => ({ key, name: key, place: null as { column: number; row: number } | null }));
    const links = [{ from: APPLICATION, to: 'a' }, { from: APPLICATION, to: 'b' }];
    const before = places(blocks, links).cells;
    const cellOfA = before.get('a') as { column: number; row: number };
    const after = places(blocks.map((b) => (b.key === 'c' ? { ...b, place: cellOfA } : b)), links).cells;
    expect(after.get('c')).toEqual(cellOfA);
    expect(after.get('a')).not.toEqual(cellOfA);
    expect(after.get(APPLICATION)).toEqual(before.get(APPLICATION));
    expect(new Set([...after.values()].map((p) => `${p.column},${p.row}`)).size).toBe(4);
  });

  it('gives the same picture whatever order the records come in', () => {
    const roles = ['a', 'b', 'c', 'd'].map((r) => role(r));
    const links = [link(null, 'a'), link(null, 'b'), link('a', 'c'), link('b', 'c')];
    expect(patternPicture({ pattern, roles: [...roles].reverse(), links: [...links].reverse() })).toEqual(patternPicture({ pattern, roles, links }));
  });

  it('goes round the blocks a connection does not join, in at most two bends where it can', () => {
    // Three in a row: the line from the first to the last cannot be straight.
    const roles = [role('a', { place: { column: 1, row: 0 } }), role('b', { place: { column: 2, row: 0 } })];
    const p = patternPicture({ pattern: { ...pattern, application_place: { column: 0, row: 0 } }, roles, links: [link(null, 'b')] });
    expect(p.lines[0]?.points).toHaveLength(4);
    expect(crosses(p, p.lines[0] as PictureLine)).toBe(false);
  });

  it('crosses no block and stays in the picture with 50 blocks and 200 connections', () => {
    const roles = Array.from({ length: 50 }, (_, n) => role(`r${n}`, n % 3 === 0 ? { place: { column: (n * 7) % 8, row: (n * 5) % 9 } } : {}));
    const links = Array.from({ length: 200 }, (_, n) => link(n % 11 === 0 ? null : `r${(n * 13) % 50}`, `r${(n * 29 + 7) % 50}`, { id: `l${n}` })).filter((l) => l.from !== l.to);
    const p = patternPicture({ pattern, roles, links });
    expect(p.lines.filter((l) => crosses(p, l)).map((l) => l.key)).toEqual([]);
    expect(p.lines.every((l) => l.points.every(([x, y]) => x >= 0 && y >= 0 && x <= p.width && y <= p.height))).toBe(true);
    expect(new Set([...p.cells.values()].map((c) => `${c.column},${c.row}`)).size).toBe(51);
  });

  it('draws two connections of the same blocks apart', () => {
    const p = patternPicture({ pattern, roles: [role('a')], links: [link(null, 'a'), link('a', null)] });
    expect(p.lines[0]?.points[0]?.[1]).not.toBe(p.lines[1]?.points[0]?.[1]);
    expect(p.lines[0]?.at).not.toEqual(p.lines[1]?.at);
  });

  it('moves over a taken cell and stops at the edge of the grid', () => {
    const cells = new Map([['a', { column: 0, row: 0 }], ['b', { column: 1, row: 0 }]]);
    expect(nextFree(cells, 'a', { column: 0, row: 0 }, { column: 1, row: 0 })).toEqual({ column: 2, row: 0 });
    expect(nextFree(cells, 'a', { column: 0, row: 0 }, { column: -1, row: 0 })).toBeNull();
    expect(nextFree(cells, 'a', { column: GRID - 1, row: 0 }, { column: 1, row: 0 })).toBeNull();
  });
});

describe('the layout of a target', () => {
  const node = (key: string, more: Partial<ViewNode> = {}): ViewNode => ({ key, id: key, name: key, core_type: 'application', line: `l-${key}`, outcome: 'keep', status: 'planned', today: true, target: true, context: false, ...more });
  const joined = (from: string, to: string, more: Partial<ViewLink> = {}): ViewLink => ({ from, to, kind: 'uses', relation: null, today: true, target: true, assumed: false, ...more });

  it('puts items in three columns, those with a line first and linked ones close', () => {
    const nodes = [node('near', { context: true, line: null, outcome: null }), node('a'), node('b'), node('x', { core_type: 'it_component' }), node('y', { core_type: 'data_object' }), node('g', { core_type: 'platform' }), node('o', { core_type: 'objective' })];
    const columns = arrange(nodes, [joined('a', 'y'), joined('b', 'x')]);
    expect(columns[0]).toEqual(['o']);
    expect(columns[1]?.at(-1)).toBe('near');
    expect([...(columns[1] ?? [])].sort()).toEqual(['a', 'b', 'g', 'near']);
    const [app, tech] = [columns[1] ?? [], columns[2] ?? []];
    expect(Math.sign(app.indexOf('a') - app.indexOf('b'))).toBe(Math.sign(tech.indexOf('y') - tech.indexOf('x')));
  });

  it('names what a new item replaces, and what it takes over', () => {
    const row = { line: 'l1', name: 'Billing', outcome: 'replace', replacement: { id: 'hub', name: 'Billing hub', core_type: 'application' } } as unknown as LineRow;
    const nodes = [node('old', { name: 'Billing', outcome: 'replace', target: false }), node('hub', { name: 'Billing hub', outcome: 'replace', today: false }), node('shop')];
    const links = [joined('shop', 'old', { target: false }), joined('shop', 'hub', { today: false, assumed: true })];
    const replaces = replacedBy([row]);
    expect(nodes.map((n) => outcomeWords(n, replaces).replace(/[\u2068\u2069]/g, ''))).toHaveLength(3);
    const [today, target, both] = (['today', 'target', 'both'] as const).map((s) => targetPicture(nodes, links, [row], s)) as [Picture, Picture, Picture];
    const where = (p: Picture, key: string) => { const b = p.blocks.find((x) => x.key === key); return b === undefined ? null : [b.x, b.y]; };
    expect([where(today, 'hub'), where(target, 'old')]).toEqual([null, null]);
    expect(where(today, 'shop')).toEqual(where(target, 'shop'));
    expect(where(both, 'hub')).toEqual(where(target, 'hub'));
    expect(both.blocks.filter((b) => b.dashed).map((b) => b.key)).toEqual(['old']);
    expect(both.blocks.filter((b) => b.double).map((b) => b.key)).toEqual(['hub']);
    expect(target.lines.map((l) => l.style)).toEqual(['dashed']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-30
  it('lays out 150 items and 400 links well within the time a picture has', () => {
    const types = ['application', 'it_component', 'business_capability'] as const;
    const nodes = Array.from({ length: 150 }, (_, n) => node(`n${n}`, { core_type: types[n % 3], context: n % 4 === 0 }));
    const links = Array.from({ length: 400 }, (_, n) => joined(`n${(n * 17) % 150}`, `n${(n * 31 + 1) % 150}`));
    const start = performance.now();
    const p = targetPicture(nodes, links, [], 'both');
    expect(performance.now() - start).toBeLessThan(200);
    expect(p.blocks).toHaveLength(150);
  });
});

describe('a picture as a file', () => {
  const shotOf = (name: string, picture: Picture): Shot => ({ name, picture, keys: { shapes: [{ form: 'square', word: 'Service' }], lines: [{ style: 'dashed', word: 'calls' }] } });
  const parts = (xml: string, name: string): Record<string, string>[] => [...xml.matchAll(new RegExp(`<${name} ([^>]*?)/?>`, 'g'))].map((m) => Object.fromEntries([...(m[1] as string).matchAll(/([A-Za-z]+)="([^"]*)"/g)].map((a) => [a[1] as string, a[2] as string])));
  const small = (): Picture => patternPicture({ pattern, roles: [role('a', { name: 'Orders & <b>stock</b>' }), role('b')], links: [link(null, 'a', { label: 'asks "now"' }), link('a', 'b')] });

  // Scenario: Happy path — a draw.io file that can be worked on
  // Scenario: Edge case — a name with characters of XML and of paths
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  it('is a draw.io page with a shape for each block and a line joined to its two shapes', () => {
    const picture = small();
    const xml = drawioOf(shotOf('R&D <core> / phase 1', picture));
    const cells = parts(xml, 'mxCell');
    const shapes = cells.filter((c) => c.vertex === '1' && c.id?.startsWith('shape-'));
    const lines = cells.filter((c) => c.edge === '1');
    expect([shapes.length, lines.length]).toEqual([picture.blocks.length, picture.lines.length]);
    const ids = new Set(shapes.map((c) => c.id));
    expect(lines.every((l) => ids.has(l.source) && ids.has(l.target) && l.source !== l.target)).toBe(true);
    expect(new Set(cells.map((c) => c.id)).size).toBe(cells.length);
    expect(parts(xml, 'diagram')[0]?.name).toBe('R&amp;D &lt;core&gt; / phase 1');
    // A label is HTML in an attribute, so its own words are escaped twice and cannot become markup.
    expect(xml).toContain('Orders &amp;amp; &amp;lt;b&amp;gt;stock');
    expect(xml).not.toMatch(/&(?!amp;|lt;|gt;|quot;)/);
    expect(xml).not.toMatch(/[\u2066-\u2069]/);
    const pipe = { ...picture, blocks: picture.blocks.map((b) => ({ ...b, form: 'pipe' as const })) };
    for (const c of parts(drawioOf(shotOf('Pipes', pipe)), 'mxCell').filter((x) => x.vertex === '1' && x.id?.startsWith('shape-'))) expect(c.style).toContain('direction=south;anchorPointDirection=0;');
    for (const b of picture.blocks) expect(xml).not.toContain(`"${b.key}"`);
    expect(xml).not.toMatch(/<script|https?:|image=/);
    expect(fileNameOf('R&D <core> / phase 1 · Main: a|b')).toBe('R&D -core- - phase 1 · Main- a-b');
  });

  // Scenario: Edge case — a dark theme and a small zoom
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  it('is a PNG on white at 2 pixels a unit, and smaller where a side would pass 8,000', () => {
    vi.stubGlobal('Path2D', class {});
    onTestFinished(() => { vi.unstubAllGlobals(); });
    const canvas = (answer = 'data:image/png;base64,AAAA') => {
      const calls: [string, unknown[]][] = [];
      const ctx = new Proxy({ fillStyle: '' } as Record<string, unknown>, {
        get: (o, k: string) => (k in o ? o[k] : (...a: unknown[]) => { calls.push([k, k === 'fillRect' ? [o.fillStyle, ...a] : a]); return k === 'measureText' ? { width: String(a[0]).length * 6 } : undefined; }),
        set: (o, k: string, v) => { o[k] = v; return true; },
      });
      return { calls, el: { width: 0, height: 0, getContext: () => ctx, toDataURL: () => answer } as unknown as HTMLCanvasElement };
    };
    const picture = small();
    const one = canvas();
    expect(pngOf(shotOf('Web app', picture), one.el)).toBe('AAAA');
    expect(one.el.width).toBe((picture.width + 32) * 2);
    expect(one.calls.find(([k]) => k === 'fillRect')?.[1].slice(0, 3)).toEqual(['#ffffff', 0, 0]);
    const said = one.calls.filter(([k]) => k === 'fillText').map(([, a]) => String(a[0])).join('|');
    for (const word of ['b', 'Service', 'calls']) expect(said).toContain(word);
    const wide = canvas();
    drawPicture(wide.el, shotOf('Wide', { ...picture, width: 20_000 }));
    expect(wide.el.width).toBe(8000);
    expect(pngOf(shotOf('Web app', picture), canvas('data:,').el)).toBeNull();
    expect(pngOf(shotOf('Web app', picture), { getContext: () => null } as unknown as HTMLCanvasElement)).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  it('is written within 2 seconds with 150 blocks and 400 connections', () => {
    const roles = Array.from({ length: 149 }, (_, n) => role(`r${n}`));
    const links = Array.from({ length: 400 }, (_, n) => link(`r${(n * 13) % 149}`, `r${(n * 29 + 7) % 149}`, { id: `l${n}` })).filter((l) => l.from !== l.to);
    const picture = patternPicture({ pattern, roles, links });
    const start = performance.now();
    const xml = drawioOf(shotOf('Large', picture));
    expect(performance.now() - start).toBeLessThan(2000);
    expect(parts(xml, 'mxCell').filter((c) => c.edge === '1')).toHaveLength(picture.lines.length);
  });
});
