// A picture of the register as a file (ScreensModule.md SM-RG-55): a PNG, and a draw.io file whose lines stay
// joined to their shapes. Both hold the whole picture whatever the zoom, on white, in the colours of the PDF.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-55
import type { BackendHandle } from '../../backend/backend';
import { stripIsolates, t } from '../../i18n/fluent';
import type { LineStyle, Tone } from '../../service-api/register.gen';
import type { ServiceError } from '../../service-api/types.gen';
import { type Form, outline, pathOf, type Picture, type PictureBlock, type PictureLine, type Point } from './picture';
import { cancelled, fileNameOf, outcome } from './register-model';

/** The shapes and lines of a picture, each with its word. */
export interface Keys {
  shapes: { form: Form; double?: boolean; dashed?: boolean; word: string }[];
  lines: { style: LineStyle; word: string }[];
}
export interface Shot { name: string; picture: Picture; keys: Keys }
export type FileKind = 'pdf' | 'png' | 'drawio';
export interface SavedWords { said: string | null; error: ServiceError | null }

/** Fill and edge of each tone, as in the PDF (OrdinDesktop.md DSK-RG-5). */
const TONES: Readonly<Record<Tone, readonly [string, string]>> = {
  plain: ['#ffffff', '#595959'], main: ['#e0ebfc', '#294f9e'], good: ['#def2e0', '#216b2e'],
  waiting: ['#fff2d1', '#85570a'], danger: ['#fce3de', '#9e241c'], quiet: ['#f2f2f2', '#808080'],
};
const INK = '#1a1a1a';
const LINE = '#595959';
const DASHES: Readonly<Record<LineStyle, number[]>> = { solid: [], dashed: [8, 5], dotted: [1.5, 5], double: [] };

// ---- PNG ----

const FONT = 'Helvetica, Arial, sans-serif';
const TITLE = 13;
const WORDS = 11;
const EDGE = 16;
const KEY = { width: 36, height: 18, row: 26, gap: 20 } as const;
const SIDE_MAX = 8000;
/** The base64 of 20 MiB, which is what `files.save_picture` takes. */
const B64_MAX = Math.ceil((20 * 1024 * 1024) / 3) * 4;

/** `text` on at most `most` lines of `width`, the last one cut with an ellipsis. */
function wrapped(ctx: CanvasRenderingContext2D, text: string, width: number, most: number): string[] {
  const fits = (s: string): boolean => ctx.measureText(s).width <= width;
  const cut = (s: string): string => {
    if (fits(s)) return s;
    let n = s.length - 1;
    while (n > 1 && !fits(`${s.slice(0, n).trimEnd()}…`)) n -= 1;
    return `${s.slice(0, n).trimEnd()}…`;
  };
  const out: string[] = [];
  let rest = text.split(/\s+/).filter(Boolean);
  while (rest.length > 0 && out.length < most) {
    let n = out.length === most - 1 ? rest.length : 1;
    while (out.length < most - 1 && n < rest.length && fits(rest.slice(0, n + 1).join(' '))) n += 1;
    out.push(cut(rest.slice(0, n).join(' ')));
    rest = rest.slice(n);
  }
  return out;
}

function drawBlock(ctx: CanvasRenderingContext2D, b: PictureBlock): void {
  const [fill, edge] = TONES[b.tone];
  const o = outline(b.form, b.width, b.height);
  ctx.save();
  ctx.translate(b.x, b.y);
  ctx.fillStyle = fill;
  ctx.strokeStyle = edge;
  ctx.lineWidth = 1.4;
  ctx.setLineDash(b.dashed ? [6, 4] : []);
  ctx.fill(new Path2D(o.body));
  ctx.stroke(new Path2D(o.body));
  if (o.detail !== '') ctx.stroke(new Path2D(o.detail));
  if (b.double) ctx.stroke(new Path2D(outline(b.form, b.width, b.height, 4).body));
  ctx.fillStyle = INK;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  const room = b.width - 24;
  ctx.font = `bold ${TITLE}px ${FONT}`;
  const title = wrapped(ctx, stripIsolates(b.title), room, 2);
  const step = (size: number): number => size * 1.25;
  let y = (b.height - title.length * step(TITLE) - b.lines.length * step(WORDS)) / 2;
  if (b.form === 'screen' || b.form === 'drum') y += 4;
  const say = (text: string, size: number): void => {
    ctx.fillText(text, b.width / 2, y + step(size) / 2);
    y += step(size);
  };
  for (const line of title) say(line, TITLE);
  ctx.font = `${WORDS}px ${FONT}`;
  for (const line of b.lines) say(wrapped(ctx, stripIsolates(line), room, 1)[0] ?? '', WORDS);
  ctx.restore();
}

/** The head of an arrow that ends at the last point. */
function head(points: readonly Point[]): string {
  const to = points[points.length - 1] as Point;
  const from = [...points].reverse().find((p) => Math.hypot(p[0] - to[0], p[1] - to[1]) > 1) ?? to;
  const angle = Math.atan2(to[1] - from[1], to[0] - from[0]);
  const at = (turn: number): string => `${to[0] - 9 * Math.cos(angle + turn)},${to[1] - 9 * Math.sin(angle + turn)}`;
  return `M${to[0]},${to[1]} L${at(0.45)} L${at(-0.45)} Z`;
}
function drawLine(ctx: CanvasRenderingContext2D, d: string, style: LineStyle, tip: string): void {
  ctx.save();
  ctx.strokeStyle = LINE;
  ctx.lineWidth = style === 'double' ? 5 : style === 'dotted' ? 2.4 : 1.6;
  ctx.lineCap = style === 'dotted' ? 'round' : 'butt';
  ctx.setLineDash(DASHES[style]);
  ctx.stroke(new Path2D(d));
  if (style === 'double') {
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 2;
    ctx.stroke(new Path2D(d));
  }
  ctx.fillStyle = LINE;
  ctx.fill(new Path2D(tip));
  ctx.restore();
}

/** Where each key of the explanation stands under the picture, and how high they are together. */
function keyRows(ctx: CanvasRenderingContext2D, keys: Keys, width: number): { places: Point[]; height: number } {
  ctx.font = `${WORDS}px ${FONT}`;
  let [x, y] = [0, 0];
  const places = [...keys.shapes, ...keys.lines].map((k): Point => {
    const wide = KEY.width + 6 + ctx.measureText(stripIsolates(k.word)).width;
    if (x > 0 && x + wide > width) [x, y] = [0, y + KEY.row];
    const at: Point = [x, y];
    x += wide + KEY.gap;
    return at;
  });
  return { places, height: places.length === 0 ? 0 : y + KEY.row };
}

/** Draws the picture on `canvas`, which takes the size it needs. */
export function drawPicture(canvas: HTMLCanvasElement, { picture, keys }: Shot): void {
  const ctx = canvas.getContext('2d');
  if (ctx === null) throw new Error('no canvas');
  const explained = keyRows(ctx, keys, picture.width);
  const width = picture.width + 2 * EDGE;
  const height = picture.height + 2 * EDGE + (explained.height > 0 ? explained.height + EDGE : 0);
  const scale = Math.min(2, SIDE_MAX / width, SIDE_MAX / height);
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  ctx.scale(scale, scale);
  ctx.fillStyle = '#ffffff';
  ctx.fillRect(0, 0, width, height);
  ctx.translate(EDGE, EDGE);
  for (const l of picture.lines) if (l.points.length > 1) drawLine(ctx, pathOf(l.points), l.style, head(l.points));
  for (const b of picture.blocks) drawBlock(ctx, b);
  ctx.fillStyle = INK;
  ctx.textBaseline = 'middle';
  ctx.font = `bold ${TITLE}px ${FONT}`;
  for (const h of picture.headings) ctx.fillText(wrapped(ctx, stripIsolates(h.text), h.width, 1)[0] ?? '', h.x, h.y + TITLE / 2);
  ctx.font = `${WORDS}px ${FONT}`;
  ctx.textAlign = 'center';
  for (const l of picture.lines) {
    if (l.label === '') continue;
    const label = stripIsolates(l.label);
    const wide = ctx.measureText(label).width + 6;
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(l.at[0] - wide / 2, l.at[1] - WORDS * 0.65, wide, WORDS * 1.3);
    ctx.fillStyle = INK;
    ctx.fillText(label, l.at[0], l.at[1]);
  }
  ctx.translate(0, picture.height + EDGE);
  ctx.textAlign = 'left';
  [...keys.shapes, ...keys.lines].forEach((k, n) => {
    const [x, y] = explained.places[n] as Point;
    ctx.save();
    ctx.translate(x, y);
    if ('style' in k) drawLine(ctx, `M0,${KEY.height / 2} H${KEY.width}`, k.style, head([[0, KEY.height / 2], [KEY.width, KEY.height / 2]]));
    else {
      // Drawn at the size a block has, so that its form is the same, and made small.
      const size = { width: 90, height: 45 };
      ctx.save();
      ctx.scale(KEY.width / size.width, KEY.height / size.height);
      drawBlock(ctx, { key: '', x: 0, y: 0, ...size, form: k.form, double: k.double ?? false, dashed: k.dashed ?? false, tone: 'plain', title: '', lines: [] });
      ctx.restore();
    }
    ctx.fillStyle = INK;
    ctx.fillText(stripIsolates(k.word), KEY.width + 6, KEY.height / 2);
    ctx.restore();
  });
}

/** The picture's PNG in base64, or `null` when it cannot be drawn or is too large to save. */
export function pngOf(shot: Shot, canvas: HTMLCanvasElement = document.createElement('canvas')): string | null {
  try {
    drawPicture(canvas, shot);
    const png = /^data:image\/png;base64,(.+)$/.exec(canvas.toDataURL('image/png'))?.[1];
    return png === undefined || png.length > B64_MAX ? null : png;
  } catch {
    return null;
  }
}

// ---- draw.io ----

const escaped = (s: string): string => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
/** Words as they stand in the file: without direction marks and without what XML does not allow. */
// eslint-disable-next-line no-control-regex
const plain = (s: string): string => stripIsolates(s).replaceAll(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\ufffe\uffff]/g, '');
const n1 = (n: number): string => String(Math.round(n * 10) / 10);

/** The pipe is draw.io's drum on its side; `anchorPointDirection=0` keeps the ends of its lines from being turned with it. */
const FORMS: Readonly<Record<Form, string>> = {
  square: 'rounded=0', rounded: 'rounded=1', drum: 'shape=cylinder3;boundedLbl=1;size=8', pipe: 'shape=cylinder3;direction=south;anchorPointDirection=0;boundedLbl=1;size=9',
  hexagon: 'shape=hexagon;perimeter=hexagonPerimeter2;fixedSize=1;size=16', shield: 'shape=offPageConnector;size=0.3', cloud: 'ellipse;shape=cloud',
  screen: 'shape=internalStorage;dx=0;dy=10',
};
const STYLES: Readonly<Record<LineStyle, string>> = {
  solid: 'endArrow=block;endFill=1', dashed: 'endArrow=block;endFill=1;dashed=1;dashPattern=8 5', dotted: 'endArrow=block;endFill=1;strokeWidth=2;dashed=1;dashPattern=1 3',
  double: 'shape=flexArrow;width=3;endWidth=6;endSize=3',
};

function shape(b: PictureBlock, id: string): string {
  const [fill, edge] = TONES[b.tone];
  // The label is HTML inside an attribute, so its words are escaped for both.
  const label = [`<b>${escaped(plain(b.title))}</b>`, ...b.lines.map((l) => `<font style="font-size: ${WORDS}px">${escaped(plain(l))}</font>`)].join('<br>');
  const form = b.double && (b.form === 'square' || b.form === 'rounded') ? `shape=ext;double=1;${FORMS[b.form]}` : FORMS[b.form];
  const style = `${form};whiteSpace=wrap;html=1;fontSize=${TITLE};fontColor=${INK};fillColor=${fill};strokeColor=${edge}${b.dashed ? ';dashed=1' : ''};`;
  return `<mxCell id="${id}" value="${escaped(label)}" style="${style}" vertex="1" parent="1"><mxGeometry x="${n1(b.x)}" y="${n1(b.y)}" width="${n1(b.width)}" height="${n1(b.height)}" as="geometry"/></mxCell>`;
}
function connection(l: PictureLine, id: string, ends: ReadonlyMap<string, { id: string; block: PictureBlock }>): string {
  const [from, to] = [ends.get(l.from), ends.get(l.to)];
  if (from === undefined || to === undefined) return '';
  /** Where on its shape an end stands, as a share of the shape, so it keeps its place when the shape is moved. */
  const share = (way: 'exit' | 'entry', p: Point | undefined, b: PictureBlock): string => {
    if (p === undefined) return '';
    const of = (at: number, start: number, size: number): number => Math.round(Math.min(1, Math.max(0, (at - start) / size)) * 1000) / 1000;
    return `${way}X=${of(p[0], b.x, b.width)};${way}Y=${of(p[1], b.y, b.height)};${way}Dx=0;${way}Dy=0;`;
  };
  // A curve is many short pieces; two of its points are enough for draw.io to bend it alike.
  const curved = l.points.length > 8;
  const inner = curved ? [1 / 3, 2 / 3].map((s) => l.points[Math.round((l.points.length - 1) * s)] as Point) : l.points.slice(1, -1);
  const style = `html=1;rounded=0;curved=${curved ? 1 : 0};${STYLES[l.style]};strokeColor=${LINE};fontSize=${WORDS};fontColor=${INK};labelBackgroundColor=#FFFFFF;${share('exit', l.points[0], from.block)}${share('entry', l.points[l.points.length - 1], to.block)}`;
  const points = inner.length === 0 ? '' : `<Array as="points">${inner.map(([x, y]) => `<mxPoint x="${n1(x)}" y="${n1(y)}"/>`).join('')}</Array>`;
  return `<mxCell id="${id}" value="${escaped(escaped(plain(l.label)))}" style="${style}" edge="1" parent="1" source="${from.id}" target="${to.id}"><mxGeometry relative="1" as="geometry">${points}</mxGeometry></mxCell>`;
}

/** The picture as one page of uncompressed draw.io XML. Its ids are its own; none is the register's. */
export function drawioOf({ name, picture }: Shot): string {
  const ends = new Map(picture.blocks.map((block, n) => [block.key, { id: `shape-${n + 1}`, block }]));
  const cells = [
    ...picture.blocks.map((b) => shape(b, ends.get(b.key)?.id ?? '')),
    ...picture.lines.map((l, n) => connection(l, `line-${n + 1}`, ends)),
    ...picture.headings.map((h, n) => `<mxCell id="heading-${n + 1}" value="${escaped(escaped(plain(h.text)))}" style="text;html=1;align=left;verticalAlign=top;fontStyle=1;fontSize=${TITLE};fontColor=${INK};" vertex="1" parent="1"><mxGeometry x="${n1(h.x)}" y="${n1(h.y)}" width="${n1(h.width)}" height="20" as="geometry"/></mxCell>`),
  ];
  return `<?xml version="1.0" encoding="UTF-8"?>\n<mxfile host="ordin"><diagram id="picture" name="${escaped(plain(name))}"><mxGraphModel grid="0" page="0" math="0" shadow="0" background="#FFFFFF"><root><mxCell id="0"/><mxCell id="1" parent="0"/>${cells.join('')}</root></mxGraphModel></diagram></mxfile>\n`;
}

// ---- saving ----

/** Saves the picture where the person chooses; a closed dialog says nothing. */
export async function savePicture(handle: Pick<BackendHandle, 'call'>, kind: Exclude<FileKind, 'pdf'>, shot: Shot, register: string): Promise<SavedWords> {
  const file_name = `${fileNameOf(`${shot.name} · ${register}`)}.${kind}`;
  if (kind === 'png') {
    const png_b64 = pngOf(shot);
    if (png_b64 === null) return { said: null, error: { code: 'UI_PICTURE_TOO_LARGE', message: t('register-picture-too-large') } };
    return words(outcome(await handle.call('files.save_picture', { file_name, png_b64 })));
  }
  return words(outcome(await handle.call('files.save_export', { file_name, text: drawioOf(shot) })));
}
const words = (got: { value: { saved_path: string } | null; error: ServiceError | null }): SavedWords => ({
  said: got.value === null ? null : t('register-pdf-saved', { file: got.value.saved_path }),
  error: cancelled(got.error) ? null : got.error,
});
