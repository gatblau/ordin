// The register widgets' pure rules (ScreensModule.md SM-RG-1 to SM-RG-7): tier wording, the radar's
// geometry, the landscape map's five equal-width classes, and the fixed orders of rings, quadrants and
// maturity levels. Nothing here sends a command.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-2
// spec: ordin-desktop/components/ScreensModule#SM-RG-5
// spec: ordin-desktop/components/ScreensModule#SM-RG-6
import type { CommandOutcome } from '../../backend/backend';
import { t } from '../../i18n/fluent';
import type { ServiceError } from '../../service-api/types.gen';
import type { CoreType, MaturityLevel, RadarQuadrant, RadarRing, SearchRequest, SharedRevision, Tier } from '../../service-api/register.gen';

export const REGISTER_SCREEN = 'register';

/** The commands every widget reads with; the screen is offered only when the backend answers them. */
export const REGISTER_READS = ['register.status', 'register.search', 'register.get', 'register.neighbours', 'register.report'] as const;

export const CORE_TYPES: readonly CoreType[] = [
  'application', 'it_component', 'business_capability', 'process', 'organisation', 'data_object',
  'interface', 'provider', 'technical_stack', 'initiative', 'objective', 'platform',
];

/** The rings from the centre outwards; `none` is never drawn. */
export const RINGS: readonly Exclude<RadarRing, 'none'>[] = ['adopt', 'trial', 'assess', 'hold'];
export const QUADRANTS: readonly Exclude<RadarQuadrant, 'none'>[] = ['techniques', 'tools', 'platforms', 'languages_and_frameworks'];
export const LEVELS: readonly MaturityLevel[] = ['L0', 'L1', 'L2', 'L3', 'L4', 'L5'];

export const score = (level: MaturityLevel): number => LEVELS.indexOf(level);

/** The header's tier words: "Your draft" or "Shared, revision N" (SM-RG-1, SM-RG-2). */
export function tierWords(tier: Tier, revision: SharedRevision | null | undefined): string {
  return tier === 'shared' ? t('register-tier-shared', { revision: revision ?? 0 }) : t('register-tier-local');
}

/** A search of `tier` with nothing narrowed. */
export function everything(tier: Tier): SearchRequest {
  return { tier, types: [], filters: [], states: [], limit: 0 };
}

/** The result, or the error to draw. */
export function outcome<T>(out: CommandOutcome<T>): { value: T | null; error: ServiceError | null } {
  return out.kind === 'ok' ? { value: out.result, error: null } : { value: null, error: out.error };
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

/** A mark's place on the radar: quadrant `q` (0–3) is a quarter, ring `r` (0–3) a band of it. */
export function radarPoint(q: number, r: number, n: number, count: number, size: number): { x: number; y: number } {
  const centre = size / 2;
  const band = centre / RINGS.length;
  const radius = band * r + band * 0.55;
  const start = (Math.PI / 2) * q;
  const angle = start + ((n + 1) / (count + 1)) * (Math.PI / 2);
  return { x: centre + radius * Math.cos(angle), y: centre - radius * Math.sin(angle) };
}

/** A date as a fraction of the range `from`–`to`, clamped to 0–1. */
export function position(date: string, from: string, to: string): number {
  const a = Date.parse(from);
  const b = Date.parse(to);
  if (!(b > a)) return 0;
  return Math.min(1, Math.max(0, (Date.parse(date) - a) / (b - a)));
}

/** The first and last day of the year holding `today` (the roadmap's default range). */
export function yearOf(today: Date): { from: string; to: string } {
  const year = today.getUTCFullYear();
  return { from: `${year}-01-01`, to: `${year}-12-31` };
}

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
