// Each architecture view as the sections of a PDF (ScreensModule.md SM-RG-29). A view and the register
// report give the same functions what they show; the drawings stand on the layouts the screen draws with.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-29
import { i18n, t } from '../../i18n/fluent';
import type { ClashedBy, CoreType, DocPart, DocSection, ExtraFieldDecl, Figure, LifecyclePhaseName, MaturityLevel, Pattern, PatternLink, PatternRole, Principle, PrincipleState, ReportAnswer, Target, TargetLine, Tone } from '../../service-api/register.gen';
import { Drawing, section, SHAPES_MAX, SIDE_MAX, table, text } from './doc-parts';
import { type Picture, type Point, SCREEN_BAR } from './picture';
import { linkWords, wordsOfResult } from './pattern-picture';
import { appliesWords, type Counts, countsWords, dateWords, dayWords, departureWords, type LineRow, type PrincipleCounts, type PrincipleRow, reasonOf, reviewWords, type RoleRow, type StageRow, standingWords, type TimingRow } from './planning-model';
import { FITS, kebab, LEVELS, months, PHASES, PORTFOLIO, position, QUADRANTS, RINGS, score } from './register-model';
import { type Initiative, initiativesOf, phasesIn, replacementWords, roadmapLayout, ROWS } from './roadmap-picture';
import { boxesUnder, type Capability, type CapabilityBox, CHIPS, type ColourBy, columnWords, colourWords, criticalityCorners, type dependencyDrawing, earlierScore, type FitRow, historyWords, inventoryOf, landscapeWords, levelWords, maturityRows, type Named, NODE, nodeWords, PORTFOLIO_CHART, type PortfolioMark, portfolioMarks, portfolioRows, QUADRANT_AT, quadrantWords, RADAR, radarEdge, radarMarks, radarNone, radarPlace, ringWords } from './view-layouts';

/** "As of: 3 March 2026", in the language's own punctuation. */
const pair = (label: string, value: string): string => t('register-portfolio-fit', { fit: label, level: value });
const typeWords = (type: CoreType): string => t(`register-type-${kebab(type)}`);

// ---- inventory ----

export function inventorySections(answer: ReportAnswer | null): DocSection[] {
  const { groups, unused } = inventoryOf(answer);
  if (groups.length === 0) return [];
  return section(t('register-report-inventory'), [
    ...table([t('register-col-type'), t('register-doc-group'), t('register-phase-active'), t('register-status-archived')], groups.flatMap((g) => g.cards.map((c) => [typeWords(c.type), t(`register-group-${g.id}`), String(c.active), String(c.archived)]))),
    ...text([unused.length > 0 && t('register-inventory-unused', { types: unused.map(typeWords).join(', ') })]),
  ]);
}

// ---- landscape map ----

const MAP = { width: 1000, page: 1400, column: 230, gap: 8, head: 40, app: 16 } as const;
const CRITICAL: Readonly<Record<string, Tone>> = { low: 'plain', medium: 'main', high: 'waiting', mission_critical: 'danger' };
interface Laid { height: number; shapes: number; draw: (d: Drawing, x: number, y: number) => void }

export function landscapeSections(boxes: readonly CapabilityBox[], by: ColourBy): DocSection[] {
  if (boxes.length === 0) return [];
  const toneOf = (value: unknown): Tone => (by === 'field:criticality' ? (CRITICAL[String(value)] ?? 'quiet') : typeof value === 'number' ? 'main' : 'quiet');
  const own = (b: CapabilityBox, width: number, under: boolean): Laid => {
    const named = b.applications.slice(0, CHIPS).map((a) => a.name);
    if (b.applications.length > CHIPS) named.push(t('register-and-more', { count: b.applications.length - CHIPS }));
    if (named.length === 0 && !under) named.push(t('register-landscape-no-applications'));
    return {
      height: MAP.head + (named.length > 0 ? named.length * MAP.app + MAP.gap : 0), shapes: 1 + named.length,
      draw: (d, x, y) => {
        d.box(x, y, width, MAP.head, { tone: toneOf(b.value), lines: [b.name, landscapeWords(by, b.value)] });
        named.forEach((name, n) => d.words(x + MAP.gap, y + MAP.head + (n + 1) * MAP.app - 2, name, { width: width - 2 * MAP.gap }));
      },
    };
  };
  /** Boxes that hold others take the whole width; the rest stand side by side. */
  const flow = (all: readonly CapabilityBox[], width: number): Laid[] => {
    const rows: Laid[] = [];
    const across = Math.max(1, Math.floor((width + MAP.gap) / (MAP.column + MAP.gap)));
    const wide = (width - (across - 1) * MAP.gap) / across;
    let side: Laid[] = [];
    const put = (): void => {
      if (side.length === 0) return;
      const row = side;
      rows.push({ height: Math.max(...row.map((l) => l.height)), shapes: row.reduce((n, l) => n + l.shapes, 0), draw: (d, x, y) => row.forEach((l, n) => l.draw(d, x + n * (wide + MAP.gap), y)) });
      side = [];
    };
    for (const b of all) {
      if (boxesUnder(boxes, b.id).length > 0) {
        put();
        rows.push(lay(b, width));
        continue;
      }
      side.push(lay(b, wide));
      if (side.length === across) put();
    }
    put();
    return rows;
  };
  const lay = (b: CapabilityBox, width: number): Laid => {
    const children = boxesUnder(boxes, b.id);
    const head = own(b, width, children.length > 0);
    const rows = children.length === 0 ? [] : flow(children, width - 2 * MAP.gap);
    const height = head.height + rows.reduce((h, r) => h + r.height + MAP.gap, 0) + (rows.length > 0 ? MAP.gap : 0);
    return {
      height, shapes: 1 + head.shapes + rows.reduce((n, r) => n + r.shapes, 0),
      draw: (d, x, y) => {
        d.box(x, y, width, height);
        head.draw(d, x, y);
        let at = y + head.height + MAP.gap;
        for (const r of rows) {
          r.draw(d, x + MAP.gap, at);
          at += r.height + MAP.gap;
        }
      },
    };
  };
  const parts: DocPart[] = [];
  let held: Laid[] = [];
  const put = (): void => {
    if (held.length === 0) return;
    const d = new Drawing(MAP.width, held.reduce((h, r) => h + r.height + MAP.gap, 0));
    let y = 0;
    for (const r of held) {
      r.draw(d, 0, y);
      y += r.height + MAP.gap;
    }
    parts.push(d.part(t('register-doc-landscape-says')));
    held = [];
  };
  const add = (all: readonly CapabilityBox[]): void => {
    for (const row of flow(all, MAP.width)) {
      const [height, shapes] = [held.reduce((h, r) => h + r.height, 0), held.reduce((n, r) => n + r.shapes, 0)];
      if (height + row.height > MAP.page || shapes + row.shapes > SHAPES_MAX) put();
      held.push(row);
    }
  };
  for (const b of boxesUnder(boxes, null)) {
    const whole = lay(b, MAP.width);
    if (whole.shapes <= SHAPES_MAX && whole.height <= SIDE_MAX - MAP.gap) continue;
    // Too much for one drawing: its box alone, then what is under it in drawings of their own.
    held.push(own(b, MAP.width, true));
    add(boxesUnder(boxes, b.id));
    put();
  }
  const large = new Set(boxesUnder(boxes, null).filter((b) => { const l = lay(b, MAP.width); return l.shapes > SHAPES_MAX || l.height > SIDE_MAX - MAP.gap; }).map((b) => b.id));
  add(boxesUnder(boxes, null).filter((b) => !large.has(b.id)));
  put();
  return section(t('register-landscape'), [...text([pair(t('register-colour-by'), colourWords(by))]), ...parts]);
}

// ---- application portfolio ----

const fit = (level: string | null): string => (level === null || level === undefined ? '–' : t(`register-fit-${level}`));
export function portfolioSections(answer: ReportAnswer | null, as_of: string, heading = t('register-portfolio')): DocSection[] {
  const marks = portfolioMarks(answer);
  const row = (r: FitRow, n: string, place: string): string[] => [r.name, n, place, fit(r.business_fit), fit(r.technical_fit), t(`register-criticality-${kebab(r.criticality)}`)];
  const rows = [
    ...marks.map((m) => row(m.row, String(m.n), t(`register-portfolio-${m.quadrant}`))),
    ...portfolioRows(answer, 'not_assessed').map((r) => row(r, '–', t('register-not-assessed'))),
  ];
  if (rows.length === 0) return [];
  return section(heading, [
    ...text([as_of !== '' && pair(t('register-as-of'), dateWords(as_of)), answer?.truncated && t('register-portfolio-truncated')]),
    ...(marks.length === 0 ? [] : [portfolioDrawing(marks).part(t('register-doc-portfolio-says'))]),
    ...table([t('register-type-application'), t('register-doc-number'), t('register-portfolio'), t('register-field-business-fit'), t('register-field-technical-fit'), t('register-field-criticality')], rows),
  ]);
}
/** A small circle as 18 short pieces: with its closing point it stays within the 20 points a line may have. */
const circle = ([x, y]: Point, r: number): Point[] => Array.from({ length: 18 }, (_, n): Point => [x + r * Math.cos((n * Math.PI) / 9), y - r * Math.sin((n * Math.PI) / 9)]);
/** The four quadrants with the numbered marks, as on the screen; a mark has the shape of its criticality. */
function portfolioDrawing(marks: readonly PortfolioMark[]): Drawing {
  const { left, head, foot, cell, size } = PORTFOLIO_CHART;
  const d = new Drawing(left + size + 10, head + size + foot);
  const half = size / 2;
  for (const q of PORTFOLIO) {
    const [across, down] = QUADRANT_AT[q];
    d.box(left + across * half, head + down * half, half, half);
    d.words(left + across * half + half / 2, down === 0 ? head - 6 : head + size + 14, t(`register-portfolio-${q}`), { size: 11, bold: true, middle: true, width: half });
  }
  FITS.forEach((level, i) => {
    d.words(0, head + size - i * cell - cell / 2, fit(level), { width: left - 6 });
    d.words(left + i * cell + cell / 2, head + size + 32, fit(level), { middle: true, width: cell });
  });
  d.words(0, head - 6, t('register-field-business-fit'), { bold: true, width: left - 6 });
  d.words(left + half, head + size + 52, t('register-field-technical-fit'), { bold: true, middle: true, width: size });
  // Two shapes for each mark: its outline and its number.
  for (const m of marks.slice(0, Math.floor((SHAPES_MAX - 20) / 2))) {
    const c = m.row.criticality;
    const at = c === 'none' ? circle([m.x, m.y], m.r) : criticalityCorners(c, m.x, m.y, m.r);
    d.line([...at, at[0] as Point], { tone: CRITICAL[c] ?? 'plain' });
    d.words(m.x, m.y + m.r * 0.3, String(m.n), { size: Math.max(6.3, m.r * 0.9), middle: true });
  }
  return d;
}

// ---- technology radar ----

/** A quarter of a circle as short straight pieces. */
const quarter = (centre: Point, radius: number, from: number): Point[] =>
  Array.from({ length: 13 }, (_, n): Point => [centre[0] + radius * Math.cos((from + n / 12) * (Math.PI / 2)), centre[1] - radius * Math.sin((from + n / 12) * (Math.PI / 2))]);
const MARKED: readonly Tone[] = ['main', 'good', 'waiting', 'danger'];

export function radarSections(answer: ReportAnswer | null, chosen: { as_of: string; compare_to?: string; family?: string }, heading = t('register-radar')): DocSection[] {
  const marks = radarMarks(answer);
  if (marks.length === 0) return [];
  const [side, top] = [120, 24];
  const d = new Drawing(RADAR + 2 * side, RADAR + 2 * top);
  const centre: Point = [side + RADAR / 2, top + RADAR / 2];
  for (const r of RINGS.keys()) for (const q of [0, 1, 2, 3]) d.line(quarter(centre, radarEdge(r), q), { tone: 'quiet' });
  d.line([[side, centre[1]], [side + RADAR, centre[1]]], { tone: 'quiet' });
  d.line([[centre[0], top], [centre[0], top + RADAR]], { tone: 'quiet' });
  for (const r of RINGS.keys()) d.label([centre[0], centre[1] - radarEdge(r) + 9], ringWords(r));
  const corners: Point[] = [[side + RADAR + 30, 14], [side - 30, 14], [side - 30, d.height - 6], [side + RADAR + 30, d.height - 6]];
  QUADRANTS.forEach((_, q) => { const at = corners[q] as Point; d.words(at[0], at[1], quadrantWords(q), { size: 11, bold: true, middle: true, width: 200 }); });
  for (const m of marks.filter((x) => x.quadrant >= 0).slice(0, SHAPES_MAX - 40)) {
    const at = radarPlace(marks, m);
    d.box(side + at.x - 12, top + at.y - 9, 24, 18, { form: 'rounded', tone: MARKED[m.quadrant], dashed: !m.inUse, lines: [String(m.n)] });
  }
  return section(heading, [
    ...text([chosen.family && pair(t('register-family'), chosen.family), chosen.as_of !== '' && pair(t('register-as-of'), dateWords(chosen.as_of)), chosen.compare_to && pair(t('register-compare-with'), dateWords(chosen.compare_to))]),
    d.part(t('register-doc-radar-says')),
    ...table([t('register-type-it-component'), t('register-doc-number'), t('register-field-radar-quadrant'), t('register-field-radar-ring'), t('register-field-status')], marks.map((m) => [
      m.name, String(m.n), quadrantWords(m.quadrant), ringWords(m.ring), [m.inUse ? '' : t('register-radar-not-in-use'), m.movement === null ? '' : t(`register-move-${kebab(m.movement)}`)].filter(Boolean).join(', '),
    ])),
    ...text([t('register-radar-none', { count: radarNone(answer) })]),
  ]);
}

// ---- overlap heat map and matrix ----

/** The heat map's drawing; what is over its rows or columns is in the table below it. */
const HEAT = { names: 220, column: 110, row: 30, head: 28, rows: 600, columns: 150 } as const;
const heatTone = (count: number): Tone => (count >= 4 ? 'danger' : count >= 2 ? 'waiting' : 'good');
export function overlapSections(of: { rows: readonly Named[]; columns: readonly { id: string | null; name: string }[]; count: (row: string, column: string | null) => number } | { supported: readonly (Named & { applications: readonly Named[] })[] }): DocSection[] {
  const says = t('register-doc-overlap-says');
  if ('supported' in of) {
    if (of.supported.length === 0) return [];
    const drawn = of.supported.slice(0, HEAT.rows);
    const d = new Drawing(HEAT.names + HEAT.column, HEAT.head + drawn.length * HEAT.row);
    d.words(HEAT.names + 0.5 * HEAT.column, HEAT.head - 8, t('register-doc-number'), { bold: true, middle: true, width: HEAT.column - 6 });
    drawn.forEach((r, y) => {
      const n = r.applications.length;
      d.words(0, HEAT.head + y * HEAT.row + 19, r.name, { width: HEAT.names - 8 });
      d.box(HEAT.names + 2, HEAT.head + y * HEAT.row + 2, HEAT.column - 4, HEAT.row - 4, { tone: heatTone(n), lines: [String(n)] });
    });
    return section(t('register-overlap'), [
      ...text([t('register-overlap-read-applications')]),
      d.part(says),
      ...table([t('register-type-business-capability'), t('register-doc-number'), t('register-overlap-applications')], of.supported.map((r) => [r.name, String(r.applications.length), r.applications.map((a) => a.name).join(', ')])),
    ]);
  }
  if (of.rows.length === 0) return [];
  const columns = of.columns.slice(0, HEAT.columns);
  const rows = of.rows.slice(0, Math.min(HEAT.rows, Math.floor((SHAPES_MAX - columns.length) / (columns.length + 1))));
  const d = new Drawing(HEAT.names + columns.length * HEAT.column, HEAT.head + rows.length * HEAT.row);
  columns.forEach((c, x) => d.words(HEAT.names + (x + 0.5) * HEAT.column, HEAT.head - 8, c.name, { bold: true, middle: true, width: HEAT.column - 6 }));
  rows.forEach((r, y) => {
    d.words(0, HEAT.head + y * HEAT.row + 19, r.name, { width: HEAT.names - 8 });
    columns.forEach((c, x) => {
      const n = of.count(r.id, c.id);
      if (n > 0) d.box(HEAT.names + x * HEAT.column + 2, HEAT.head + y * HEAT.row + 2, HEAT.column - 4, HEAT.row - 4, { tone: heatTone(n), lines: [String(n)] });
    });
  });
  return section(t('register-overlap'), [
    ...text([t('register-overlap-read')]),
    d.part(says),
    ...table([t('register-type-business-capability'), ...of.columns.map((c) => c.name)], of.rows.map((r) => [r.name, ...of.columns.map((c) => { const n = of.count(r.id, c.id); return n === 0 ? '' : String(n); })])),
  ]);
}
export function matrixSections(of: { title: string; corner: string; rows: readonly Named[]; columns: readonly Named[]; cell: (row: string, column: string) => string }): DocSection[] {
  if (of.columns.length === 0) return [];
  return section(of.title, table([of.corner, ...of.columns.map((c) => c.name)], of.rows.map((r) => [r.name, ...of.columns.map((c) => of.cell(r.id, c.id))])));
}

// ---- dependency map ----

export function dependencySections(drawing: ReturnType<typeof dependencyDrawing>, title: string): DocSection[] {
  const pad = 50;
  const wide = drawing.width + 2 * pad;
  // What does not fit one drawing is in the table and the words under it.
  const nodes = [...drawing.nodes.values()].slice(0, 2_000);
  const most = SIDE_MAX - pad;
  const kept = new Set(nodes.filter((n) => n.y + NODE.height <= most).map((n) => n.row.id));
  const d = new Drawing(wide, Math.min(SIDE_MAX, drawing.height + pad));
  for (const l of drawing.links.filter((x) => kept.has(x.from) && kept.has(x.to)).slice(0, SHAPES_MAX - kept.size - drawing.order.length)) d.line(l.points.map(([x, y]) => [x + pad, y]), { arrow: true });
  drawing.order.forEach((column, i) => d.words(pad + i * (NODE.width + NODE.across), 16, columnWords(column), { bold: true, width: NODE.width }));
  for (const n of nodes) {
    if (!kept.has(n.row.id)) continue;
    d.box(n.x + pad, n.y, NODE.width, NODE.height, { tone: n.row.single_point_of_failure ? 'danger' : n.column === 0 ? 'main' : 'plain', lines: [n.row.name, nodeWords(n.row), n.row.single_point_of_failure ? t('register-spof') : ''] });
  }
  return section(t('register-dependencies', { name: title }), [
    d.part(t('register-dependencies-read')),
    ...table([t('register-col-name'), t('register-col-type'), t('register-doc-place'), t('register-field-criticality'), t('register-spof')], nodes.filter((n) => n.column !== 0).map((n) => [
      n.row.name, n.row.core_type ? typeWords(n.row.core_type) : '', columnWords(n.column), t(`register-criticality-${kebab(n.row.criticality)}`), n.row.single_point_of_failure ? t('register-form-yes') : '',
    ])),
    ...text(drawing.links.map((l) => l.words)),
  ]);
}

// ---- roadmap ----

export interface RoadmapShown {
  lanes: readonly Figure[];
  /** Every lane, also those that are not drawn. */
  all: readonly Figure[];
  from: string;
  to: string;
  today: string;
  markers: readonly { id: string; name: string; date: string }[];
  outside?: readonly { name: string; date: string }[];
  undated: readonly { name: string }[];
  target?: string;
  isOpen: (id: string) => boolean;
}
const ROAD = { names: 240, track: 760, top: 76, edge: 10 } as const;
const PHASED: Readonly<Record<LifecyclePhaseName, Tone>> = { plan: 'quiet', phase_in: 'main', active: 'good', phase_out: 'waiting', end_of_life: 'danger' };
/** About as many shapes, and as much height, as one initiative takes. */
const loadOf = (i: Initiative, open: boolean): number => 5 + (i.waits_for?.length ?? 0) * 4 + (open ? i.elements.length * 7 + i.replaces.length * 2 : 0);
const ROAD_LOAD = 550;

export function roadmapSections(shown: RoadmapShown): DocSection[] {
  const initiatives = shown.lanes.flatMap(initiativesOf);
  if (initiatives.length === 0) return [];
  // One drawing holds what can be read on a few pages; a long roadmap goes on in the next, its lanes named again.
  const drawings: Figure[][] = [[]];
  let load = 0;
  for (const lane of shown.lanes) {
    let part: Initiative[] = [];
    const put = (): void => {
      if (part.length > 0) drawings.at(-1)?.push({ ...lane, value: { ...(lane.value as object), initiatives: part } });
      part = [];
    };
    for (const i of initiativesOf(lane)) {
      const more = loadOf(i, shown.isOpen(i.id));
      if (load > 0 && load + more > ROAD_LOAD) {
        put();
        drawings.push([]);
        load = 0;
      }
      part.push(i);
      load += more;
    }
    put();
  }
  const sentences: string[] = [];
  for (const i of initiatives) {
    if (!shown.isOpen(i.id)) continue;
    for (const r of i.replaces) sentences.push(replacementWords(i, r));
  }
  return section(t('register-roadmap'), [
    ...text([
      `${dateWords(shown.from)} – ${dateWords(shown.to)}`,
      shown.target && pair(t('register-target-one'), shown.target),
      (shown.outside ?? []).length > 0 && t('register-roadmap-outside', { names: (shown.outside ?? []).map((m) => `${m.name} (${dateWords(m.date)})`).join(', ') }),
    ]),
    ...drawings.map((lanes) => roadmapDrawing(lanes, shown).part(t('register-doc-roadmap-says'))),
    ...text([...new Set(sentences)]),
    ...text([shown.undated.length > 0 && pair(t('register-undated'), shown.undated.map((u) => u.name).join(', '))]),
  ]);
}
function roadmapDrawing(lanes: readonly Figure[], { all, from, to, today, markers, isOpen }: RoadmapShown): Drawing {
  const layout = roadmapLayout(lanes, isOpen, all);
  const d = new Drawing(ROAD.names + ROAD.track + ROAD.edge, Math.min(SIDE_MAX, ROAD.top + layout.height));
  const at = (date: string): number => ROAD.names + position(date, from, to) * ROAD.track;
  PHASES.forEach((p, n) => d.box(n * 130, 2, 120, 18, { tone: PHASED[p], lines: [t(`register-phase-${kebab(p)}`)] }));
  for (const m of months(from, to)) {
    if (m.label === null) continue;
    d.line([[at(m.start), 48], [at(m.start), d.height]], { tone: 'quiet', style: 'dotted' });
    d.words(at(m.start) + 2, 44, m.label, { size: 9 });
  }
  const marks = [...(today >= from && today <= to ? [{ name: t('register-today'), date: today }] : []), ...markers.map((m) => ({ name: `${m.name}, ${dateWords(m.date)}`, date: m.date }))];
  marks.slice(0, 200).forEach((m, n) => {
    d.line([[at(m.date), 50], [at(m.date), d.height]], { tone: n === 0 && m.date === today ? 'danger' : 'main' });
    d.words(at(m.date) + 3, 58 + (n % 2) * 11, m.name, { size: 9, bold: true, width: Math.max(60, d.width - at(m.date) - 6) });
  });
  const y = (n: number): number => ROAD.top + n;
  for (const lane of layout.lanes) {
    d.words(0, y(lane.y) + 22, lane.key === 'no_objective' ? t('register-no-objective') : lane.label, { size: 13, bold: true, width: d.width });
    for (const f of lane.frames) {
      const i = f.initiative;
      d.box(0, y(f.y), d.width, f.height);
      d.words(8, y(f.bar) + 4, i.name, { size: 11, bold: true, width: ROAD.names - 16 });
      d.box(at(i.start), y(f.bar) - 10, Math.max(4, at(i.end) - at(i.start)), 20, { tone: 'main', lines: [`${i.start} – ${i.end}`] });
      for (const w of f.words) d.words(8, y(w.y) + 14, w.text, { bold: w.clash, width: d.width - 16 });
      if (i.elements.length > 0) d.words(8, y(f.fold) + 18, t('register-roadmap-changes', { count: i.elements.length }));
      for (const row of f.rows) {
        d.words(20, y(row.y) + 17, row.element.name, { width: ROAD.names - 28 });
        for (const s of phasesIn(row.element, from, to)) d.box(ROAD.names + (s.left / 100) * ROAD.track, y(row.y) + 3, (Math.max(0.3, s.width) / 100) * ROAD.track, 20, { tone: PHASED[s.phase.phase], lines: s.width > 8 ? [t(`register-phase-${kebab(s.phase.phase)}`)] : [] });
        if (row.also.length > 0) d.words(20, y(row.y) + ROWS.element + 13, t('register-also-changed', { names: new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(row.also) }), { size: 9, width: d.width - 28 });
      }
      for (const { replacement: r, y: row } of f.replaces) {
        d.words(20, y(row) + 17, replacementWords(i, r), { size: 9, width: ROAD.names - 28 });
        if (r.old_phase_out !== null && r.new_phase_in !== null && r.old_phase_out !== r.new_phase_in) d.line([[at(r.old_phase_out), y(row) + 13], [at(r.new_phase_in), y(row) + 13]], { arrow: true });
      }
    }
  }
  for (const a of layout.arrows) {
    const [x1, x2, down] = [at(a.end), at(a.start), a.y2 > a.turn];
    d.line([[x1, y(a.y1)], [x1, y(a.turn)], [x2, y(a.turn)], [x2, y(a.y2) + (down ? -10 : 10)]], { arrow: true, style: a.clash ? 'dashed' : 'solid', tone: a.clash ? 'danger' : 'plain' });
  }
  return d;
}

// ---- maturity assessment ----

const SCALE = { names: 240, track: 280, row: 32, top: 22, width: 960 } as const;
const SCALE_ROWS = 40;
export function maturitySections(chosen: readonly Capability[]): DocSection[] {
  const rows = maturityRows(chosen);
  const unassessed = chosen.filter((c) => c.row === null);
  const drawings: DocPart[] = [];
  const x = (level: MaturityLevel): number => SCALE.names + (score(level) / 5) * SCALE.track;
  for (let n = 0; n < rows.length; n += SCALE_ROWS) {
    const part = rows.slice(n, n + SCALE_ROWS);
    const d = new Drawing(SCALE.width, SCALE.top + part.length * SCALE.row + 4);
    for (const l of LEVELS) {
      d.words(x(l), 12, l, { middle: true });
      d.line([[x(l), SCALE.top - 4], [x(l), d.height]], { tone: 'quiet', style: 'dotted' });
    }
    part.forEach(({ item, depth }, i) => {
      const y = SCALE.top + i * SCALE.row;
      const left = Math.min(depth, 8) * 12;
      d.words(left, y + 19, item.name, { size: 11, bold: item.row === null, width: SCALE.names - left - 14 });
      const r = item.row;
      if (r === null) return;
      d.box(SCALE.names, y + 8, Math.max(3, x(r.maturity_current) - SCALE.names), 14, { tone: 'main' });
      if (r.maturity_target) d.line([[x(r.maturity_target), y + 3], [x(r.maturity_target), y + 27]], { style: 'double' });
      const before = earlierScore(r.trend);
      if (before !== null) d.box(x(before) - 5, y + 10, 10, 10, { form: 'rounded' });
      const at = SCALE.names + SCALE.track + 24;
      const facts = [levelWords(r.maturity_current), ...(r.maturity_target ? [t('register-target', { level: levelWords(r.maturity_target) })] : []), ...(r.gap === null ? [] : [t('register-gap', { gap: r.gap })])];
      d.words(at, y + 13, facts.join(' · '), { bold: true, width: SCALE.width - at });
      d.words(at, y + 26, historyWords(r.trend) ?? '', { size: 9, width: SCALE.width - at });
    });
    drawings.push(d.part(t('register-doc-maturity-says')));
  }
  if (drawings.length === 0) return [];
  return section(t('register-maturity'), [...drawings, ...text([unassessed.length > 0 && pair(t('register-not-assessed'), unassessed.map((c) => c.name).join(', '))])]);
}

// ---- pictures of targets and patterns ----

function pictureParts(picture: Picture): DocPart[] {
  if (picture.blocks.length === 0) return [];
  const d = new Drawing(picture.width, picture.height);
  for (const h of picture.headings) d.words(h.x, h.y + 12, h.text, { size: 12, bold: true, width: h.width });
  for (const l of picture.lines) d.line(l.points, { arrow: true, style: l.style, tone: l.tone });
  for (const b of picture.blocks) {
    const words = [b.title, ...b.lines];
    d.box(b.x, b.y, b.width, b.height, { form: b.form === 'screen' ? 'square' : b.form, tone: b.tone, dashed: b.dashed, lines: b.double ? [] : words });
    if (b.form === 'screen') d.line([[b.x, b.y + SCREEN_BAR], [b.x + b.width, b.y + SCREEN_BAR]], { tone: b.tone });
    if (b.double) d.box(b.x + 4, b.y + 4, b.width - 8, b.height - 8, { tone: b.tone, lines: words });
  }
  for (const l of picture.lines) d.label(l.at, l.label);
  return [d.part(t('register-doc-picture-says'))];
}

const figure = <T,>(answer: ReportAnswer | null, key: string): T | null => (answer?.figures.find((f) => f.key === key)?.value ?? null) as T | null;
type Names = ReadonlyMap<string, { name: string }>;

export interface TargetShown {
  target: Target;
  gap: ReportAnswer | null;
  lineOf: (id: string) => TargetLine | undefined;
  names: Names;
  /** The items of its lines that depart from a principle. */
  departures: readonly PrincipleRow[];
  /** The picture as it is shown, and which of the three it is. */
  picture: { picture: Picture; shown: string } | null;
}
export function targetSections({ target, gap, lineOf, names, departures, picture }: TargetShown, heading = t('register-change-target', { name: target.name })): DocSection[] {
  const summary = figure<Counts>(gap, 'summary');
  const lines = figure<LineRow[]>(gap, 'lines') ?? [];
  const problem = (r: TimingRow): string => t(`register-timing-${kebab(r.problem)}`, { name: r.name, other: r.other?.name ?? '', date: dateWords(target.date) });
  return section(heading, [
    ...text([
      [dateWords(target.date), t(`register-target-state-${target.state ?? 'draft'}`), target.owner_note, reviewWords(target.review_on)].filter(Boolean).join(' · '),
      summary !== null && t('register-target-counts', { done: summary.met, planned: summary.planned, open: summary.not_planned }),
      target.scope, target.description,
      (target.objectives ?? []).length > 0 && pair(t('register-target-objectives'), (target.objectives ?? []).map((o) => names.get(o)?.name || t('register-reason-gone')).join(', ')),
    ]),
    ...(picture === null ? [] : [...text([pair(t('register-target-show'), t(`register-target-show-${picture.shown}`))]), ...pictureParts(picture.picture)]),
    ...table([t('register-line-item'), t('register-line-outcome'), t('register-field-status'), t('register-line-initiatives'), t('register-line-note')], lines.map((row) => {
      const line = lineOf(row.line);
      const next = row.replacement ?? row.proposed_replacement;
      return [
        [row.name, next ? t('register-line-with', { name: next.name || t('register-reason-gone') }) : ''].filter(Boolean).join(' '),
        t(`register-outcome-${row.outcome}`),
        [t(`register-line-${kebab(row.status)}`), row.reason ? t(`register-reason-${kebab(row.reason)}`) : ''].filter(Boolean).join(', '),
        row.initiatives.map((i) => (i.gone ? t('register-reason-gone') : i.name)).join(', '),
        [row.proposed ? t('register-line-about-proposed') : '', line?.wanted_maturity ? t('register-target', { level: levelWords(line.wanted_maturity) }) : '', line?.note, line?.done ? `${dateWords(line.done.on)}: ${line.done.note}` : ''].filter(Boolean).join(' · '),
      ];
    })),
    ...table([t('register-target-stages'), t('register-target-date'), t('register-field-status')], (figure<StageRow[]>(gap, 'stages') ?? []).map((s) => [s.name, dateWords(s.date), t('register-target-done-of', { done: s.met, total: s.total })])),
    ...text([...(figure<TimingRow[]>(gap, 'timing') ?? []).map(problem), gap?.truncated && t('register-planning-truncated')]),
    ...text(departures.length === 0 ? [] : [`${t('register-departures')}\n${departures.map((r) => `- ${departureWords(r)}`).join('\n')}`]),
    ...text(picture === null ? [] : picture.picture.lines.map((l) => l.words)),
  ]);
}

export interface PatternShown {
  pattern: Pattern;
  roles: readonly PatternRole[];
  links: readonly PatternLink[];
  /** The applications that follow it, by name. */
  applications: readonly Named[];
  rows: readonly RoleRow[];
  names: Names;
  picture: Picture;
  /** The application the picture is shown for. */
  shownFor?: string;
}
export function patternSections({ pattern, roles, links, applications, rows, names, picture, shownFor }: PatternShown, heading = t('register-change-pattern', { name: pattern.name })): DocSection[] {
  const cells = new Map(rows.map((r) => [`${r.application.id}|${r.role.id}`, r]));
  const roleNames = new Map(roles.map((r) => [r.id, r.name]));
  const nameOf = (id: string): string => names.get(id)?.name || t('register-reason-gone');
  return section(heading, [
    ...text([[pattern.owner_note, reviewWords(pattern.review_on)].filter(Boolean).join(' · '), pattern.description, shownFor && pair(t('register-pattern-show-for'), shownFor)]),
    ...pictureParts(picture),
    ...table([t('register-pattern-roles-heading'), t('register-block-kind'), t('register-role-need'), t('register-role-approved'), t('register-field-description')], roles.map((r) => [
      r.name, t(`register-block-${kebab(r.block ?? 'service')}`), t(r.required ? 'register-role-required' : 'register-role-optional'),
      [...(r.approved ?? []), ...(r.family ? [r.family] : [])].map(nameOf).join(', ') || t('register-form-none'), r.description ?? '',
    ])),
    ...text(links.map((l) => linkWords(l, roleNames))),
    ...table([t('register-type-application'), ...roles.map((r) => r.name)], applications.map((a) => [a.name, ...roles.map((r) => { const c = cells.get(`${a.id}|${r.id}`); return c === undefined ? '–' : wordsOfResult(c); })])),
    ...text([applications.length === 0 && t('register-pattern-no-applications')]),
  ]);
}

/** The list of targets or of patterns, when none is open. */
export const listSections = (heading: string, columns: string[], rows: string[][]): DocSection[] => section(heading, table(columns, rows));

// ---- architecture principles ----

const strengthOf = (p: Principle): string => t(`register-principle-strength-${p.strength ?? 'must'}`);
const stateOf = (p: Principle): string => (p.state === 'agreed' && p.agreed_at ? t('register-principle-agreed-on', { date: dayWords(p.agreed_at) }) : t(`register-principle-state-${p.state ?? 'draft'}`));

type InStates = readonly { state: PrincipleState; items: readonly { principle: Principle; stands: string }[] }[];
const principleTable = (items: InStates[number]['items']): DocPart[] => table(
  [t('register-col-name'), t('register-principle-statement'), t('register-principle-strength'), t('register-principle-area'), t('register-principle-stand')],
  items.map(({ principle: p, stands }) => [[p.code, p.name].filter(Boolean).join(' '), p.statement, strengthOf(p), t(`register-principle-area-${p.area ?? 'general'}`), stands]));
const groupOf = ({ state, items }: InStates[number]): string => t(`register-principles-in-${state}`, { count: items.length });
/** The principles under their states, as the list shows them. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-60
export const principleListSections = (states: InStates): DocSection[] => states.flatMap((s) => section(groupOf(s), principleTable(s.items)));
/** The same in the register report, as one section. */
export const principleReportSections = (states: InStates): DocSection[] =>
  section(t('register-principles'), states.flatMap((s) => [...text([groupOf(s)]), ...principleTable(s.items)]));

export interface PrincipleShown {
  principle: Principle;
  names: Names;
  clashedBy: readonly ClashedBy[];
  counts: PrincipleCounts | null;
  /** The rows of the table that are shown; those there are more of are said. */
  rows: readonly PrincipleRow[];
  truncated: boolean;
}
export function principleSections({ principle: p, names, clashedBy, counts, rows, truncated }: PrincipleShown): DocSection[] {
  const nameOf = (id: string): string => names.get(id)?.name || t('register-reason-gone');
  const named = (label: string, ids: readonly string[] | undefined): string | false => (ids ?? []).length > 0 && pair(t(label), (ids ?? []).map(nameOf).join(', '));
  const lines = (label: string, items: readonly string[] | undefined): string | false => (items ?? []).length > 0 && `${t(label)}\n${(items ?? []).map((x) => `- ${x}`).join('\n')}`;
  return [
    ...section(p.name, text([
      [p.code, t(`register-principle-area-${p.area ?? 'general'}`), strengthOf(p), stateOf(p), p.owner_note, reviewWords(p.review_on)].filter(Boolean).join(' · '), p.statement,
      p.rationale && pair(t('register-principle-why'), p.rationale), lines('register-principle-practice', p.implications), p.test && pair(t('register-principle-test'), p.test),
      pair(t('register-principle-applies'), appliesWords(p.applies_to)), named('register-principle-objectives', p.objectives), named('register-principle-patterns', p.patterns), named('register-principle-initiatives', p.initiatives),
      lines('register-principle-sources', p.sources), lines('register-principle-clashes', [...(p.clashes ?? []).map((c) => pair(nameOf(c.principle), c.note)), ...clashedBy.map((c) => pair(c.name, c.note))]),
    ])),
    ...(counts === null || counts.total === 0 ? [] : section(t('register-principle-stand'), [
      ...text([countsWords(counts), counts.by_agent > 0 && t('register-principle-by-agent', { count: counts.by_agent }), truncated && t('register-principle-first')]),
      ...table([t('register-principle-col-item'), t('register-principle-col-result'), t('register-principle-col-note'), t('register-principle-col-date')], rows.map((r) => {
        const words = standingWords(r);
        return [r.element.name, [words.result, ...words.also].join(' · '), reasonOf(r), r.assessment === null ? '–' : dayWords(r.assessment.made_at)];
      })),
    ])),
  ];
}

// ---- extra fields ----

export const fieldSections = (fields: readonly { decl: ExtraFieldDecl; elements: number }[]): DocSection[] =>
  section(t('register-card-extra'), table([t('register-declare-label'), t('register-declare-type'), t('register-declare-kind'), t('register-field-values'), t('register-field-use')], fields.map(({ decl, elements }) => [
    decl.label, typeWords(decl.core_type), t(`register-kind-${kebab(decl.kind)}`), (decl.enum_values ?? []).join(', '), t('register-field-used', { count: elements }),
  ])));
