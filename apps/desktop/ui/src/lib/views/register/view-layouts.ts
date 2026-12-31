// What the planning views draw, worked out from their reports (ScreensModule.md SM-RG-29): the screen and
// the PDF both draw from these, so they cannot differ. Nothing here reads the register or the window.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-29
import { t } from '../../i18n/fluent';
import type { CoreType, Criticality, Figure, FitLevel, MaturityLevel, ReportAnswer } from '../../service-api/register.gen';
import { curve, type Point } from './picture';
import { dateWords } from './planning-model';
import { cellPoint, FITS, kebab, kindWords, PORTFOLIO, QUADRANTS, RING_EDGES, RINGS, radarPoint, score, treeOrder, TYPE_GROUPS } from './register-model';

const valueOf = <T,>(answer: ReportAnswer | null, key: string): T | undefined => answer?.figures.find((f) => f.key === key)?.value as T | undefined;
export interface Named { id: string; name: string }

// ---- inventory ----

const numberOf = (f: Figure | undefined): number => (typeof f?.value === 'number' ? f.value : 0);
export interface KindCount { type: CoreType; active: number; archived: number; activeFigure?: Figure; archivedFigure?: Figure }
/** The kinds in use in their three groups, and the kinds with nothing yet. */
export function inventoryOf(answer: ReportAnswer | null): { groups: { id: string; cards: KindCount[] }[]; unused: CoreType[] } {
  const at = (type: CoreType, status: string): Figure | undefined => answer?.figures.find((f) => f.key === `${type}.${status}`);
  const count = (type: CoreType): KindCount => {
    const [activeFigure, archivedFigure] = [at(type, 'active'), at(type, 'archived')];
    return { type, active: numberOf(activeFigure), archived: numberOf(archivedFigure), activeFigure, archivedFigure };
  };
  const groups = TYPE_GROUPS.map((g) => ({ id: g.id as string, cards: g.types.map(count) }));
  return {
    groups: groups.map((g) => ({ ...g, cards: g.cards.filter((c) => c.active + c.archived > 0) })).filter((g) => g.cards.length > 0),
    unused: groups.flatMap((g) => g.cards).filter((c) => c.active + c.archived === 0).map((c) => c.type),
  };
}

// ---- landscape map ----

export const COLOURS = ['application_count', 'it_component_count', 'maturity_gap', 'field:criticality'] as const;
export type ColourBy = (typeof COLOURS)[number];
/** The applications a box names; the rest are behind its number. */
export const CHIPS = 8;
export interface CapabilityBox { id: string; name: string; figure: Figure; parent: string | null; value: unknown; applications: Named[] }
export const landscapeBoxes = (answer: ReportAnswer | null): CapabilityBox[] => (answer?.figures ?? []).map((f) => {
  const v = f.value as { parent: string | null; value: unknown; applications?: Named[] };
  return { id: f.key, name: f.label, figure: f, parent: v.parent ?? null, value: v.value, applications: v.applications ?? [] };
});
export const boxesUnder = (boxes: readonly CapabilityBox[], parent: string | null): CapabilityBox[] =>
  boxes.filter((b) => (parent === null ? b.parent === null || !boxes.some((o) => o.id === b.parent) : b.parent === parent));
const MEASURES = { application_count: 'register-count-applications', it_component_count: 'register-count-components', maturity_gap: 'register-gap' } as const;
export function landscapeWords(by: ColourBy, value: unknown): string {
  if (by === 'field:criticality') return typeof value === 'string' ? t(`register-criticality-${kebab(value)}`) : '';
  return typeof value === 'number' ? t(MEASURES[by], { count: value, gap: value }) : t('register-not-assessed');
}
export const colourWords = (by: string): string => t(`register-colour-${kebab(by.replace('field:', ''))}`);

// ---- application portfolio ----

export interface FitRow { id: string; name: string; business_fit: FitLevel | null; technical_fit: FitLevel | null; criticality: Criticality }
export const portfolioRows = (answer: ReportAnswer | null, key: (typeof PORTFOLIO)[number] | 'not_assessed'): FitRow[] => valueOf<{ rows: FitRow[] }>(answer, key)?.rows ?? [];

/** The chart: a grid of the four fits both ways, with room at the left and strips above and below for words. */
const CELL = 100;
export const PORTFOLIO_CHART = { left: 100, head: 20, foot: 60, cell: CELL, size: CELL * FITS.length } as const;
export type PortfolioQuadrant = (typeof PORTFOLIO)[number];
/** Where each quadrant is: columns to the right, rows downwards. */
export const QUADRANT_AT: Readonly<Record<PortfolioQuadrant, readonly [number, number]>> = { invest: [1, 0], migrate: [0, 0], tolerate: [1, 1], eliminate: [0, 1] };
export interface PortfolioMark { n: number; row: FitRow; quadrant: PortfolioQuadrant; x: number; y: number; r: number }
/** The assessed applications, numbered in the order of the quadrants, each at its place in the chart. */
export function portfolioMarks(answer: ReportAnswer | null): PortfolioMark[] {
  const all = PORTFOLIO.flatMap((quadrant) => portfolioRows(answer, quadrant).map((row) => ({ quadrant, row })));
  const cellOf = (row: FitRow): string => `${row.business_fit}.${row.technical_fit}`;
  const total = new Map<string, number>();
  for (const { row } of all) total.set(cellOf(row), (total.get(cellOf(row)) ?? 0) + 1);
  const placed = new Map<string, number>();
  return all.map(({ quadrant, row }, i) => {
    const cell = cellOf(row);
    const n = placed.get(cell) ?? 0;
    placed.set(cell, n + 1);
    const p = cellPoint(n, total.get(cell) ?? 1, CELL);
    const column = FITS.indexOf(row.technical_fit as FitLevel);
    const up = FITS.indexOf(row.business_fit as FitLevel);
    return { n: i + 1, row, quadrant, x: PORTFOLIO_CHART.left + column * CELL + p.x, y: PORTFOLIO_CHART.head + (FITS.length - 1 - up) * CELL + p.y, r: p.r };
  });
}
/** The corners of each criticality's shape on a circle of radius 1; none is the circle itself. */
const SHAPES: Readonly<Record<Criticality, readonly (readonly [number, number])[]>> = {
  none: [],
  low: [[-0.8, -0.8], [0.8, -0.8], [0.8, 0.8], [-0.8, 0.8]],
  medium: [[0, -1], [0.95, 0.75], [-0.95, 0.75]],
  high: [[0, -1], [1, 0], [0, 1], [-1, 0]],
  mission_critical: [[-0.5, -0.87], [0.5, -0.87], [1, 0], [0.5, 0.87], [-0.5, 0.87], [-1, 0]],
};
export const criticalityCorners = (c: Criticality, x: number, y: number, r: number): [number, number][] => SHAPES[c].map(([dx, dy]) => [x + dx * r, y + dy * r]);

// ---- technology radar ----

export const RADAR = 420;
export const radarEdge = (ring: number): number => (RADAR / 2) * (RING_EDGES[ring] ?? 1);
export interface RadarMark { n: number; id: string; name: string; quadrant: number; ring: number; movement: string | null; inUse: boolean }
export function radarMarks(answer: ReportAnswer | null): RadarMark[] {
  const all: Omit<RadarMark, 'n'>[] = [];
  for (const f of answer?.figures ?? []) {
    if (f.key === 'ring_none' || f.key === 'families') continue;
    const [quadrant, ring] = f.key.split('.');
    const q = QUADRANTS.indexOf(quadrant as (typeof QUADRANTS)[number]);
    const r = RINGS.indexOf(ring as (typeof RINGS)[number]);
    for (const row of (f.value as { id: string; name: string; movement?: string; in_use?: boolean }[]) ?? []) {
      all.push({ id: row.id, name: row.name, quadrant: q, ring: r, movement: row.movement ?? null, inUse: row.in_use !== false });
    }
  }
  // Numbered as the legend reads: sector by sector, from the centre outwards, those with no sector last.
  const sector = (m: { quadrant: number }): number => (m.quadrant < 0 ? QUADRANTS.length : m.quadrant);
  return all.sort((a, b) => sector(a) - sector(b) || a.ring - b.ring).map((m, i) => ({ ...m, n: i + 1 }));
}
export function radarPlace(marks: readonly RadarMark[], m: RadarMark): { x: number; y: number } {
  const same = marks.filter((o) => o.quadrant === m.quadrant && o.ring === m.ring);
  return radarPoint(m.quadrant, m.ring, same.indexOf(m), same.length, RADAR);
}
/** A component can have a ring and no quadrant: it has no place on the chart, and the legend says so. */
export function quadrantWords(q: number): string {
  const quadrant = QUADRANTS[q];
  return quadrant === undefined ? t('register-quadrant-none') : t(`register-quadrant-${kebab(quadrant)}`);
}
export const ringWords = (r: number): string => t(`register-ring-${kebab(RINGS[r] ?? '')}`);
export const radarNone = (answer: ReportAnswer | null): number => Number(valueOf(answer, 'ring_none') ?? 0);

// ---- overlap heat map ----

export interface OverlapCell { row: string; column: string | null; count: number; components: Named[] }
export const overlapCapabilities = (answer: ReportAnswer | null): (Named & { parent: string | null })[] => valueOf<{ elements: (Named & { parent: string | null })[] }>(answer, 'rows')?.elements ?? [];
export const overlapCells = (answer: ReportAnswer | null): OverlapCell[] => valueOf<{ cells: OverlapCell[] }>(answer, 'cells')?.cells ?? [];
export function overlapColumns(answer: ReportAnswer | null): { id: string | null; name: string }[] {
  const cells = overlapCells(answer);
  const columns = valueOf<{ elements: Named[]; no_family: boolean }>(answer, 'columns');
  return [...(columns?.elements ?? []).filter((c) => cells.some((x) => x.column === c.id)), ...(columns?.no_family ? [{ id: null, name: t('register-overlap-no-family') }] : [])];
}

// ---- dependency map ----

export interface DependencyRow { id: string; name: string; core_type?: CoreType; distance: number; criticality: string; single_point_of_failure: boolean }
export interface DependencyNode { row: DependencyRow; column: number; x: number; y: number }
export interface DependencyLink { from: string; to: string; kind: string; points: Point[]; words: string }
export const NODE = { width: 220, height: 58, across: 80, down: 14, top: 30 } as const;
export const dependencyStart = (answer: ReportAnswer | null): DependencyRow | null => valueOf<DependencyRow | null>(answer, 'start') ?? null;
export const dependencySide = (answer: ReportAnswer | null, side: 'upstream' | 'downstream'): DependencyRow[] => valueOf<{ rows?: DependencyRow[] }>(answer, side)?.rows ?? [];
export const nodeWords = (r: DependencyRow): string => [...(r.core_type ? [t(`register-type-${kebab(r.core_type)}`)] : []), t(`register-criticality-${kebab(r.criticality)}`)].join(' · ');
export const columnWords = (column: number): string => (column === 0 ? '' : `${t(column < 0 ? 'register-upstream' : 'register-downstream')} · ${t('register-distance', { distance: Math.abs(column) })}`);
/** Columns by signed distance, each centred on the tallest. */
export function dependencyDrawing(answer: ReportAnswer | null, asked: string | undefined, title: string): { nodes: Map<string, DependencyNode>; order: number[]; width: number; height: number; links: DependencyLink[] } {
  const start = dependencyStart(answer);
  const centre: DependencyRow = { id: start?.id ?? asked ?? '', name: title, core_type: start?.core_type, distance: 0, criticality: start?.criticality ?? 'none', single_point_of_failure: start?.single_point_of_failure ?? false };
  const seen = new Set([centre.id]);
  const columns = new Map<number, DependencyRow[]>([[0, [centre]]]);
  for (const [key, sign] of [['downstream', 1], ['upstream', -1]] as const) {
    for (const r of dependencySide(answer, key)) {
      // An element on both sides, as in a circle of dependencies, is drawn once.
      if (seen.has(r.id)) continue;
      seen.add(r.id);
      const at = sign * r.distance;
      const column = columns.get(at);
      if (column === undefined) columns.set(at, [r]);
      else column.push(r);
    }
  }
  const order = [...columns.keys()].sort((a, b) => a - b);
  const step = NODE.height + NODE.down;
  const height = Math.max(...[...columns.values()].map((c) => c.length)) * step - NODE.down;
  const nodes = new Map<string, DependencyNode>();
  order.forEach((column, i) => {
    const rows = columns.get(column) ?? [];
    const offset = (height - (rows.length * step - NODE.down)) / 2;
    rows.forEach((row, n) => nodes.set(row.id, { row, column, x: i * (NODE.width + NODE.across), y: NODE.top + offset + n * step }));
  });
  const links = (valueOf<{ links?: { from: string; to: string; kind: string }[] }>(answer, 'links')?.links ?? []).flatMap((l): DependencyLink[] => {
    const [a, b] = [nodes.get(l.from), nodes.get(l.to)];
    if (a === undefined || b === undefined) return [];
    const from: Point = [a.x + NODE.width, a.y + NODE.height / 2];
    const y = b.y + NODE.height / 2;
    // Forwards from the right edge to the next left edge; a link within a column, or backwards, loops round.
    const points = b.x > a.x ? curve(from, [b.x - 2, y], NODE.across / 2, -NODE.across / 2) : curve(from, [b.x + NODE.width + 2, y], NODE.across / 2, NODE.across / 2);
    return [{ ...l, points, words: `${a.row.name} → ${b.row.name}: ${kindWords([l.kind])}` }];
  });
  return { nodes, order, width: order.length * (NODE.width + NODE.across) - NODE.across, height: height + NODE.top, links };
}

// ---- maturity assessment ----

export interface Score { maturity_current: MaturityLevel; maturity_target: MaturityLevel | null; gap: number | null; maturity_assessed_on: string | null; level: number; parent?: string | null; trend: { date: string; maturity: MaturityLevel }[] }
export interface Capability { id: string; name: string; parent: string | null; row: Score | null }
export const capabilitiesOf = (answer: ReportAnswer | null): Capability[] => [
  ...(answer?.figures ?? []).filter((f) => f.key !== 'levels' && f.key !== 'not_assessed').map((f) => ({ id: f.key, name: f.label, parent: (f.value as Score).parent ?? null, row: f.value as Score })),
  ...(valueOf<{ id: string; name: string; parent?: string | null }[]>(answer, 'not_assessed') ?? []).map((u) => ({ id: u.id, name: u.name, parent: u.parent ?? null, row: null })),
];
/** The rows in tree order. An unassessed capability above an assessed one is a heading, so the hierarchy stays readable. */
export function maturityRows(chosen: readonly Capability[]): { item: Capability; depth: number }[] {
  const byId = new Map(chosen.map((c) => [c.id, c]));
  const above = new Set<string>();
  for (const c of chosen) {
    if (c.row === null) continue;
    for (let p = c.parent; p !== null && !above.has(p); p = byId.get(p)?.parent ?? null) above.add(p);
  }
  return treeOrder(chosen).filter(({ item }) => item.row !== null || above.has(item.id));
}
export const levelWords = (level: MaturityLevel): string => t(`register-maturity-${kebab(level)}`);
/** The last score that differs from the current one, or `null` when it never changed. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-26
export const earlierScore = (trend: Score['trend']): MaturityLevel | null => trend.findLast((p) => p.maturity !== trend.at(-1)?.maturity)?.maturity ?? null;
/** "Up from L1 Initial since 3 March 2026", from the date of the current score's point. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-26
export function historyWords(trend: Score['trend']): string | null {
  const [first, last, before] = [trend[0], trend.at(-1), earlierScore(trend)];
  if (first === undefined || last === undefined) return null;
  if (before === null) return t('register-maturity-first', { date: dateWords(first.date) });
  return t(score(last.maturity) > score(before) ? 'register-maturity-up' : 'register-maturity-down', { level: levelWords(before), date: dateWords(last.date) });
}
