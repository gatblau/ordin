// The rules the target and pattern screens share (ScreensModule.md SM-RG-16 to SM-RG-20): reading and
// writing planning records, dates in words, and the shapes of the two reports they draw.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-16
// spec: ordin-desktop/components/ScreensModule#SM-RG-20
import type { BackendHandle } from '../../backend/backend';
import { i18n, t } from '../../i18n/fluent';
import type { CoreType, DraftState, Outcome, PlanningDetail, PlanningKind, PlanningOut, PlanningPage, PlanningRecord, Target, TargetLine, Tier } from '../../service-api/register.gen';
import type { ServiceError } from '../../service-api/types.gen';
import { outcome } from './register-model';

export const OUTCOMES: readonly Outcome[] = ['keep', 'introduce', 'change', 'replace', 'retire'];
/** The outcomes a relation can have as a line. */
export const RELATION_OUTCOMES: readonly Outcome[] = ['keep', 'introduce', 'retire'];
export const PLANNING_KINDS: readonly PlanningKind[] = ['target', 'target_line', 'pattern', 'pattern_role', 'pattern_following', 'pattern_exception', 'pattern_link'];

/** One entry of a ⋯ menu. */
export interface Entry {
  label: string;
  run: () => void;
  danger?: boolean;
  /** Why it cannot be done now, in words; the entry is then shown and does nothing. */
  unavailable?: string;
}

/** A record of one kind, by the kind's name. */
export type RecordOf<K extends PlanningKind> = Extract<PlanningRecord, { kind: K }>;
export const isKind = <K extends PlanningKind>(kind: K) => (out: PlanningOut): out is PlanningOut & { record: RecordOf<K> } => out.record.kind === kind;

/** Every live record of a kind, by its name where it has one; with `states`, those in these states. */
export async function planningOf(handle: BackendHandle, tier: Tier, kind: PlanningKind, more: { parent?: string; states?: DraftState[] } = {}): Promise<{ items: PlanningOut[]; error: ServiceError | null }> {
  const items: PlanningOut[] = [];
  let cursor: string | null = null;
  do {
    const got: { value: PlanningPage | null; error: ServiceError | null } =
      outcome(await handle.call('register.list_planning', { tier, kind, ...more, limit: 200, ...(cursor !== null ? { cursor } : {}) }));
    if (got.value === null) return { items, error: got.error };
    items.push(...got.value.items);
    cursor = got.value.next_cursor ?? null;
  } while (cursor !== null);
  return { items, error: null };
}

/** Writes a record; `was` is the one it changes, whose version is sent so that a newer one is never overwritten. */
export async function savePlanning(handle: BackendHandle, record: Record<string, unknown>, was: PlanningOut | null): Promise<{ value: PlanningOut | null; error: ServiceError | null }> {
  const sent: Record<string, unknown> = { ...(was?.record ?? {}), ...record };
  // The service writes these itself.
  delete sent.provenance;
  delete sent.item_name;
  const base = was?.meta?.version;
  return outcome(await handle.call('register.upsert_planning', { record: sent, ...(base !== undefined ? { base } : {}) }));
}

/** A date in the person's language: "31 March 2027". */
export function dateWords(date: string): string {
  const at = new Date(`${date}T00:00:00Z`);
  return Number.isNaN(at.getTime()) ? date : new Intl.DateTimeFormat(i18n.locale, { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(at);
}
/** Today on the person's own calendar. */
export function todayHere(now = new Date()): string {
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}
/** When a target or a pattern is to be looked at again, and whether that day has passed. */
export function reviewWords(date: string | null | undefined): string | null {
  if (!date) return null;
  return t(date < todayHere() ? 'register-review-due' : 'register-review-on', { date: dateWords(date) });
}

/** What the items a detail names are called; one that is gone keeps the name it had. */
export const namesOf = (detail: PlanningDetail | null): Map<string, { name: string; core_type: CoreType | null; gone: boolean }> =>
  new Map((detail?.names ?? []).map((n) => [n.id, { name: n.name, core_type: n.core_type ?? null, gone: n.gone }]));

export const isTarget = (record: PlanningRecord): record is Target & { kind: 'target' } => record.kind === 'target';
export const conflicting = (out: PlanningOut | null | undefined): boolean => out?.meta?.state === 'conflicting';

/** Whether any line of a target may still be added or changed (RGS-TP-7). */
export const agreed = (target: Target): boolean => target.state === 'agreed';

// ---- the figures of `target_gap` ----

export interface Ref { id: string | null; name: string; core_type: CoreType | null; gone?: boolean }
export interface Counts { met: number; planned: number; not_planned: number; total: number }
export interface LineRow {
  line: string;
  name: string;
  outcome: Outcome;
  item: Ref | null;
  proposed: { core_type: CoreType; name: string } | null;
  replacement: Ref | null;
  proposed_replacement: { core_type: CoreType; name: string } | null;
  status: 'met' | 'planned' | 'not_planned';
  reason: 'no_dates' | 'gone' | null;
  initiatives: (Ref & { start?: string | null; end?: string | null })[];
  suggestions: Ref[];
}
export interface StageRow { id: string; name: string; date: string; met: number; total: number }
export interface TimingRow { line: string; name: string; problem: 'initiative_undated' | 'initiative_late' | 'dependent_left' | 'replacement_gap'; other: Ref | null }

// ---- the figures of `target_view` ----

export interface ViewNode {
  /** The element's id, or `line:<id>` for one that is not in the register yet. */
  key: string;
  id: string | null;
  name: string;
  core_type: CoreType;
  line: string | null;
  outcome: Outcome | null;
  status: LineRow['status'] | null;
  today: boolean;
  target: boolean;
  context: boolean;
}
export interface ViewLink { from: string; to: string; kind: string; relation: string | null; today: boolean; target: boolean; assumed: boolean }

// ---- the figures of `pattern_check` ----

export type RoleResult = 'met' | 'exception' | 'not_approved' | 'missing' | 'not_used';
export interface RoleRow {
  application: Ref;
  following: string;
  role: { id: string; name: string; required: boolean };
  result: RoleResult;
  elements: Ref[];
  exception: { id: string; reason: string; ends_on: string } | null;
}

/** What a target line's form starts from: a line to change, or the fields of a new one. */
export interface LineStart { was: PlanningOut | null; fields: Partial<TargetLine> }
