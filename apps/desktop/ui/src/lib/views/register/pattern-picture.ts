// A pattern as a picture (ScreensModule.md SM-RG-21): one block for each role and one for the application,
// on a grid of 24 by 24, joined by lines that go round the blocks they do not join.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-21
import { t } from '../../i18n/fluent';
import type { Block2 as Block, LinkKind, LineStyle, Pattern, PatternLink, PatternRole, Place2 as Place, Tone } from '../../service-api/register.gen';
import { dateWords, type RoleResult, type RoleRow } from './planning-model';
import { edgeInset, type Form, LETTER, type Picture, type PictureBlock, type PictureLine, placeLabel, type Point } from './picture';
import { kebab } from './register-model';

/** The key of the application's own block, which has no role. */
export const APPLICATION = 'application';
export const GRID = 24;
export const BLOCKS: readonly Block[] = ['service', 'screen', 'data_store', 'queue', 'gateway', 'sign_in', 'outside'];
export const LINKS: readonly LinkKind[] = ['calls', 'sends_events', 'stores_in', 'runs_on'];
export const FORMS: Readonly<Record<Block, Form>> = { service: 'square', screen: 'screen', data_store: 'drum', queue: 'pipe', gateway: 'hexagon', sign_in: 'shield', outside: 'cloud' };
export const STYLES: Readonly<Record<LinkKind, LineStyle>> = { calls: 'solid', sends_events: 'dashed', stores_in: 'double', runs_on: 'dotted' };
export const TONES: Readonly<Record<RoleResult, Tone>> = { met: 'good', exception: 'main', not_approved: 'waiting', missing: 'danger', not_used: 'quiet' };

export const BLOCK = { width: 180, height: 84 } as const;
const GAP = { across: 126, down: 66 } as const;
export const CELL = { width: BLOCK.width + GAP.across, height: BLOCK.height + GAP.down } as const;
/** The room round the grid, in which a line can pass; the headings of columns stand in it. */
export const MARGIN = { x: 64, y: 64 } as const;

/** One end of a connection; none is the application. */
export const endOf = (id: string | null | undefined): string => id ?? APPLICATION;
export const wordsOfResult = (r: RoleRow): string => (r.result === 'exception' && r.exception !== null ? t('register-role-exception', { date: dateWords(r.exception.ends_on) }) : t(`register-role-${kebab(r.result)}`));
/** A connection as a sentence: "Service stores data in Customer database". */
export function linkWords(link: PatternLink, names: ReadonlyMap<string, string>): string {
  const words = t(`register-link-words-${kebab(link.link)}`, {
    from: link.from ? (names.get(link.from) ?? '') : t('register-block-application'),
    to: link.to ? (names.get(link.to) ?? '') : t('register-block-application-inside'),
  });
  return link.label ? t('register-link-labelled', { words, label: link.label }) : words;
}

const id = (p: Place): number => p.column * GRID + p.row;
const byText = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);
/**
 * The cell of each block. One with a stored place stands there. The others stand by their distance from the
 * application, worked out as if none had a place, so that moving one leaves the rest where they are; those
 * joined to nothing stand in a last column. Of two on one cell, the one without a stored place moves down.
 */
export function places(blocks: readonly { key: string; name: string; place: Place | null }[], links: readonly { from: string; to: string }[]): { cells: Map<string, Place>; apart: number | null } {
  const near = new Map<string, string[]>(blocks.map((b) => [b.key, []]));
  for (const l of links) {
    near.get(l.from)?.push(l.to);
    near.get(l.to)?.push(l.from);
  }
  const distance = new Map([[APPLICATION, 0]]);
  for (let edge = [APPLICATION]; edge.length > 0; ) {
    const next: string[] = [];
    for (const key of edge) {
      for (const other of near.get(key) ?? []) {
        if (distance.has(other) || !near.has(other)) continue;
        distance.set(other, (distance.get(key) ?? 0) + 1);
        next.push(other);
      }
    }
    edge = next;
  }
  const last = Math.min(GRID - 1, Math.max(...distance.values()) + 1);
  const columns: { key: string; name: string; mean: number }[][] = Array.from({ length: last + 1 }, () => []);
  for (const b of blocks) columns[Math.min(last, distance.get(b.key) ?? last)]?.push({ key: b.key, name: b.name, mean: 0 });
  const tallest = Math.min(GRID, Math.max(...columns.map((c) => c.length)));
  const laid = new Map<string, Place>();
  columns.forEach((column, n) => {
    for (const b of column) {
      const rows = (near.get(b.key) ?? []).flatMap((k) => laid.get(k)?.row ?? []);
      b.mean = rows.length === 0 ? 0 : rows.reduce((a, r) => a + r, 0) / rows.length;
    }
    column.sort((a, b) => a.mean - b.mean || byText(a.name, b.name) || byText(a.key, b.key));
    const top = Math.max(0, Math.floor((tallest - column.length) / 2));
    column.forEach((b, row) => laid.set(b.key, { column: Math.min(GRID - 1, n + Math.floor((top + row) / GRID)), row: (top + row) % GRID }));
  });

  const cells = new Map<string, Place>();
  const taken = new Set<number>();
  const settle = (key: string, from: Place): void => {
    let at = Math.min(GRID - 1, from.column) * GRID + Math.min(GRID - 1, from.row);
    while (taken.has(at)) at = (at + 1) % (GRID * GRID);
    taken.add(at);
    cells.set(key, { column: Math.floor(at / GRID), row: at % GRID });
  };
  const order = [...blocks].sort((a, b) => Number(a.place === null) - Number(b.place === null) || (a.place === null || b.place === null ? 0 : id(a.place) - id(b.place)) || byText(a.key, b.key));
  for (const b of order.filter((b) => b.place !== null)) settle(b.key, b.place as Place);
  const rest = [...laid].filter(([key]) => !cells.has(key)).sort((a, b) => id(a[1]) - id(b[1]));
  for (const [key, at] of rest) settle(key, at);
  const loose = rest.filter(([key]) => !distance.has(key));
  return { cells, apart: loose.length === 0 ? null : Math.min(...loose.map(([key]) => cells.get(key)?.column ?? last)) };
}

const left = (column: number): number => MARGIN.x + column * CELL.width;
const top = (row: number): number => MARGIN.y + row * CELL.height;
/** The middle of the gutter before a column or a row; before the first and after the last it is that of the margin. */
const beforeColumn = (n: number, columns = GRID): number => (n === 0 ? MARGIN.x / 2 : left(n) - GAP.across + (n === columns ? MARGIN.x : GAP.across) / 2);
const beforeRow = (n: number, rows = GRID): number => (n === 0 ? MARGIN.y / 2 : top(n) - GAP.down + (n === rows ? MARGIN.y : GAP.down) / 2);

type Taken = ReadonlySet<number>;
/** Whether every cell strictly between two numbers, or all of `from`–`to`, is free. */
const clear = (from: number, to: number, held: (n: number) => boolean): boolean => {
  for (let n = from; n <= to; n++) if (held(n)) return false;
  return true;
};
/**
 * The ways from one cell to another, best first: fewest bends, then the shortest. A way of at most two bends
 * is only given when it crosses no other block. The last way keeps to the gutters, so there is always one.
 */
function ways(a: Place, b: Place, taken: Taken, size: { columns: number; rows: number }): ((off: number) => Point[])[] {
  const at = (column: number, row: number): boolean => taken.has(column * GRID + row);
  const [ax, ay, bx, by] = [left(a.column) + BLOCK.width / 2, top(a.row) + BLOCK.height / 2, left(b.column) + BLOCK.width / 2, top(b.row) + BLOCK.height / 2];
  const found: { bends: number; length: number; points: (off: number) => Point[] }[] = [];
  const add = (points: (off: number) => Point[]): void => {
    const p = points(0);
    found.push({ bends: p.length - 2, length: p.slice(1).reduce((sum, q, n) => sum + Math.abs(q[0] - (p[n] as Point)[0]) + Math.abs(q[1] - (p[n] as Point)[1]), 0), points });
  };
  /** Whether a line in a row is free from its block to the gutter before column `g`, and the same in a column. */
  const rowFree = (p: Place, g: number): boolean => (g > p.column ? clear(p.column + 1, g - 1, (n) => at(n, p.row)) : clear(g, p.column - 1, (n) => at(n, p.row)));
  const columnFree = (p: Place, g: number): boolean => (g > p.row ? clear(p.row + 1, g - 1, (n) => at(p.column, n)) : clear(g, p.row - 1, (n) => at(p.column, n)));
  const [halfWide, halfHigh] = [BLOCK.width / 2, BLOCK.height / 2];
  const sideX = (middle: number, to: number): number => middle + (to > middle ? halfWide : -halfWide);
  const sideY = (middle: number, to: number): number => middle + (to > middle ? halfHigh : -halfHigh);

  const [c1, c2, r1, r2] = [Math.min(a.column, b.column), Math.max(a.column, b.column), Math.min(a.row, b.row), Math.max(a.row, b.row)];
  if (a.row === b.row && clear(c1 + 1, c2 - 1, (n) => at(n, a.row))) add((o) => [[sideX(ax, bx), ay + o], [sideX(bx, ax), by + o]]);
  if (a.column === b.column && clear(r1 + 1, r2 - 1, (n) => at(a.column, n))) add((o) => [[ax + o, sideY(ay, by)], [bx + o, sideY(by, ay)]]);
  if (a.row !== b.row && a.column !== b.column) {
    if (rowFree(a, b.column > a.column ? b.column : b.column + 1) && !at(b.column, a.row) && columnFree(b, a.row > b.row ? a.row : a.row + 1)) add((o) => [[sideX(ax, bx), ay + o], [bx + o, ay + o], [bx + o, sideY(by, ay)]]);
    if (columnFree(a, b.row > a.row ? b.row : b.row + 1) && !at(a.column, b.row) && rowFree(b, a.column > b.column ? a.column : a.column + 1)) add((o) => [[ax + o, sideY(ay, by)], [ax + o, by + o], [sideX(bx, ax), by + o]]);
  }
  for (let g = 0; g <= size.columns; g++) {
    const x = beforeColumn(g, size.columns);
    if (a.row !== b.row && rowFree(a, g) && rowFree(b, g)) add((o) => [[sideX(ax, x), ay + o], [x + o, ay + o], [x + o, by + o], [sideX(bx, x), by + o]]);
  }
  for (let g = 0; g <= size.rows; g++) {
    const y = beforeRow(g, size.rows);
    if (a.column !== b.column && columnFree(a, g) && columnFree(b, g)) add((o) => [[ax + o, sideY(ay, y)], [ax + o, y + o], [bx + o, y + o], [bx + o, sideY(by, y)]]);
  }
  found.sort((p, q) => p.bends - q.bends || p.length - q.length);
  const out = found.map((f) => f.points);
  const x = beforeColumn(b.column > a.column ? a.column + 1 : a.column);
  const y = beforeRow(a.row > b.row ? b.row + 1 : b.row);
  out.push((o) => [[sideX(ax, x), ay + o], [x + o, ay + o], [x + o, y + o], [bx + o, y + o], [bx + o, sideY(by, y)]]);
  return out;
}

interface Stretch { flat: boolean; at: number; from: number; to: number }
const stretches = (points: readonly Point[]): Stretch[] => points.slice(1).map((q, n) => {
  const p = points[n] as Point;
  const flat = p[1] === q[1];
  const [from, to] = flat ? [p[0], q[0]] : [p[1], q[1]];
  return { flat, at: flat ? p[1] : p[0], from: Math.min(from, to), to: Math.max(from, to) };
});
/** How far lines that would lie on each other are kept apart; the furthest still leaves a gutter free. */
const OFFSETS = [0, 14, -14, 28, -28] as const;
const APART = 10;

export interface PatternInput {
  pattern: Pattern;
  roles: readonly PatternRole[];
  links: readonly PatternLink[];
  /** The application chosen in **Show for**, with its results by role. */
  shown?: { name: string; results: ReadonlyMap<string, RoleRow> } | null;
  /** Where a block stands while it is moved, or until the register has saved it. */
  moved?: ReadonlyMap<string, Place | null>;
}
export interface PatternPicture extends Picture {
  cells: Map<string, Place>;
}
export function patternPicture({ pattern, roles, links, shown = null, moved = new Map() }: PatternInput): PatternPicture {
  const stored = (key: string, place: Place | null | undefined): Place | null => (moved.has(key) ? (moved.get(key) ?? null) : (place ?? null));
  const joined = links.map((l) => ({ link: l, from: endOf(l.from), to: endOf(l.to) })).sort((a, b) => byText(a.link.id, b.link.id));
  const { cells, apart } = places(
    [{ key: APPLICATION, name: '', place: stored(APPLICATION, pattern.application_place) }, ...roles.map((r) => ({ key: r.id, name: r.name, place: stored(r.id, r.place) }))],
    joined,
  );
  const size = { columns: Math.max(...[...cells.values()].map((p) => p.column)) + 1, rows: Math.max(...[...cells.values()].map((p) => p.row)) + 1 };
  const spot = (key: string) => {
    const p = cells.get(key) as Place;
    return { key, x: left(p.column), y: top(p.row), ...BLOCK };
  };
  const blocks: PictureBlock[] = [
    { ...spot(APPLICATION), form: 'square', double: true, dashed: false, tone: 'main', title: shown?.name ?? t('register-block-application'), lines: shown === null ? [] : [t('register-type-application')] },
    ...roles.map((r): PictureBlock => {
      const row = shown?.results.get(r.id);
      return {
        ...spot(r.id), form: FORMS[r.block ?? 'service'], double: false, dashed: !r.required, tone: row === undefined ? 'plain' : TONES[row.result], title: r.name,
        lines: [`${t(`register-block-${kebab(r.block ?? 'service')}`)} · ${t(r.required ? 'register-role-required' : 'register-role-optional')}`, ...(row === undefined ? [] : [wordsOfResult(row)])],
      };
    }),
  ];
  const order = (b: { key: string }): number => id(cells.get(b.key) as Place);
  blocks.sort((a, b) => order(a) - order(b));

  const forms = new Map(blocks.map((b) => [b.key, b.form]));
  const names = new Map(roles.map((r) => [r.id, r.name]));
  const taken = new Set([...cells.values()].map(id));
  const used: Stretch[] = [];
  const free = (points: readonly Point[]): boolean => stretches(points).every((s) => !used.some((u) => u.flat === s.flat && Math.abs(u.at - s.at) < APART && u.from < s.to && s.from < u.to));
  const written: { x: number; y: number; width: number; height: number }[] = [];
  const lines: PictureLine[] = joined.filter((l) => cells.has(l.from) && cells.has(l.to) && l.from !== l.to).map(({ link, from, to }) => {
    const [way] = ways(cells.get(from) as Place, cells.get(to) as Place, taken, size);
    const draw = way as (off: number) => Point[];
    const off = OFFSETS.find((o) => free(draw(o))) ?? 0;
    const points = draw(off);
    used.push(...stretches(points));
    // The outline of some shapes is inside the block's edge, away from its middle.
    const reach = (n: number, next: number, key: string): void => {
      const [p, q] = [points[n] as Point, points[next] as Point];
      if (p[1] === q[1]) points[n] = [p[0] + Math.sign(q[0] - p[0]) * -edgeInset(forms.get(key) ?? 'square', BLOCK.height, off), p[1]];
    };
    reach(0, 1, from);
    reach(points.length - 1, points.length - 2, to);
    const spoken = link.label || t(`register-link-${kebab(link.link)}`);
    // Words on an upright stretch have the width of a gutter, those on a flat one its length.
    const { label, at } = placeLabel(points, spoken, (length, flat) => (flat ? Math.max(length - 26, LETTER * 6) : GAP.across - 12), written);
    return { key: link.id, from, to, points, style: STYLES[link.link], tone: 'plain', label, at, words: linkWords(link, names) };
  });
  return {
    width: MARGIN.x * 2 + size.columns * CELL.width - GAP.across,
    height: MARGIN.y * 2 + size.rows * CELL.height - GAP.down,
    blocks, lines, cells,
    headings: apart === null ? [] : [{ x: left(apart), y: 10, width: BLOCK.width, text: t('register-block-apart') }],
  };
}

/** The cell a point of the picture is in, or `null` outside the grid. */
export function cellAt(x: number, y: number): Place | null {
  const column = Math.floor((x - MARGIN.x + GAP.across / 2) / CELL.width);
  const row = Math.floor((y - MARGIN.y + GAP.down / 2) / CELL.height);
  return column < 0 || row < 0 || column >= GRID || row >= GRID ? null : { column, row };
}
export const cornerOf = (p: Place): { x: number; y: number } => ({ x: left(p.column), y: top(p.row) });
/** The next free cell from `from` in a direction, or `null` when the grid ends first. */
export function nextFree(cells: ReadonlyMap<string, Place>, key: string, from: Place, step: { column: number; row: number }): Place | null {
  const taken = new Set([...cells].filter(([k]) => k !== key).map(([, p]) => id(p)));
  for (let p = { column: from.column + step.column, row: from.row + step.row }; p.column >= 0 && p.row >= 0 && p.column < GRID && p.row < GRID; p = { column: p.column + step.column, row: p.row + step.row }) {
    if (!taken.has(id(p))) return p;
  }
  return null;
}
