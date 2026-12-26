// The roadmap's layout (ScreensModule.md SM-RG-25): what each initiative says about its order, which items
// it shares, and where its frame and bar stand, so that an arrow can run from one bar to another. The screen
// and the PDF both draw from it.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-25
import { t } from '../../i18n/fluent';
import type { Figure, LifecyclePhase } from '../../service-api/register.gen';
import { position } from './register-model';

export interface Changed { id: string; name: string; lifecycle: LifecyclePhase[] }
export interface Replacement { relation: string; new: string; old: string; old_phase_out: string | null; new_phase_in: string | null }
export interface WaitsFor { relation: string; id: string; name: string; start: string | null; end: string | null; drawn: boolean; clash: 'starts_early' | 'undated' | null }
export interface Initiative { id: string; name: string; start: string; end: string; elements: Changed[]; replaces: Replacement[]; waits_for?: WaitsFor[] }

/** The heights of the roadmap's rows, in pixels. */
export const ROWS = { lane: 34, bar: 30, words: 20, fold: 28, element: 26, pad: 8, gap: 10, bottom: 12 } as const;

/** What an initiative says about one it waits for. */
export function orderWords(w: WaitsFor): string {
  if (w.clash === 'undated') return t('register-waits-undated', { name: w.name });
  if (w.clash === 'starts_early') return t('register-waits-clash', { name: w.name });
  return t(w.drawn ? 'register-waits-for' : 'register-waits-outside', { name: w.name });
}
export const replacementWords = (i: Initiative, r: Replacement): string => {
  const nameOf = (id: string): string => i.elements.find((e) => e.id === id)?.name ?? id;
  return t('register-replaces', { new: nameOf(r.new), old: nameOf(r.old) });
};
/** The phases that touch the range, each from its start to the next one's, as shares of a hundred. */
export function phasesIn(e: Changed, from: string, to: string): { phase: LifecyclePhase; left: number; width: number }[] {
  const at = (date: string): number => position(date, from, to) * 100;
  const sorted = [...e.lifecycle].sort((a, b) => a.start.localeCompare(b.start));
  return sorted.map((phase, n) => ({ phase, end: sorted[n + 1]?.start ?? '9999-12-31' }))
    .filter((s) => s.phase.start <= to && s.end > from)
    .map((s) => ({ phase: s.phase, left: at(s.phase.start), width: (s.end > to ? 100 : at(s.end)) - at(s.phase.start) }));
}
export const initiativesOf = (lane: Figure): Initiative[] => (lane.value as { initiatives?: Initiative[] }).initiatives ?? [];

export interface PlacedRow { element: Changed; also: string[]; y: number }
export interface Frame { initiative: Initiative; y: number; height: number; bar: number; words: { text: string; clash: boolean; y: number }[]; fold: number; open: boolean; rows: PlacedRow[]; replaces: { replacement: Replacement; y: number }[] }
export interface PlacedLane { key: string; label: string; y: number; height: number; frames: Frame[] }
/** From the end of one bar to the start of another: `y` are the middles of the bars, `turn` where it goes across. */
export interface Arrow { key: string; from: string; to: string; end: string; start: string; y1: number; y2: number; turn: number; clash: boolean; words: string }

/** `all` are the lanes an item's other initiatives are looked up in, when only some lanes are drawn. */
export function roadmapLayout(lanes: readonly Figure[], open: (id: string) => boolean, all: readonly Figure[] = lanes): { lanes: PlacedLane[]; arrows: Arrow[]; height: number } {
  /** The initiatives that change an item. */
  const changers = new Map<string, Map<string, string>>();
  for (const lane of all) {
    for (const i of initiativesOf(lane)) {
      for (const e of i.elements) changers.set(e.id, new Map([...(changers.get(e.id) ?? []), [i.id, i.name]]));
    }
  }
  let y = 0;
  const placed = lanes.map((lane): PlacedLane => {
    const top = y;
    y += ROWS.lane;
    const frames = initiativesOf(lane).map((i): Frame => {
      const at = y;
      y += ROWS.pad;
      const bar = y + ROWS.bar / 2;
      y += ROWS.bar;
      const words = (i.waits_for ?? []).map((w) => {
        const line = { text: orderWords(w), clash: w.clash !== null, y };
        y += ROWS.words;
        return line;
      });
      const fold = y;
      if (i.elements.length > 0) y += ROWS.fold;
      const shown = open(i.id);
      const rows = !shown ? [] : i.elements.map((element): PlacedRow => {
        const also = [...(changers.get(element.id) ?? [])].filter(([id]) => id !== i.id).map(([, name]) => name);
        const row = { element, also, y };
        y += ROWS.element + (also.length > 0 ? ROWS.words : 0);
        return row;
      });
      const replaces = !shown ? [] : i.replaces.map((replacement) => {
        const row = { replacement, y };
        y += ROWS.element;
        return row;
      });
      y += ROWS.pad;
      const frame = { initiative: i, y: at, height: y - at, bar, words, fold, open: shown, rows, replaces };
      y += ROWS.gap;
      return frame;
    });
    y += ROWS.bottom - ROWS.gap;
    return { key: lane.key, label: lane.label, y: top, height: y - top, frames };
  });
  const drawnIn = (id: string, first?: PlacedLane): Frame | undefined => (first === undefined ? placed : [first, ...placed]).flatMap((l) => l.frames).find((f) => f.initiative.id === id);
  const arrows: Arrow[] = [];
  const done = new Set<string>();
  for (const lane of placed) {
    for (const f of lane.frames) {
      for (const w of f.initiative.waits_for ?? []) {
        const before = drawnIn(w.id, lane);
        if (w.clash === 'undated' || w.end === null || before === undefined || done.has(w.relation)) continue;
        done.add(w.relation);
        // Across in the frame's own edge above the waiting bar, or below it when the other stands lower.
        const turn = before.bar < f.bar ? f.bar - ROWS.bar / 2 - ROWS.pad / 2 : f.bar + ROWS.bar / 2 + 2;
        arrows.push({ key: w.relation, from: w.id, to: f.initiative.id, end: w.end, start: f.initiative.start, y1: before.bar, y2: f.bar, turn, clash: w.clash === 'starts_early', words: `${f.initiative.name}: ${orderWords(w)}` });
      }
    }
  }
  return { lanes: placed, arrows, height: y };
}
