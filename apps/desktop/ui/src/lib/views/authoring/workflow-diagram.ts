// The layout of a workflow's read-only diagram (SM-WF-9): drawn on the device from `file.steps`, top to
// bottom, with no layout library. Pure, so its time can be measured on its own (SM-WF-14).
//
// spec: ordin-desktop/components/ScreensModule#SM-WF-9
// spec: ordin-desktop/components/ScreensModule#SM-WF-14
import type { WorkflowFileStep } from '../../service-api/types.gen';

/** The seven kinds the diagram draws, each with its own shape and colour token `--wf-<kind>`. */
export type DiagramKind = 'agent' | 'ask' | 'if' | 'me' | 'each' | 'until' | 'call';
export const DIAGRAM_KINDS: readonly DiagramKind[] = ['agent', 'ask', 'if', 'me', 'each', 'until', 'call'];

export const SHAPE_WIDTH = 210;
export const SHAPE_HEIGHT = 40;
export const ROW_GAP = 22;
export const TEXT_LIMIT = 34;
const PILL_HEIGHT = 22;
const NOTE_HEIGHT = 20;
const PATH_GAP = 16;
const FRAME_PAD = 12;

/** A step or a block's heading: the frame of a For each or Repeat until is its shape. */
export interface DiagramShape {
  kind: DiagramKind;
  x: number;
  y: number;
  width: number;
  height: number;
  text: string;
  /** The full words, for the shape's `<title>`. */
  full: string;
}
export interface DiagramPill {
  x: number;
  y: number;
  width: number;
  text: string;
}
export interface DiagramNote {
  x: number;
  y: number;
}
export interface DiagramLine {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  arrow: boolean;
}
export interface DiagramLayout {
  width: number;
  height: number;
  shapes: DiagramShape[];
  pills: DiagramPill[];
  notes: DiagramNote[];
  lines: DiagramLine[];
}

/** The words of a step or block, as the screen words them; the layout only cuts them. */
export type DiagramWords = (step: WorkflowFileStep) => string;

/** Text cut to `TEXT_LIMIT` characters with "…" (SM-WF-9). */
export function cut(text: string, limit = TEXT_LIMIT): string {
  const chars = [...text];
  return chars.length <= limit ? text : `${chars.slice(0, limit - 1).join('')}…`;
}

export function kindOf(step: WorkflowFileStep): DiagramKind {
  switch (step.kind) {
    case 'agent':
      return step.asks_first ? 'ask' : 'agent';
    case 'if':
      return step.decided_by.by === 'person' ? 'me' : 'if';
    case 'for_each':
      return 'each';
    case 'repeat_until':
      return 'until';
    case 'run_workflow':
      return 'call';
  }
}

interface Size {
  width: number;
  height: number;
}

/** The number a same-time position shares (`2` of `2a`); `null` for a position without a letter. */
function sharedNumber(position: string): string | null {
  const m = /^(.*\d)[a-z]$/i.exec(position);
  return m === null ? null : (m[1] ?? null);
}

/**
 * A list's rows: consecutive steps whose positions share a number with a letter (2a, 2b) run at the same
 * time and form one row, drawn side by side (SM-WF-9, amended 2026-02-28); every other step is a row alone.
 */
function rowsOf(steps: WorkflowFileStep[]): WorkflowFileStep[][] {
  const rows: WorkflowFileStep[][] = [];
  let key: string | null = null;
  for (const step of steps) {
    const shared = sharedNumber(step.position);
    const last = rows[rows.length - 1];
    if (shared !== null && shared === key && last !== undefined) last.push(step);
    else rows.push([step]);
    key = shared;
  }
  return rows;
}

function measureRow(row: WorkflowFileStep[], sizes: Map<WorkflowFileStep, Size>): Size {
  const each = row.map((step) => measureStep(step, sizes));
  return {
    width: each.reduce((sum, s) => sum + s.width, 0) + PATH_GAP * (each.length - 1),
    height: each.reduce((max, s) => Math.max(max, s.height), 0),
  };
}

/** Sizes are measured first, then every item is placed centred in its list's width. */
function measureList(steps: WorkflowFileStep[], sizes: Map<WorkflowFileStep, Size>): Size {
  let width = SHAPE_WIDTH;
  let height = 0;
  rowsOf(steps).forEach((row, i) => {
    const size = measureRow(row, sizes);
    width = Math.max(width, size.width);
    height += size.height + (i > 0 ? ROW_GAP : 0);
  });
  return { width, height };
}

function measurePath(steps: WorkflowFileStep[], sizes: Map<WorkflowFileStep, Size>): Size {
  const inner = steps.length === 0 ? { width: SHAPE_WIDTH, height: NOTE_HEIGHT } : measureList(steps, sizes);
  return { width: inner.width, height: PILL_HEIGHT + ROW_GAP + inner.height };
}

function measureStep(step: WorkflowFileStep, sizes: Map<WorkflowFileStep, Size>): Size {
  let size: Size;
  if (step.kind === 'for_each' || step.kind === 'repeat_until') {
    const inner = measureList(step.steps, sizes);
    const innerHeight = step.steps.length === 0 ? 0 : inner.height + ROW_GAP;
    size = { width: Math.max(SHAPE_WIDTH, inner.width + 2 * FRAME_PAD), height: SHAPE_HEIGHT + innerHeight + FRAME_PAD };
  } else if (step.kind === 'if') {
    const paths = step.paths.map((p) => measurePath(p.steps, sizes));
    const across = paths.reduce((sum, p) => sum + p.width, 0) + PATH_GAP * Math.max(0, paths.length - 1);
    const tallest = paths.reduce((max, p) => Math.max(max, p.height), 0);
    size = { width: Math.max(SHAPE_WIDTH, across), height: SHAPE_HEIGHT + (paths.length > 0 ? ROW_GAP + tallest + ROW_GAP : 0) };
  } else {
    size = { width: SHAPE_WIDTH, height: SHAPE_HEIGHT };
  }
  sizes.set(step, size);
  return size;
}

/** Lays out `steps` for the diagram. Positions and words come from the service and the screen. */
export function layoutDiagram(steps: WorkflowFileStep[], words: DiagramWords): DiagramLayout {
  const sizes = new Map<WorkflowFileStep, Size>();
  const total = measureList(steps, sizes);
  const out: DiagramLayout = { width: total.width, height: total.height, shapes: [], pills: [], notes: [], lines: [] };

  const shape = (step: WorkflowFileStep, x: number, y: number, width: number, height: number): void => {
    const full = words(step);
    out.shapes.push({ kind: kindOf(step), x, y, width, height, text: cut(full), full });
  };

  /**
   * Places a list whose centre is `cx`, from `y`; arrows join consecutive rows. A row of same-time steps
   * is drawn side by side: the line from the row above splits to an arrow into each, and their lines join
   * again under the tallest, where the next row's arrow starts.
   */
  const placeList = (list: WorkflowFileStep[], cx: number, y: number): void => {
    let top = y;
    rowsOf(list).forEach((row, i) => {
      const rowSize = measureRow(row, sizes);
      if (row.length === 1) {
        const step = row[0] as WorkflowFileStep;
        if (i > 0) out.lines.push({ x1: cx, y1: top - ROW_GAP, x2: cx, y2: top, arrow: true });
        placeStep(step, cx, top);
      } else {
        const split = top - ROW_GAP / 2;
        const bottom = top + rowSize.height;
        let left = cx - rowSize.width / 2;
        const centres: number[] = [];
        row.forEach((step) => {
          const size = sizes.get(step) ?? { width: SHAPE_WIDTH, height: SHAPE_HEIGHT };
          const sc = left + size.width / 2;
          centres.push(sc);
          if (i > 0) out.lines.push({ x1: sc, y1: split, x2: sc, y2: top, arrow: true });
          placeStep(step, sc, top);
          if (top + size.height < bottom) out.lines.push({ x1: sc, y1: top + size.height, x2: sc, y2: bottom, arrow: false });
          left += size.width + PATH_GAP;
        });
        const first = centres[0] ?? cx;
        const last = centres[centres.length - 1] ?? cx;
        if (i > 0) {
          out.lines.push({ x1: cx, y1: top - ROW_GAP, x2: cx, y2: split, arrow: false });
          out.lines.push({ x1: first, y1: split, x2: last, y2: split, arrow: false });
        }
        out.lines.push({ x1: first, y1: bottom, x2: last, y2: bottom, arrow: false });
      }
      top += rowSize.height + ROW_GAP;
    });
  };

  const placeStep = (step: WorkflowFileStep, cx: number, y: number): void => {
    const size = sizes.get(step) ?? { width: SHAPE_WIDTH, height: SHAPE_HEIGHT };
    if (step.kind === 'for_each' || step.kind === 'repeat_until') {
      // The frame is the block's shape; its words head it and its steps are drawn inside it.
      shape(step, cx - size.width / 2, y, size.width, size.height);
      if (step.steps.length > 0) placeList(step.steps, cx, y + SHAPE_HEIGHT + ROW_GAP);
      return;
    }
    shape(step, cx - SHAPE_WIDTH / 2, y, SHAPE_WIDTH, SHAPE_HEIGHT);
    if (step.kind !== 'if' || step.paths.length === 0) return;
    // Paths side by side under the shape, each headed by its name in a pill, meeting again under the widest.
    const pathSizes = step.paths.map((p) => measurePath(p.steps, sizes));
    const across = pathSizes.reduce((sum, p) => sum + p.width, 0) + PATH_GAP * (pathSizes.length - 1);
    const pathTop = y + SHAPE_HEIGHT + ROW_GAP;
    const meet = y + size.height - ROW_GAP / 2;
    let left = cx - across / 2;
    const centres: number[] = [];
    step.paths.forEach((path, i) => {
      const width = pathSizes[i]?.width ?? SHAPE_WIDTH;
      const pc = left + width / 2;
      centres.push(pc);
      out.lines.push({ x1: cx, y1: y + SHAPE_HEIGHT, x2: pc, y2: pathTop, arrow: false });
      out.pills.push({ x: pc - SHAPE_WIDTH / 4, y: pathTop, width: SHAPE_WIDTH / 2, text: cut(path.name) });
      const bodyTop = pathTop + PILL_HEIGHT + ROW_GAP;
      out.lines.push({ x1: pc, y1: pathTop + PILL_HEIGHT, x2: pc, y2: bodyTop, arrow: true });
      let bottom: number;
      if (path.steps.length === 0) {
        out.notes.push({ x: pc, y: bodyTop + NOTE_HEIGHT * 0.7 });
        bottom = bodyTop + NOTE_HEIGHT;
      } else {
        placeList(path.steps, pc, bodyTop);
        bottom = bodyTop + measureList(path.steps, sizes).height;
      }
      out.lines.push({ x1: pc, y1: bottom, x2: pc, y2: meet, arrow: false });
      left += width + PATH_GAP;
    });
    if (centres.length > 1) out.lines.push({ x1: centres[0] ?? cx, y1: meet, x2: centres[centres.length - 1] ?? cx, y2: meet, arrow: false });
    out.lines.push({ x1: cx, y1: meet, x2: cx, y2: y + size.height, arrow: false });
  };

  placeList(steps, total.width / 2, 0);
  return out;
}
