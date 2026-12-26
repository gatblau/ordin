// The parts a PDF of the register is made of (ScreensModule.md SM-RG-29), kept within the limits of
// `register.save_pdf` (ServiceApi.md SVC-RG-6): long texts and tables go on in a further part, words too
// long for their place are cut, and nothing is drawn outside its drawing.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-29
import { stripIsolates } from '../../i18n/fluent';
import type { BoxForm, DocPart, DocSection, DocShape, LineStyle, Tone } from '../../service-api/register.gen';
import type { Point } from './picture';

const TEXT_MAX = 20_000;
const SAYS_MAX = 2_000;
const CELL_MAX = 500;
const ROWS_MAX = 5_000;
const PARTS_MAX = 20;
const HEADING_MAX = 200;
const LINE_MAX = 200;
const LABEL_MAX = 80;
/** The most shapes and the greatest side of one drawing. */
export const SHAPES_MAX = 5_000;
export const SIDE_MAX = 20_000;
/** The columns of one table beside the row names. */
const COLUMNS_MAX = 11;

const cut = (text: string, most: number): string => {
  const letters = Array.from(text);
  return letters.length <= most ? text : `${letters.slice(0, most - 1).join('')}…`;
};
/** The PDF's own fonts have no arrow, and none of the marks that keep a name's direction apart. */
const written = (text: string): string => stripIsolates(text).replaceAll('→', '->');

/** A text; blank lines are kept, and one that is too long goes on in another. */
export function text(lines: readonly (string | null | undefined | false)[]): DocPart[] {
  const parts: DocPart[] = [];
  let held = '';
  const put = (): void => {
    if (held !== '') parts.push({ part: 'text', text: held });
    held = '';
  };
  for (const line of lines) {
    if (!line) continue;
    for (let rest = Array.from(written(line)); rest.length > 0; rest = rest.slice(TEXT_MAX)) {
      const piece = rest.slice(0, TEXT_MAX).join('');
      if (held.length + piece.length + 1 > TEXT_MAX) put();
      held = held === '' ? piece : `${held}\n${piece}`;
    }
  }
  put();
  return parts;
}

/** A table whose first column names its rows; more than 11 further columns make more tables, each with the names. */
export function table(columns: readonly string[], rows: readonly (readonly string[])[]): DocPart[] {
  if (rows.length === 0) return [];
  const cells = (row: readonly string[]): string[] => row.map((c) => cut(written(c), CELL_MAX));
  const parts: DocPart[] = [];
  for (let c = 1; c === 1 || c < columns.length; c += COLUMNS_MAX) {
    const pick = (row: readonly string[]): string[] => cells([row[0] ?? '', ...row.slice(c, c + COLUMNS_MAX)]);
    for (let r = 0; r < rows.length; r += ROWS_MAX) parts.push({ part: 'table', columns: pick(columns), rows: rows.slice(r, r + ROWS_MAX).map(pick) });
  }
  return parts;
}

/** The section, going on under the same heading when it has more parts than one may hold; none when it is empty. */
export function section(heading: string, parts: readonly DocPart[]): DocSection[] {
  const out: DocSection[] = [];
  for (let n = 0; n < parts.length; n += PARTS_MAX) out.push({ heading: cut(written(heading), HEADING_MAX), parts: parts.slice(n, n + PARTS_MAX) });
  return out;
}

/** The width a letter is counted as, as a share of its size. */
const WIDE = 0.54;
const round = (n: number): number => Math.round(n * 10) / 10;

/** One drawing, whose shapes are added in the order they are drawn. */
export class Drawing {
  readonly shapes: DocShape[] = [];
  readonly width: number;
  readonly height: number;
  /** Whole sides, so that no rounding below can pass them. */
  constructor(width: number, height: number) {
    this.width = Math.max(1, Math.ceil(width));
    this.height = Math.max(1, Math.ceil(height));
  }

  #x = (x: number): number => round(Math.min(this.width, Math.max(0, x)));
  #y = (y: number): number => round(Math.min(this.height, Math.max(0, y)));

  box(x: number, y: number, width: number, height: number, more: { form?: BoxForm; tone?: Tone; dashed?: boolean; lines?: readonly string[] } = {}): void {
    const [left, top] = [this.#x(x), this.#y(y)];
    // Kept a tenth inside the drawing's own edge: the sum is made again with fewer digits where it is checked.
    const side = (to: number, from: number): number => Math.max(0, Math.floor((to - from) * 10) / 10);
    this.shapes.push({
      shape: 'box', x: left, y: top, width: side(Math.min(this.width - 0.1, x + width), left), height: side(Math.min(this.height - 0.1, y + height), top),
      form: more.form ?? 'square', tone: more.tone ?? 'plain', dashed: more.dashed ?? false, lines: (more.lines ?? []).filter((l) => l !== '').slice(0, 4).map((l) => cut(written(l), LINE_MAX)),
    });
  }
  line(points: readonly Point[], more: { style?: LineStyle; arrow?: boolean; tone?: Tone } = {}): void {
    this.shapes.push({ shape: 'line', points: points.map(([x, y]) => [this.#x(x), this.#y(y)]), style: more.style ?? 'solid', arrow: more.arrow ?? false, tone: more.tone ?? 'plain' });
  }
  /** Words on white with their middle at `at`: the label of a line too short to be seen. */
  label([x, y]: Point, words: string): void {
    if (words === '') return;
    this.shapes.push({ shape: 'line', points: [[this.#x(x - 0.5), this.#y(y)], [this.#x(x + 0.5), this.#y(y)]], style: 'solid', arrow: false, tone: 'plain', label: cut(written(words), LABEL_MAX) });
  }
  /** Words from `x`, or with their middle there, on the line `y`; cut to `width` when they are longer. */
  words(x: number, y: number, words: string, more: { size?: number; bold?: boolean; width?: number; middle?: boolean } = {}): void {
    const size = more.size ?? 10;
    const letter = size * WIDE * (more.bold ? 1.07 : 1);
    const fits = cut(written(words), Math.min(LINE_MAX, more.width === undefined ? LINE_MAX : Math.max(2, Math.floor(more.width / letter))));
    if (fits.trim() === '') return;
    this.shapes.push({ shape: 'words', x: this.#x(more.middle ? x - (Array.from(fits).length * letter) / 2 : x), y: this.#y(y), size, bold: more.bold ?? false, text: fits });
  }
  part(says: string): DocPart {
    return { part: 'drawing', width: this.width, height: this.height, shapes: this.shapes, says: cut(written(says), SAYS_MAX) };
  }
}
