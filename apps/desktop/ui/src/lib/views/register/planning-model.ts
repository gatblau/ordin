// The rules the target, pattern and principle screens share (ScreensModule.md SM-RG-16 to SM-RG-20, SM-RG-38
// to SM-RG-41): reading and writing planning records, dates in words, and the shapes of the reports they
// draw.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-16
// spec: ordin-desktop/components/ScreensModule#SM-RG-20
import { i18n, t } from '../../i18n/fluent';
import type { AppliesTo2 as AppliesTo, CoreType, DraftState, Outcome, PlanningDetail, PlanningKind, PlanningOut, PlanningPage, PlanningRecord, Principle, PrincipleArea, PrincipleState, Strength, Target, TargetLine, Tier } from '../../service-api/register.gen';
import type { ServiceError } from '../../service-api/types.gen';
import { kebab, outcome, type RegisterHandle } from './register-model';

export const OUTCOMES: readonly Outcome[] = ['keep', 'introduce', 'change', 'replace', 'retire'];
/** The outcomes a relation can have as a line. */
export const RELATION_OUTCOMES: readonly Outcome[] = ['keep', 'introduce', 'retire'];
export const PLANNING_KINDS: readonly PlanningKind[] = ['target', 'target_line', 'pattern', 'pattern_role', 'pattern_following', 'pattern_exception', 'pattern_link', 'principle', 'principle_assessment', 'principle_exception'];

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
export async function planningOf(handle: RegisterHandle, tier: Tier, kind: PlanningKind, more: { parent?: string; states?: DraftState[] } = {}): Promise<{ items: PlanningOut[]; error: ServiceError | null }> {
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
export async function savePlanning(handle: RegisterHandle, record: Record<string, unknown>, was: PlanningOut | null): Promise<{ value: PlanningOut | null; error: ServiceError | null }> {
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
/** The day of a moment, on the person's own calendar. */
export const dayWords = (at: string): string => dateWords(todayHere(new Date(at)));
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

// ---- the figures of `principle_check` ----

/** The areas, in the order they are listed. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-38
export const AREAS: readonly PrincipleArea[] = ['general', 'business', 'product', 'application', 'data', 'technology', 'security', 'governance'];
/** The results, departures first. */
export const STANDINGS = ['departs', 'departs_explained', 'accepted', 'not_assessed', 'not_relevant', 'follows'] as const;
export type Standing = (typeof STANDINGS)[number];
export type PrincipleCounts = Record<Standing, number> & {
  principle: { id: string; name: string; code: string | null; area: PrincipleArea; strength: Strength };
  total: number;
  by_agent: number;
  earlier_wording: number;
  suggested: number;
};
export interface PrincipleRow {
  principle: { id: string; name: string };
  element: Ref & { id: string };
  result: Standing;
  assessment: { id: string; result: string; note: string | null; made_at: string; made_by: 'person' | 'agent'; earlier_wording: boolean } | null;
  exception: { id: string; reason: string; ends_on: string; ended: boolean; initiative: string | null } | null;
  element_changed_at: string | null;
  suggestion: { pattern: { id: string; name: string } } | null;
  second: string | null;
}
/** What **Show** keeps of the table; `all` keeps everything. */
export const SHOWS = { departures: ['departs', 'departs_explained'], not_assessed: ['not_assessed'], all: null } as const satisfies Record<string, readonly Standing[] | null>;
export type Shows = keyof typeof SHOWS;
export interface PrincipleCheck { counts: PrincipleCounts[]; rows: PrincipleRow[]; truncated: boolean; error: ServiceError | null }
/** How the register stands against the principles that are agreed; `params` keeps one principle, element, target or initiative. */
export async function principleCheck(handle: RegisterHandle, tier: Tier, params: Record<string, unknown>): Promise<PrincipleCheck> {
  const got = outcome(await handle.call('register.report', { tier, key: 'principle_check', params }));
  const of = (key: string): unknown => got.value?.figures.find((f) => f.key === key)?.value;
  return { counts: (of('summary') ?? []) as PrincipleCounts[], rows: (of('rows') ?? []) as PrincipleRow[], truncated: got.value?.truncated ?? false, error: got.error };
}
/** The same for a part of another screen: a team server that is older has no principles, and that part is then left out. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-42
export async function principleCheckFor(handle: RegisterHandle, tier: Tier, params: Record<string, unknown>): Promise<PrincipleCheck> {
  const got = await principleCheck(handle, tier, params);
  return tier === 'shared' ? { ...got, error: null } : got;
}
/** "Billing departs from Buy before build." */
export const departureWords = (row: PrincipleRow): string => t('register-departure', { element: row.element.name, principle: row.principle.name });
export const departuresOf = (c: PrincipleCounts): number => c.departs + c.departs_explained;

/** A row's result in words, and what else is to be said of it. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-40
export function standingWords(row: PrincipleRow, day: (date: string) => string = dateWords): { result: string; also: string[] } {
  const { assessment, exception, suggestion } = row;
  return {
    result: t(`register-principle-result-${kebab(row.result)}`, { date: exception === null ? '' : day(exception.ends_on) }),
    also: [
      ...(exception?.ended ? [t('register-principle-exception-ended', { date: day(exception.ends_on) })] : []),
      ...(assessment?.made_by === 'agent' ? [t('register-principle-agent')] : []),
      ...(assessment?.earlier_wording ? [t('register-principle-earlier')] : []),
      ...(suggestion !== null ? [t('register-principle-suggested', { pattern: suggestion.pattern.name })] : []),
      ...(row.second !== null ? [t('register-principle-twice')] : []),
    ],
  };
}
/** Why the item stands as it does: the exception that is accepted, else the assessment's note. */
export const reasonOf = (row: PrincipleRow): string => (row.result === 'accepted' ? row.exception?.reason : (row.assessment?.note ?? row.exception?.reason)) ?? '';
/** The counts that are not nought, departures first. */
export const countsWords = (c: PrincipleCounts): string =>
  STANDINGS.filter((s) => c[s] > 0).map((s) => t(`register-principle-count-${kebab(s)}`, { count: c[s] })).join(' · ');
/** "3 depart · 1 accepted · 12 not assessed", or that there is nothing to check. */
export function standWords(p: Principle, c: PrincipleCounts | undefined): string {
  if (p.state !== 'agreed') return '';
  if ((p.applies_to?.types ?? []).length === 0) return t('register-principle-guidance');
  if (c === undefined) return '';
  return [t('register-principle-count-departs', { count: departuresOf(c) }), t('register-principle-count-accepted', { count: c.accepted }), t('register-principle-count-not-assessed', { count: c.not_assessed })].join(' · ');
}
const STATES: readonly PrincipleState[] = ['agreed', 'draft', 'retired'];
/** Principles under their states; within one the strength that comes first, then the order of the areas, then
 * the name. A state without one is left out. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-60
export function byState<T>(items: readonly T[], of: (item: T) => Principle, first: Strength = 'must'): { state: PrincipleState; items: T[] }[] {
  const names = new Intl.Collator();
  const order = (a: Principle, b: Principle): number =>
    Number((a.strength ?? 'must') !== first) - Number((b.strength ?? 'must') !== first) || AREAS.indexOf(a.area ?? 'general') - AREAS.indexOf(b.area ?? 'general') || names.compare(a.name, b.name);
  return STATES.map((state) => ({ state, items: items.filter((x) => (of(x).state ?? 'draft') === state).sort((a, b) => order(of(a), of(b))) })).filter((s) => s.items.length > 0);
}
/** What a principle applies to: "Application, Interface · Only with these tags: core". */
export function appliesWords(to: AppliesTo | undefined): string {
  if ((to?.types ?? []).length === 0) return t('register-principle-guidance');
  const types = (to?.types ?? []).map((c) => t(`register-type-${kebab(c)}`)).join(', ');
  return (to?.tags ?? []).length === 0 ? types : `${types} · ${t('register-principle-tags')}: ${(to?.tags ?? []).join(', ')}`;
}

/** What a target line's form starts from: a line to change, or the fields of a new one. */
export interface LineStart { was: PlanningOut | null; fields: Partial<TargetLine> }
