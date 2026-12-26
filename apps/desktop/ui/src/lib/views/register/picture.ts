// The pictures of the architecture register (ScreensModule.md SM-RG-21, SM-RG-23, SM-RG-30): the shapes of
// blocks, and what the screen and the PDF are both given to draw. Nothing here reads the register or the
// window, so the same input always gives the same picture.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-21
// spec: ordin-desktop/components/ScreensModule#SM-RG-30
import type { BoxForm, LineStyle, Tone } from '../../service-api/register.gen';

export type Point = [number, number];
/** The forms of the PDF, and a rectangle with a title bar. */
export type Form = BoxForm | 'screen';

export interface PictureBlock {
  key: string;
  x: number;
  y: number;
  width: number;
  height: number;
  form: Form;
  double: boolean;
  dashed: boolean;
  tone: Tone;
  title: string;
  /** The words under the title. */
  lines: string[];
}
export interface PictureLine {
  key: string;
  from: string;
  to: string;
  points: Point[];
  style: LineStyle;
  tone: Tone;
  /** The words on the line, shortened to the room there is, and the middle of where they stand. */
  label: string;
  at: Point;
  /** The whole connection as a sentence. */
  words: string;
}
export interface Picture {
  width: number;
  height: number;
  blocks: PictureBlock[];
  lines: PictureLine[];
  headings: { x: number; y: number; width: number; text: string }[];
}

/** A block's outline as SVG path data from its own top left corner; `detail` is the mark inside it, without a fill. */
export function outline(form: Form, w: number, h: number, inset = 0): { body: string; detail: string } {
  const [l, t, r, b] = [inset, inset, w - inset, h - inset];
  const [cx, cy] = [w / 2, h / 2];
  switch (form) {
    case 'drum': {
      const e = 8;
      return { body: `M${l},${t + e} A${cx - l},${e} 0 0 1 ${r},${t + e} V${b - e} A${cx - l},${e} 0 0 1 ${l},${b - e} Z`, detail: `M${l},${t + e} A${cx - l},${e} 0 0 0 ${r},${t + e}` };
    }
    case 'pipe': {
      const e = 9;
      return { body: `M${l + e},${t} H${r - e} A${e},${cy - t} 0 0 1 ${r - e},${b} H${l + e} A${e},${cy - t} 0 0 1 ${l + e},${t} Z`, detail: `M${r - e},${t} A${e},${cy - t} 0 0 0 ${r - e},${b}` };
    }
    case 'hexagon': {
      const e = HEXAGON_POINT;
      return { body: `M${l + e},${t} H${r - e} L${r},${cy} L${r - e},${b} H${l + e} L${l},${cy} Z`, detail: '' };
    }
    case 'shield':
      return { body: `M${l},${t + 6} Q${cx / 2},${t + 6} ${cx},${t} Q${cx * 1.5},${t + 6} ${r},${t + 6} V${h * 0.62} Q${r},${h * 0.86} ${cx},${b} Q${l},${h * 0.86} ${l},${h * 0.62} Z`, detail: '' };
    case 'cloud': {
      const at = (x: number, y: number): string => `${l + (r - l) * x},${t + (b - t) * y}`;
      return {
        body: `M${at(0.14, 0.94)} C${at(-0.03, 0.94)} ${at(-0.03, 0.46)} ${at(0.1, 0.42)} C${at(0.08, 0.1)} ${at(0.26, 0.02)} ${at(0.35, 0.16)} C${at(0.44, -0.05)} ${at(0.64, -0.05)} ${at(0.7, 0.14)} C${at(0.82, 0.02)} ${at(0.94, 0.16)} ${at(0.91, 0.4)} C${at(1.03, 0.48)} ${at(1.03, 0.94)} ${at(0.86, 0.94)} Z`,
        detail: '',
      };
    }
    default: {
      const c = form === 'rounded' ? 10 : 4;
      return {
        body: `M${l + c},${t} H${r - c} Q${r},${t} ${r},${t + c} V${b - c} Q${r},${b} ${r - c},${b} H${l + c} Q${l},${b} ${l},${b - c} V${t + c} Q${l},${t} ${l + c},${t} Z`,
        detail: form === 'screen' ? `M${l},${t + SCREEN_BAR} H${r}` : '',
      };
    }
  }
}
const HEXAGON_POINT = 16;
export const SCREEN_BAR = 10;
/** How far inside a block's left or right edge its outline is, `off` from the middle of that edge. */
export const edgeInset = (form: Form, height: number, off: number): number => (form === 'hexagon' ? (HEXAGON_POINT * Math.abs(off)) / (height / 2) : 0);

export const pathOf = (points: readonly Point[]): string => points.map(([x, y], n) => `${n === 0 ? 'M' : 'L'}${round(x)},${round(y)}`).join(' ');
const round = (n: number): number => Math.round(n * 10) / 10;

/** The straight pieces of a curve. */
export const CURVE_STEPS = 12;
/** A smooth way between two points as short straight pieces, which the PDF can draw too. */
export function curve(a: Point, b: Point, reachA: number, reachB: number): Point[] {
  return Array.from({ length: CURVE_STEPS + 1 }, (_, n): Point => {
    const s = n / CURVE_STEPS;
    const [p, q, r, u] = [(1 - s) ** 3, 3 * (1 - s) ** 2 * s, 3 * (1 - s) * s ** 2, s ** 3];
    return [p * a[0] + q * (a[0] + reachA) + r * (b[0] + reachB) + u * b[0], (p + q) * a[1] + (r + u) * b[1]];
  });
}

/** The width a letter of a line's words is counted as. */
export const LETTER = 6;
/** `text` cut to `room`, with an ellipsis when it was cut. */
export function fitted(text: string, room: number): string {
  const most = Math.max(3, Math.floor(room / LETTER));
  return text.length <= most ? text : `${text.slice(0, most - 1).trimEnd()}…`;
}

interface Area { x: number; y: number; width: number; height: number }
const LABEL_HEIGHT = 16;
/** Where the words of a line stand: on its longest stretch, off the words already placed. `taken` gains the place. */
export function placeLabel(points: readonly Point[], text: string, room: (length: number, flat: boolean) => number, taken: Area[]): { label: string; at: Point } {
  const stretches = points.slice(1).map((b, n) => {
    const a = points[n] as Point;
    return { a, b, flat: a[1] === b[1], length: Math.abs(b[0] - a[0]) + Math.abs(b[1] - a[1]) };
  }).sort((a, b) => b.length - a.length);
  const covered = (area: Area): boolean => taken.some((t) => area.x < t.x + t.width && t.x < area.x + area.width && area.y < t.y + t.height && t.y < area.y + area.height);
  let first: { label: string; at: Point; area: Area } | null = null;
  for (const s of stretches) {
    const label = fitted(text, room(s.length, s.flat));
    for (const share of [0.5, 0.35, 0.65, 0.2, 0.8]) {
      const at: Point = [s.a[0] + (s.b[0] - s.a[0]) * share, s.a[1] + (s.b[1] - s.a[1]) * share];
      const width = label.length * LETTER + 6;
      const found = { label, at, area: { x: at[0] - width / 2, y: at[1] - LABEL_HEIGHT / 2, width, height: LABEL_HEIGHT } };
      first ??= found;
      if (covered(found.area)) continue;
      taken.push(found.area);
      return found;
    }
  }
  if (first === null) return { label: '', at: points[0] ?? [0, 0] };
  taken.push(first.area);
  return first;
}
