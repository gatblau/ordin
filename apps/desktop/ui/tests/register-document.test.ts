// The register as a PDF, without a window (ScreensModule.md SM-RG-29): what each view writes, and that
// every document keeps to the limits of `register.save_pdf` (ServiceApi.md SVC-RG-6).
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-29
import { beforeAll, describe, expect, it } from 'vitest';

import type { DocPart, DocSection, DocShape, Pattern, PatternRole, ReportAnswer } from '../src/lib/service-api/register.gen';
import { Drawing, section, table, text } from '../src/lib/views/register/doc-parts';
import { patternPicture } from '../src/lib/views/register/pattern-picture';
import { dependencySections, landscapeSections, matrixSections, maturitySections, overlapSections, patternSections, portfolioSections, radarSections, roadmapSections } from '../src/lib/views/register/register-document';
import { capabilitiesOf, dependencyDrawing, landscapeBoxes, radarMarks, radarPlace } from '../src/lib/views/register/view-layouts';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const drill = { tier: 'local' as const, types: [], filters: [], states: [], limit: 0 };
const answer = (...figures: [string, unknown, string?][]): ReportAnswer => ({ tier: 'local', revision: null, truncated: false, figures: figures.map(([key, value, label]) => ({ key, value, label: label ?? key, drill_down: drill })) });
const count = (s: string): number => Array.from(s).length;

/** What `register.save_pdf` refuses, with its sums made in 32 bits as there. */
function wrong(sections: DocSection[]): string[] {
  const out: string[] = [];
  const f = Math.fround;
  const shape = (s: DocShape, w: number, h: number): boolean => {
    const inside = (x: number, y: number): boolean => f(x) >= 0 && f(x) <= f(w) && f(y) >= 0 && f(y) <= f(h);
    if (s.shape === 'box') return s.width >= 0 && s.height >= 0 && inside(s.x, s.y) && inside(f(f(s.x) + f(s.width)), f(f(s.y) + f(s.height))) && s.lines.length <= 4 && s.lines.every((l) => count(l) <= 200);
    if (s.shape === 'line') return s.points.length >= 2 && s.points.length <= 20 && s.points.every(([x, y]) => inside(x, y)) && count(s.label ?? '') <= 80;
    return inside(s.x, s.y) && s.size >= 6 && s.size <= 24 && s.text !== '' && count(s.text) <= 200;
  };
  if (sections.length < 1 || sections.length > 500) out.push(`sections ${sections.length}`);
  for (const s of sections) {
    if (count(s.heading) < 1 || count(s.heading) > 200) out.push('heading');
    if (s.parts.length < 1 || s.parts.length > 20) out.push(`parts ${s.parts.length}`);
    for (const p of s.parts) {
      if (p.part === 'text' && (count(p.text) < 1 || count(p.text) > 20_000)) out.push('text');
      if (p.part === 'table' && (p.columns.length < 1 || p.columns.length > 12 || p.rows.length > 5_000 || ![p.columns, ...p.rows].every((r) => r.length === p.columns.length && r.every((c) => count(c) <= 500)))) out.push('table');
      if (p.part !== 'drawing') continue;
      if (p.width < 1 || p.width > 20_000 || p.height < 1 || p.height > 20_000) out.push(`size ${p.width} × ${p.height}`);
      if (p.shapes.length < 1 || p.shapes.length > 5_000) out.push(`shapes ${p.shapes.length}`);
      if (count(p.says) < 1 || count(p.says) > 2_000) out.push('says');
      const bad = p.shapes.find((x) => !shape(x, p.width, p.height));
      if (bad !== undefined) out.push(JSON.stringify(bad));
    }
  }
  return out;
}
const parts = <K extends DocPart['part']>(sections: DocSection[], kind: K) => sections.flatMap((s) => s.parts).filter((p): p is Extract<DocPart, { part: K }> => p.part === kind);
const boxes = (sections: DocSection[]) => parts(sections, 'drawing').flatMap((d) => d.shapes).filter((s) => s.shape === 'box');
const drawnWords = (sections: DocSection[]): string[] => parts(sections, 'drawing').flatMap((d) => d.shapes).flatMap((s) => (s.shape === 'words' ? [s.text] : s.shape === 'box' ? s.lines : []));

describe('the parts of a PDF', () => {
  it('cuts a table into tables of 11 columns with the row names repeated', () => {
    const got = table(['Row', ...Array.from({ length: 25 }, (_, n) => `C${n + 1}`)], [['A', ...Array.from({ length: 25 }, (_, n) => `${n + 1}`)]]);
    expect(got.map((p) => p.part === 'table' && p.columns)).toEqual([
      ['Row', ...Array.from({ length: 11 }, (_, n) => `C${n + 1}`)], ['Row', ...Array.from({ length: 11 }, (_, n) => `C${n + 12}`)], ['Row', 'C23', 'C24', 'C25'],
    ]);
    expect(got.every((p) => p.part === 'table' && p.rows[0]?.[0] === 'A')).toBe(true);
  });

  it('keeps long texts, long tables and many parts within the limits', () => {
    const all = [
      ...text(['x'.repeat(45_000), null, 'y']), ...table(['a', 'b'], Array.from({ length: 12_000 }, () => ['z'.repeat(900), '1'])),
      ...Array.from({ length: 30 }, () => ({ part: 'text' as const, text: 'one' })),
    ];
    const got = section('H'.repeat(400), all);
    expect(wrong(got)).toEqual([]);
    expect(got.length).toBeGreaterThan(1);
    expect(section('Empty', [])).toEqual([]);
  });

  it('draws nothing outside its drawing', () => {
    const d = new Drawing(100.3, 50.7);
    d.box(-5, 40, 400.77, 90.13, { lines: ['', 'a'.repeat(300)] });
    d.box(76.35, 0, 24.65, 50.7);
    d.line([[-3, 4], [500, 60]]);
    d.words(400, 90, 'long '.repeat(80));
    d.words(10, 10, 'cut to its place', { width: 30 });
    expect(wrong(section('S', [d.part('s')]))).toEqual([]);
    expect(d.shapes.at(-1)).toMatchObject({ text: 'cut …' });
  });
});

describe('the views as a PDF', () => {
  it('draws each capability once inside the one it belongs to, and cuts a large map into drawings', () => {
    const one = (n: number, parent: number | null): [string, unknown, string] => [`c${n}`, { parent: parent === null ? null : `c${parent}`, value: n, applications: Array.from({ length: n % 11 }, (_, a) => ({ id: `a${a}`, name: `App ${a}` })) }, `Capability ${n}`];
    const small = landscapeSections(landscapeBoxes(answer(one(1, null), one(2, 1), one(3, 2))), 'application_count');
    const [outer, , middle] = boxes(small);
    expect(boxes(small).filter((b) => b.lines.length > 0).map((b) => b.lines[0])).toEqual(['Capability 1', 'Capability 2', 'Capability 3']);
    expect(middle).toMatchObject({ x: (outer?.x ?? 0) + 8 });
    const large = landscapeSections(landscapeBoxes(answer(...Array.from({ length: 2_000 }, (_, n) => one(n, n < 5 ? null : n % 5)))), 'application_count');
    expect(wrong(large)).toEqual([]);
    expect(parts(large, 'drawing').length).toBeGreaterThan(1);
    const named = boxes(large).map((b) => b.lines[0]).filter((l) => l?.startsWith('Capability'));
    expect(new Set(named).size).toBe(2_000);
    expect(named).toHaveLength(2_000);
  });

  it('puts the marks of the radar where the screen puts them, and names each in the table', () => {
    const radar = answer(['tools.adopt', [{ id: 'k', name: 'Kafka', movement: 'moved_in', in_use: false }]], ['platforms.hold', [{ id: 'm', name: 'Mainframe' }]], ['ring_none', 3]);
    const got = radarSections(radar, { as_of: '2026-12-26' });
    expect(wrong(got)).toEqual([]);
    const marks = radarMarks(radar);
    const at = marks.map((m) => radarPlace(marks, m));
    boxes(got).forEach((b, n) => {
      expect(b.x + 12 - 120).toBeCloseTo(at[n]?.x ?? 0, 0);
      expect(b.lines).toEqual([String(n + 1)]);
    });
    expect(boxes(got).find((b) => b.dashed)?.lines).toEqual([String((marks.findIndex((m) => m.name === 'Kafka')) + 1)]);
    expect(parts(got, 'table')[0]?.rows.find((r) => r[0] === 'Kafka')?.[4]).toBe('Not in use yet, Moved in');
  });

  it('draws the portfolio with a mark for every criticality, and many in one cell, within the limits', () => {
    const fit = (n: number, criticality: string) => ({ id: `a${n}`, name: `App ${n}`, business_fit: 'excellent', technical_fit: 'excellent', criticality });
    const rows = Array.from({ length: 200 }, (_, n) => fit(n, ['none', 'low', 'medium', 'high', 'mission_critical'][n % 5] ?? 'none'));
    const got = portfolioSections(answer(['invest', { rows }]), '2026-12-28');
    expect(wrong(got)).toEqual([]);
    expect(parts(got, 'drawing')[0]?.shapes.filter((s) => s.shape === 'line')).toHaveLength(200);
    expect(parts(got, 'table')[0]?.rows).toHaveLength(200);
  });

  it('draws both overlap views within the limits, however many there are', () => {
    const named = (n: number, w: string) => ({ id: `${w}${n}`, name: `${w} ${n}` });
    const rows = Array.from({ length: 150 }, (_, n) => named(n, 'Capability'));
    const matrix = overlapSections({ rows, columns: Array.from({ length: 40 }, (_, n) => named(n, 'Family')), count: (row, column) => (row.length + (column ?? '').length) % 6 });
    expect(wrong(matrix)).toEqual([]);
    const ranked = overlapSections({ supported: rows.map((r, n) => ({ ...r, applications: Array.from({ length: 1 + (n % 7) }, (_, a) => named(a, 'App')) })) });
    expect(wrong(ranked)).toEqual([]);
    expect([matrix, ranked].map((got) => parts(got, 'drawing').length)).toEqual([1, 1]);
  });

  it('draws the dependency map with the points of the screen, and lists every link in words', () => {
    const row = (id: string, distance: number) => ({ id, name: id, core_type: 'application', distance, criticality: 'high', single_point_of_failure: id === 'db' });
    const impact = answer(['start', row('a', 0)], ['downstream', { rows: [row('b', 1), row('db', 2)] }], ['upstream', { rows: [] }], ['links', { links: [{ from: 'a', to: 'b', kind: 'depends_on' }, { from: 'b', to: 'db', kind: 'uses' }] }]);
    const drawing = dependencyDrawing(impact, 'a', 'a');
    const got = dependencySections(drawing, 'a');
    expect(wrong(got)).toEqual([]);
    const lines = parts(got, 'drawing')[0]?.shapes.filter((s) => s.shape === 'line') ?? [];
    expect(lines).toHaveLength(2);
    expect(lines[0]?.points).toHaveLength(drawing.links[0]?.points.length ?? 0);
    expect(boxes(got).find((b) => b.lines[0] === 'db')).toMatchObject({ tone: 'danger', lines: ['db', 'Application · High', 'Single point of failure'] });
    expect(parts(got, 'text').at(-1)?.text).toContain('a -> b');
  });

  it('draws a long roadmap in several drawings, with every initiative once', () => {
    const initiative = (n: number) => ({ id: `i${n}`, name: `Initiative ${n}`, start: '2027-01-01', end: '2027-06-30', replaces: [], waits_for: n === 1 ? [{ id: 'i0', name: 'Initiative 0', relation: 'r', start: '2027-01-01', end: '2027-06-30', drawn: true, clash: 'starts_early' as const }] : [],
      elements: Array.from({ length: 6 }, (_, e) => ({ id: `e${n}-${e}`, name: `Item ${e}`, core_type: 'application' as const, lifecycle: [{ phase: 'active' as const, start: '2026-01-01' }, { phase: 'phase_out' as const, start: '2027-03-01' }] })) });
    const lanes = answer(['o1', { initiatives: Array.from({ length: 200 }, (_, n) => initiative(n)) }, 'Growth']).figures;
    const got = roadmapSections({ lanes, all: lanes, from: '2027-01-01', to: '2027-12-31', today: '2027-02-02', markers: [], undated: [{ name: 'Someday' }], isOpen: () => true });
    expect(wrong(got)).toEqual([]);
    expect(parts(got, 'drawing').length).toBeGreaterThan(1);
    const names = drawnWords(got).filter((w) => /^Initiative \d+$/.test(w));
    expect(names).toHaveLength(200);
    expect(new Set(names).size).toBe(200);
    expect(parts(got, 'text').at(-1)?.text).toContain('Someday');
    const dashed = parts(got, 'drawing')[0]?.shapes.filter((s) => s.shape === 'line' && s.style === 'dashed' && s.arrow);
    expect(dashed).toHaveLength(1);
  });

  it('draws the maturity rows with the target, the earlier score and its history in words', () => {
    const got = maturitySections(capabilitiesOf(answer(
      ['p', { maturity_current: 'L2', maturity_target: 'L4', gap: 2, maturity_assessed_on: '2027-03-10', level: 0, trend: [{ date: '2027-01-10', maturity: 'L1' }, { date: '2027-03-10', maturity: 'L2' }] }, 'Payments'],
      ['once', { maturity_current: 'L3', maturity_target: null, gap: null, maturity_assessed_on: '2026-03-03', level: 0, trend: [{ date: '2026-03-03', maturity: 'L3' }] }, 'Reporting'],
      ['not_assessed', [{ id: 'n', name: 'Never scored' }]],
    )));
    expect(wrong(got)).toEqual([]);
    expect(boxes(got).filter((b) => b.form === 'rounded')).toHaveLength(1);
    expect(drawnWords(got).some((w) => w.startsWith('Up from'))).toBe(true);
    expect(drawnWords(got)).toContain('First assessed on 3 March 2026');
    expect(parts(got, 'text')[0]?.text).toContain('Never scored');
  });

  it('writes a pattern as its picture, roles, connections and table', () => {
    const pattern: Pattern = { id: 'p', name: 'Web app', status: 'active' };
    const role = (id: string, more: Partial<PatternRole>): PatternRole => ({ id, pattern: 'p', name: id, required: true, expects: 'it_component', ...more });
    const roles = [role('Page', { block: 'screen' }), role('Store', { block: 'data_store', required: false })];
    const links = [{ id: 'l', pattern: 'p', from: null, to: 'Store', link: 'stores_in' as const }];
    const got = patternSections({ pattern, roles, links, rows: [], names: new Map(), applications: [{ id: 'a', name: 'Shop' }], picture: patternPicture({ pattern, roles, links }) });
    expect(wrong(got)).toEqual([]);
    expect(got.map((s) => s.heading)).toEqual(['Pattern: Web app']);
    expect(new Set(boxes(got).map((b) => b.form)).has('drum')).toBe(true);
    expect(boxes(got).find((b) => b.lines[0] === 'Store')?.dashed).toBe(true);
    expect(parts(got, 'table').map((x) => x.rows.map((r) => r[0]))).toEqual([['Page', 'Store'], ['Shop']]);
    expect(parts(got, 'text').some((x) => x.text.includes('stores data in Store'))).toBe(true);
  });

  it('has nothing to write for an empty view', () => {
    expect(radarSections(null, { as_of: '' })).toEqual([]);
    expect(landscapeSections([], 'application_count')).toEqual([]);
    expect(maturitySections([])).toEqual([]);
    expect(matrixSections({ title: 'A by B', corner: 'A', rows: [], columns: [], cell: () => '' })).toEqual([]);
  });
});
