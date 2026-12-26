// A target as a picture (ScreensModule.md SM-RG-23): its items in three columns, joined by their links, as
// they are today, at the target's date, or both. An item stands in the same place in all three.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-23
import { t } from '../../i18n/fluent';
import type { CoreType, Outcome, Tone } from '../../service-api/register.gen';
import type { LineRow, ViewLink, ViewNode } from './planning-model';
import { curve, CURVE_STEPS, type Picture, type PictureBlock, type PictureLine, type Point } from './picture';
import { kebab, kindWords, TYPE_GROUPS } from './register-model';

export const SHOWN = ['today', 'target', 'both'] as const;
export type Shown = (typeof SHOWN)[number];
export const COLUMNS = ['business', 'applications', 'technology'] as const;

const ITEM = { width: 210, height: 62 } as const;
const ACROSS = 150;
const DOWN = 16;
const TOP = 34;
const SIDE = 40;

const columnOf = (type: CoreType): number => {
  if (type === 'platform') return 1;
  if (type === 'data_object') return 2;
  return Math.max(0, TYPE_GROUPS.findIndex((g) => g.types.includes(type)));
};
const TONES: Readonly<Record<Outcome, Tone>> = { keep: 'good', introduce: 'main', change: 'waiting', replace: 'danger', retire: 'danger' };

/** What each new item replaces, by the key of its node. */
export const replacedBy = (rows: readonly LineRow[]): Map<string, string> =>
  new Map(rows.filter((r) => r.outcome === 'replace').map((r) => [r.replacement?.id ?? `line:${r.line}:with`, r.name]));

/** The outcome of an item in words: "Change", or "New, replaces Billing". */
export function outcomeWords(n: ViewNode, replaces: ReadonlyMap<string, string>): string {
  if (n.outcome === null) return t('register-target-context');
  const old = replaces.get(n.key);
  const outcome = old !== undefined && (n.outcome === 'introduce' || n.outcome === 'replace') ? t('register-target-new-replaces', { name: old }) : t(`register-target-outcome-${n.outcome}`);
  return n.status === 'met' ? t('register-target-outcome-done', { outcome }) : outcome;
}
const toneOf = (n: ViewNode, replaces: ReadonlyMap<string, string>): Tone => (n.outcome === null ? 'quiet' : n.outcome === 'replace' && replaces.has(n.key) ? 'main' : TONES[n.outcome]);

const byText = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);
const SWEEPS = 4;
/** Each column's keys from the top: items with a line first, and those that are linked close to each other. */
export function arrange(nodes: readonly ViewNode[], links: readonly ViewLink[]): string[][] {
  const near = new Map<string, string[]>(nodes.map((n) => [n.key, []]));
  for (const l of links) {
    if (!near.has(l.from) || !near.has(l.to)) continue;
    near.get(l.from)?.push(l.to);
    near.get(l.to)?.push(l.from);
  }
  const columns: ViewNode[][] = COLUMNS.map(() => []);
  for (const n of nodes) columns[columnOf(n.core_type)]?.push(n);
  const fixed = (a: ViewNode, b: ViewNode): number => Number(a.context) - Number(b.context);
  const row = new Map<string, number>();
  const number = (column: ViewNode[]): void => column.forEach((n, i) => row.set(n.key, i));
  for (const column of columns) {
    column.sort((a, b) => fixed(a, b) || byText(a.name, b.name) || byText(a.key, b.key));
    number(column);
  }
  for (let sweep = 0; sweep < SWEEPS; sweep++) {
    for (const column of sweep % 2 === 0 ? columns : [...columns].reverse()) {
      const mean = new Map(column.map((n) => {
        const rows = (near.get(n.key) ?? []).map((k) => row.get(k) ?? 0);
        return [n.key, rows.length === 0 ? (row.get(n.key) ?? 0) : rows.reduce((a, r) => a + r, 0) / rows.length];
      }));
      column.sort((a, b) => fixed(a, b) || (mean.get(a.key) ?? 0) - (mean.get(b.key) ?? 0) || (row.get(a.key) ?? 0) - (row.get(b.key) ?? 0));
      number(column);
    }
  }
  return columns.map((c) => c.map((n) => n.key));
}

export function targetPicture(nodes: readonly ViewNode[], links: readonly ViewLink[], rows: readonly LineRow[], shown: Shown): Picture {
  const replaces = replacedBy(rows);
  const columns = arrange(nodes, links);
  const place = new Map(columns.flatMap((keys, c) => keys.map((key, r) => [key, { column: c, x: SIDE + c * (ITEM.width + ACROSS), y: TOP + r * (ITEM.height + DOWN) }] as const)));
  const seen = (x: { today: boolean; target: boolean }): boolean => (shown === 'both' ? x.today || x.target : x[shown]);
  const byKey = new Map(nodes.map((n) => [n.key, n]));
  const drawn = new Set(nodes.filter(seen).map((n) => n.key));
  const blocks = columns.flat().filter((key) => drawn.has(key)).map((key): PictureBlock => {
    const n = byKey.get(key) as ViewNode;
    const at = place.get(key) as { x: number; y: number };
    return {
      key, x: at.x, y: at.y, ...ITEM, form: 'square', title: n.name, tone: toneOf(n, replaces),
      double: shown === 'both' && n.target && !n.today, dashed: shown === 'both' && n.today && !n.target,
      lines: [t(`register-type-${kebab(n.core_type)}`), outcomeWords(n, replaces)],
    };
  });
  const lines = links.filter((l) => seen(l) && drawn.has(l.from) && drawn.has(l.to)).map((l): PictureLine => {
    const [a, b] = [place.get(l.from), place.get(l.to)] as { column: number; x: number; y: number }[] as [{ column: number; x: number; y: number }, { column: number; x: number; y: number }];
    const [y1, y2] = [a.y + ITEM.height / 2, b.y + ITEM.height / 2];
    const right = b.column >= a.column;
    const from: Point = [a.x + (right ? ITEM.width : 0), y1];
    // Within a column the line loops round on the right, further out the longer it is.
    const loop = 24 + Math.min(80, Math.abs(y2 - y1) / 6);
    const points = b.column === a.column
      ? curve(from, [b.x + ITEM.width, y2], loop, loop)
      : curve(from, [b.x + (right ? 0 : ITEM.width), y2], right ? ACROSS / 2 : -ACROSS / 2, right ? -ACROSS / 2 : ACROSS / 2);
    const names = { from: byKey.get(l.from)?.name ?? '', to: byKey.get(l.to)?.name ?? '' };
    const old = l.assumed ? (replaces.get(l.from) ?? replaces.get(l.to)) : undefined;
    const kind = kindWords([l.kind]);
    const words = t('register-target-link', { ...names, kind });
    return {
      key: `${l.from}|${l.kind}|${l.to}`, from: l.from, to: l.to, points, tone: 'plain', style: l.assumed ? 'dashed' : 'solid',
      label: old === undefined ? kind : t('register-target-taken-over', { name: old }), at: points[CURVE_STEPS / 2] as Point,
      words: old === undefined ? words : t('register-link-labelled', { words, label: t('register-target-taken-over', { name: old }) }),
    };
  });
  const tallest = Math.max(1, ...columns.map((c) => c.length));
  return {
    width: SIDE * 2 + COLUMNS.length * (ITEM.width + ACROSS) - ACROSS + 60, height: TOP + tallest * (ITEM.height + DOWN),
    blocks, lines,
    headings: COLUMNS.map((c, n) => ({ x: SIDE + n * (ITEM.width + ACROSS), y: 6, width: ITEM.width, text: t(`register-target-column-${c}`) })),
  };
}
