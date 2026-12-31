// The register widgets' pure rules (ScreensModule.md SM-RG-1 to SM-RG-10): tier wording, the radar's
// geometry, the landscape map's five equal-width classes, and the fixed orders of rings, quadrants and
// maturity levels. Nothing here sends a command.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-2
// spec: ordin-desktop/components/ScreensModule#SM-RG-5
// spec: ordin-desktop/components/ScreensModule#SM-RG-6
import type { BackendHandle, CommandName, CommandOutcome, InputOf, ResultOf } from '../../backend/backend';
import { i18n, stripIsolates, t } from '../../i18n/fluent';
import type { ServiceError } from '../../service-api/types.gen';
import type { CoreType, Criticality, DeleteCount, Element, FitLevel, FolderLook, MaturityLevel, RadarQuadrant, RadarRing, RegisterAt, RegisterStatus, SearchRequest, Tier } from '../../service-api/register.gen';
import { momentWords } from './as-of';

export const REGISTER_SCREEN = 'register';

/** The commands that say which register they are for. */
type AtCommand = { [C in CommandName]: InputOf<C> extends { at: RegisterAt } ? C : never }[CommandName];
/** A handle whose every command is for one register: what sends through it need not say which. */
// spec: ordin-desktop/components/ServiceApi#SVC-RG-7
export interface RegisterHandle {
  call<C extends AtCommand>(command: C, input: Omit<InputOf<C>, 'at'>): Promise<CommandOutcome<ResultOf<C>>>;
}
export function registerAt(handle: BackendHandle, at: RegisterAt): RegisterHandle {
  return { call: <C extends AtCommand>(command: C, input: Omit<InputOf<C>, 'at'>) => handle.call(command, { ...input, at } as unknown as InputOf<C>) };
}

/** The commands every widget reads with; the screen is offered only when the backend answers them. */
export const REGISTER_READS = ['register.status', 'register.search', 'register.get', 'register.neighbours', 'register.report'] as const;

/** The planning views, in the order the workspace tree lists them; each opens as `register:<view>`. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-11
// spec: ordin-desktop/components/ScreensModule#SM-RG-16
export const REGISTER_VIEWS = [
  { view: 'inventory', label: 'register-report-inventory' },
  { view: 'landscape', label: 'register-landscape' },
  { view: 'dependencies', label: 'register-dependency-map' },
  { view: 'overlap', label: 'register-overlap' },
  { view: 'portfolio', label: 'register-portfolio' },
  { view: 'matrix', label: 'register-report-matrix' },
  { view: 'radar', label: 'register-radar' },
  { view: 'roadmap', label: 'register-roadmap' },
  { view: 'maturity', label: 'register-maturity' },
  { view: 'targets', label: 'register-targets' },
  { view: 'patterns', label: 'register-patterns' },
  // spec: ordin-desktop/components/ScreensModule#SM-RG-38
  { view: 'principles', label: 'register-principles' },
] as const;
export type RegisterView = (typeof REGISTER_VIEWS)[number]['view'];

export const CORE_TYPES: readonly CoreType[] = [
  'application', 'it_component', 'business_capability', 'process', 'organisation', 'data_object',
  'interface', 'provider', 'technical_stack', 'initiative', 'objective', 'platform',
];

/** The inventory's three groups, in the order they are drawn. */
export const TYPE_GROUPS: readonly { id: 'business' | 'applications' | 'technology'; types: readonly CoreType[] }[] = [
  { id: 'business', types: ['business_capability', 'process', 'organisation', 'objective', 'initiative'] },
  { id: 'applications', types: ['application', 'interface', 'data_object'] },
  { id: 'technology', types: ['it_component', 'technical_stack', 'platform', 'provider'] },
];

/** The relations the register accepts, as [kind, from, to]: `RELATION_CATALOGUE` of the shared types. The
 * service checks every relation itself; this list only decides what the form offers. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-13
export const RELATIONS: readonly (readonly [kind: string, from: CoreType, to: CoreType])[] = [
  ['supports', 'application', 'business_capability'],
  ['uses', 'application', 'it_component'],
  ['provided_by', 'interface', 'application'],
  ['consumed_by', 'interface', 'application'],
  ['owns', 'organisation', 'application'],
  ['changes', 'initiative', 'application'],
  ['changes', 'initiative', 'it_component'],
  ['contributes_to', 'initiative', 'objective'],
  ['replaces', 'application', 'application'],
  ['replaces', 'it_component', 'it_component'],
  ['depends_on', 'application', 'application'],
  ['depends_on', 'it_component', 'it_component'],
  ['owns', 'organisation', 'it_component'],
  ['owns', 'organisation', 'process'],
  ['owns', 'organisation', 'data_object'],
  ['owns', 'organisation', 'initiative'],
  ['provides', 'provider', 'it_component'],
  ['provides', 'provider', 'application'],
  ['groups', 'technical_stack', 'it_component'],
  ['groups', 'platform', 'application'],
  ['supports', 'application', 'process'],
  ['accesses', 'application', 'data_object'],
  ['creates', 'application', 'data_object'],
  ['carries', 'interface', 'data_object'],
  ['changes', 'initiative', 'business_capability'],
  ['changes', 'initiative', 'process'],
  ['improves', 'objective', 'business_capability'],
  ['changes', 'initiative', 'interface'],
  ['changes', 'initiative', 'data_object'],
  ['changes', 'initiative', 'platform'],
  ['waits_for', 'initiative', 'initiative'],
];

export const PHASES = ['plan', 'phase_in', 'active', 'phase_out', 'end_of_life'] as const;

/** The most elements a choice list reads. */
const CHOICES_MAX = 2_000;
/** The live elements of `types`, by name, for a field that chooses one. */
export async function elementsOf(handle: RegisterHandle, tier: Tier, types: CoreType[]): Promise<{ items: Element[]; error: ServiceError | null }> {
  const items: Element[] = [];
  let cursor: string | null = null;
  do {
    const got: { value: { items: { element: Element }[]; next_cursor?: string | null } | null; error: ServiceError | null } =
      outcome(await handle.call('register.search', { ...everything(tier), types, status: 'active', limit: 200, ...(cursor !== null ? { cursor } : {}) }));
    if (got.value === null) return { items, error: got.error };
    items.push(...got.value.items.map((i) => i.element));
    cursor = got.value.next_cursor ?? null;
  } while (cursor !== null && items.length < CHOICES_MAX);
  return { items: items.sort((a, b) => a.name.localeCompare(b.name)), error: null };
}

/** An item of a tree given by parent ids. */
export interface Branch { id: string; parent: string | null }
/** The capability models of a tree: its top-level items that hold others (SM-RG-14). */
// spec: ordin-desktop/components/ScreensModule#SM-RG-14
export function models<T extends Branch>(all: readonly T[]): T[] {
  const ids = new Set(all.map((b) => b.id));
  const parents = new Set(all.map((b) => b.parent));
  return all.filter((b) => (b.parent === null || !ids.has(b.parent)) && parents.has(b.id));
}
/** `root` and everything under it; everything when `root` is empty. */
export function within<T extends Branch>(all: readonly T[], root: string): T[] {
  if (root === '') return [...all];
  const inside = new Set([root]);
  for (let grown = true; grown; ) {
    grown = false;
    for (const b of all) {
      if (b.parent !== null && inside.has(b.parent) && !inside.has(b.id)) {
        inside.add(b.id);
        grown = true;
      }
    }
  }
  return all.filter((b) => inside.has(b.id));
}
/** The items parent first, each followed by its own children, with how deep each sits. */
export function treeOrder<T extends Branch>(all: readonly T[]): { item: T; depth: number }[] {
  const ids = new Set(all.map((b) => b.id));
  const out: { item: T; depth: number }[] = [];
  const add = (item: T, depth: number): void => {
    if (out.length >= all.length) return;
    out.push({ item, depth });
    for (const child of all) if (child.parent === item.id && child !== item) add(child, depth + 1);
  };
  for (const b of all) if (b.parent === null || !ids.has(b.parent)) add(b, 0);
  return out;
}

/** The rings from the centre outwards; `none` is never drawn. */
export const RINGS: readonly Exclude<RadarRing, 'none'>[] = ['adopt', 'trial', 'assess', 'hold'];
export const QUADRANTS: readonly Exclude<RadarQuadrant, 'none'>[] = ['techniques', 'tools', 'platforms', 'languages_and_frameworks'];
export const LEVELS: readonly MaturityLevel[] = ['L0', 'L1', 'L2', 'L3', 'L4', 'L5'];

/** The fits from the origin of each axis outwards (SM-RG-8). */
export const FITS: readonly FitLevel[] = ['poor', 'insufficient', 'adequate', 'excellent'];
/** The portfolio's quadrants in the report's order. */
export const PORTFOLIO = ['invest', 'migrate', 'tolerate', 'eliminate'] as const;
export const CRITICALITIES: readonly Criticality[] = ['none', 'low', 'medium', 'high', 'mission_critical'];

/** The core fields an element of each type may show beside its name; the parent is left out, as it is an id. */
export function fieldsOf(type: CoreType): string[] {
  const own: Partial<Record<CoreType, string[]>> = {
    application: ['business_fit', 'technical_fit', 'fit_assessed_on', 'fit_note'],
    it_component: ['radar_ring', 'radar_quadrant', 'radar_note'],
    business_capability: ['maturity_current', 'maturity_target', 'maturity_assessed_on', 'maturity_note'],
    initiative: ['start', 'end'],
    objective: ['start', 'end'],
  };
  return ['description', 'status', 'subtype', 'owner_note', 'criticality', ...(own[type] ?? [])];
}

/** The message each choice field's values are worded by; any other field's value is shown as it is. */
const WORDED: Record<string, string> = {
  status: 'register-status', criticality: 'register-criticality', radar_ring: 'register-ring', radar_quadrant: 'register-quadrant',
  maturity_current: 'register-maturity', maturity_target: 'register-maturity', business_fit: 'register-fit', technical_fit: 'register-fit',
};

/** A field's value in words, or `null` when the element has none; a ring or quadrant of `none` is none. */
export function fieldWords(field: string, value: unknown): string | null {
  if (value === undefined || value === null || value === '') return null;
  if (value === 'none' && field.startsWith('radar_')) return null;
  const message = WORDED[field];
  return message !== undefined && typeof value === 'string' ? t(`${message}-${kebab(value)}`) : valueWords(value);
}

/** The label of a field another tool supplies, and its value in words; a value there is never drawn as a link. */
// spec: ordin-desktop/components/ScreensModule#SM-CI-7
const SOURCE_FIELDS: Record<string, string> = { name: 'register-col-name', parent: 'register-form-parent', lifecycle: 'register-card-lifecycle', valid_from: 'register-leanix-valid-from', valid_to: 'register-leanix-valid-to' };
export const sourceFieldLabel = (field: string): string => t(SOURCE_FIELDS[field] ?? `register-field-${kebab(field)}`);
export function sourceValue(field: string, value: unknown): string {
  if (field === 'lifecycle' && Array.isArray(value) && value.length > 0) return (value as { phase: string; start: string }[]).map((p) => `${t(`register-phase-${kebab(p.phase)}`)} ${p.start}`).join(', ');
  return fieldWords(field, value) ?? '–';
}

/** The kinds of a relation, or of several, in words. */
export const kindWords = (kinds: readonly string[]): string => kinds.map((k) => t(`register-relation-${kebab(k)}`)).join(', ');

export const score = (level: MaturityLevel): number => LEVELS.indexOf(level);

/** The header's tier words: "Your draft" or "Shared, as of 28 December, 14:05" (SM-RG-1, SM-RG-64). */
// spec: ordin-desktop/components/ScreensModule#SM-RG-64
export function tierWords(tier: Tier, asOf: string | null): string {
  if (tier === 'local') return t('register-tier-local');
  return asOf === null ? t('register-tier-shared-never') : t('register-tier-shared', { when: momentWords(asOf) });
}

/** Whether a register is shared, whether the person may publish it, and how current the shared copy here is. */
export function sharingOf(status: RegisterStatus | null): { connected: boolean; writes: boolean; asOf: string | null; inStep: boolean } {
  const shared = status?.shared ?? null;
  if (shared !== null) return { connected: true, writes: shared.access === 'read_write', asOf: shared.as_of ?? null, inStep: shared.in_step === true };
  const team = status?.team != null;
  return { connected: team, writes: team, asOf: team ? (status?.last_pull ?? null) : null, inStep: false };
}

/** The sentence of a code that came without one, as the status and the list of unread items give it. */
export const codeWords = (code: string): string => t(`error-${kebab(code)}`);

/** Why a place that was looked at cannot be used; `null` when it can. */
export function lookBarred(look: FolderLook): string | null {
  if (look.used_by) return t('error-rgs-folder-taken', { name: look.used_by.name });
  return look.holds == null && look.access === 'read_only' ? codeWords('RGS_SHARED_READ_ONLY') : null;
}

/** A search of `tier` with nothing narrowed. */
export function everything(tier: Tier): SearchRequest {
  return { tier, types: [], filters: [], states: [], limit: 0 };
}

/** The result, or the error to draw. */
export function outcome<T>(out: CommandOutcome<T>): { value: T | null; error: ServiceError | null } {
  return out.kind === 'ok' ? { value: out.result, error: null } : { value: null, error: out.error };
}

/** What a deletion would take, in words. */
export function countWords(c: DeleteCount): string {
  const parts = (['elements', 'relations', 'planning', 'fields'] as const).filter((k) => c[k] > 0).map((k) => t(`register-delete-count-${k}`, { count: c[k] }));
  return parts.length === 0 ? t('register-delete-nothing') : t('register-delete-counts', { items: new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(parts) });
}

/** One class of the landscape map's measure: `index` 0–4, its range, and its colour token. */
export interface MeasureClass {
  index: number;
  from: number;
  to: number;
}

/**
 * Five classes with equal-width breaks from 0 to the highest value shown (SM-RG-6). With a highest value
 * of 0 every class is 0 to 0 and every value falls in the first.
 */
export function classes(highest: number): MeasureClass[] {
  const top = Math.max(0, highest);
  const width = top / 5;
  return [0, 1, 2, 3, 4].map((index) => ({
    index,
    from: Math.round(index * width * 10) / 10,
    to: Math.round((index === 4 ? top : (index + 1) * width) * 10) / 10,
  }));
}

/** The class a value falls in; `null` for a box with no value ("Not assessed"). */
export function classOf(value: number | null, all: readonly MeasureClass[]): MeasureClass | null {
  if (value === null || all.length === 0) return null;
  const last = all[all.length - 1] as MeasureClass;
  if (last.to === 0) return all[0] ?? null;
  return all.find((c) => value <= c.to) ?? last;
}

/** The whole numbers 0 to `highest` grouped by class: every measure of the landscape map is a whole number, so a
 * class with none is left out and one with a single number is named by it. */
export function wholeClasses(highest: number): MeasureClass[] {
  const all = classes(highest);
  const out: MeasureClass[] = [];
  for (let n = 0; n <= Math.max(0, highest); n++) {
    const index = classOf(n, all)?.index ?? 0;
    const last = out.at(-1);
    if (last !== undefined && last.index === index) last.to = n;
    else out.push({ index, from: n, to: n });
  }
  return out;
}

/** Where each ring ends, as a share of the radius: the innermost is the widest, since it has the least room round it. */
export const RING_EDGES = [0.36, 0.6, 0.81, 1] as const;
/** A mark's place on the radar: quadrant `q` (0–3) is a quarter, ring `r` (0–3) a band of it. Three or more marks
 * of one place stand alternately nearer and further from the centre, so that they do not cover each other. */
export function radarPoint(q: number, r: number, n: number, count: number, size: number): { x: number; y: number } {
  const centre = size / 2;
  const inner = RING_EDGES[r - 1] ?? 0;
  const outer = RING_EDGES[r] ?? 1;
  const across = (r === 0 ? 0.6 : 0.5) + (count > 2 ? (n % 2 === 0 ? 0.18 : -0.18) : 0);
  const radius = centre * (inner + (outer - inner) * across);
  const angle = (Math.PI / 2) * (q + (n + 1) / (count + 1));
  return { x: centre + radius * Math.cos(angle), y: centre - radius * Math.sin(angle) };
}

/** A place inside a cell of side `side` for mark `n` of `count`, side by side on a square grid, and the
 * radius at which no two marks touch (SM-RG-8). */
export function cellPoint(n: number, count: number, side: number): { x: number; y: number; r: number } {
  const across = Math.max(1, Math.ceil(Math.sqrt(count)));
  const step = side / across;
  return { x: step * ((n % across) + 0.5), y: step * (Math.floor(n / across) + 0.5), r: Math.min(11, step * 0.45) };
}

/** A date as a fraction of the range `from`–`to`, clamped to 0–1. */
export function position(date: string, from: string, to: string): number {
  const a = Date.parse(from);
  const b = Date.parse(to);
  if (!(b > a)) return 0;
  return Math.min(1, Math.max(0, (Date.parse(date) - a) / (b - a)));
}

/** The months of the range `from`–`to`: where each starts, whether it opens a year, and its label, left out
 * where a long range would print them over each other (at most 12 labels). */
export function months(from: string, to: string): { start: string; year: boolean; label: string | null }[] {
  const out: { start: string; year: boolean; label: string | null }[] = [];
  const first = new Date(`${from}T00:00:00Z`);
  if (!(Date.parse(to) > first.getTime())) return out;
  const span = (Number(to.slice(0, 4)) - Number(from.slice(0, 4))) * 12 + Number(to.slice(5, 7)) - Number(from.slice(5, 7)) + 1;
  // Past 50 years the axis would be lines only.
  if (span > 600) return out;
  const every = [1, 3, 6, 12, 24, 60].find((n) => span / n <= 12) ?? 120;
  const names = new Intl.DateTimeFormat(i18n.locale, { month: 'short', timeZone: 'UTC' });
  for (let n = 0; n < span; n++) {
    const at = new Date(Date.UTC(first.getUTCFullYear(), first.getUTCMonth() + n, 1));
    const month = at.getUTCMonth();
    const start = n === 0 ? from : at.toISOString().slice(0, 10);
    const labelled = n === 0 ? every < 12 || month === 0 : (every < 12 ? month % every === 0 : month === 0 && at.getUTCFullYear() % (every / 12) === 0);
    const label = every >= 12 ? String(at.getUTCFullYear()) : `${names.format(at)}${n === 0 || month === 0 ? ` ${at.getUTCFullYear()}` : ''}`;
    out.push({ start, year: month === 0, label: labelled ? label : null });
  }
  return out;
}

/** The roadmap's default range: this year and the next, so that in December it still looks ahead. */
export function yearsFrom(today: Date): { from: string; to: string } {
  const year = today.getUTCFullYear();
  return { from: `${year}-01-01`, to: `${year + 1}-12-31` };
}

/** The name an extra field gets in the register from its label: a letter first, then letters, digits and `_`, at most 40. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-27
export const keyFrom = (label: string): string =>
  label.normalize('NFKD').toLowerCase().replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]+/g, '_').replace(/^[^a-z]+/, '').slice(0, 40).replace(/_+$/, '');

/** A value's message-id form: Fluent ids are kebab-case (`it_component` → `it-component`). */
export const kebab = (value: string): string => value.replaceAll('_', '-').toLowerCase();

/** A field's value as text: a list joined, an absent one as a dash, anything else as it is stored. */
export function valueWords(value: unknown): string {
  if (value === undefined || value === null || value === '') return '–';
  if (typeof value === 'string') return value;
  if (Array.isArray(value)) return value.length === 0 ? '–' : value.map(valueWords).join(', ');
  if (typeof value === 'object') return Object.values(value).map(valueWords).join(' ');
  return String(value);
}

/** The person closed the file chooser: nothing went wrong, so nothing is drawn. */
export const cancelled = (error: ServiceError | null): boolean => error?.code === 'DSK_DIALOG_CANCELLED';
/** A name a file can have, within the limit of the commands that write one. */
// eslint-disable-next-line no-control-regex
export const fileNameOf = (name: string): string => stripIsolates(name).replaceAll(/[/\\<>:"|?*\u0000-\u001f]/g, '-').trim().slice(0, 200);
