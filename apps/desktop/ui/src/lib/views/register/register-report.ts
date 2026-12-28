// The register report (ScreensModule.md SM-RG-29): the whole register as one PDF, each section left out
// when it has nothing. It reads what the views read, with the fields they start from.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-29
import type { CommandOutcome } from '../../backend/backend';
import { t } from '../../i18n/fluent';
import type { DocSection, Pattern, PlanningDetail, PlanningOut, Principle, ReportAnswer, ReportKey, Target, TargetLine, Tier } from '../../service-api/register.gen';
import type { ServiceError } from '../../service-api/types.gen';
import { patternPicture } from './pattern-picture';
import { byState, isKind, type LineRow, namesOf, planningOf, principleCheckFor, SHOWS, standWords, type RoleRow, todayHere, type ViewLink, type ViewNode } from './planning-model';
import { fieldSections, inventorySections, landscapeSections, maturitySections, patternSections, portfolioSections, principleReportSections, radarSections, roadmapSections, targetSections } from './register-document';
import { outcome, yearsFrom, type RegisterHandle } from './register-model';
import { targetPicture } from './target-picture';
import { capabilitiesOf, landscapeBoxes } from './view-layouts';

/** The records of one kind that are read at a time. */
const AT_ONCE = 4;

/** What a pattern's records say, in the order its screen lists them. */
export function patternParts(detail: PlanningDetail) {
  const names = namesOf(detail);
  const children = detail.children ?? [];
  const roles = children.filter(isKind('pattern_role')).map((c) => c.record).sort((a, b) => Number(b.required) - Number(a.required) || a.name.localeCompare(b.name));
  const links = children.filter(isKind('pattern_link')).map((c) => c.record);
  const applications = children.filter(isKind('pattern_following')).map((c) => ({ id: c.record.application, name: names.get(c.record.application)?.name || t('register-reason-gone') })).sort((a, b) => a.name.localeCompare(b.name));
  return { names, roles, links, applications };
}

const rowsOf = (check: ReportAnswer | null): RoleRow[] => (check?.figures.find((f) => f.key === 'rows')?.value ?? []) as RoleRow[];
const patternInFull = (detail: PlanningDetail, check: ReportAnswer | null): DocSection[] => {
  const pattern = detail.record.record as Pattern;
  const parts = patternParts(detail);
  return patternSections({ pattern, ...parts, rows: rowsOf(check), picture: patternPicture({ pattern, roles: parts.roles, links: parts.links }) });
};
/** Several patterns in full, in the order given; one that cannot be read stops them all. */
// spec: ordin-desktop/components/ScreensModule#SM-RG-59
export async function patternsInFull(handle: RegisterHandle, tier: Tier, ids: readonly string[]): Promise<{ sections: DocSection[]; error: ServiceError | null }> {
  const sections: DocSection[] = [];
  for (let from = 0; from < ids.length; from += AT_ONCE) {
    const read = await Promise.all(ids.slice(from, from + AT_ONCE).map(async (id) => {
      const [one, check] = await Promise.all([handle.call('register.get_planning', { tier, id }), handle.call('register.report', { tier, key: 'pattern_check', params: { pattern: id } })]);
      return [outcome(one), outcome(check)] as const;
    }));
    for (const [one, check] of read) {
      if (one.value === null || check.value === null) return { sections: [], error: one.error ?? check.error };
      sections.push(...patternInFull(one.value, check.value));
    }
  }
  return { sections, error: null };
}

export async function registerReport(handle: RegisterHandle, tier: Tier, today = new Date()): Promise<{ sections: DocSection[]; error: ServiceError | null }> {
  const failed: ServiceError[] = [];
  const read = async <T,>(sent: Promise<CommandOutcome<T>>): Promise<T | null> => {
    const got = outcome(await sent);
    if (got.error !== null) failed.push(got.error);
    return got.value;
  };
  const report = (key: ReportKey, params: Record<string, unknown> = {}): Promise<ReportAnswer | null> => read(handle.call('register.report', { tier, key, params }));
  const records = async (kind: 'target' | 'pattern', one: (id: string, detail: PlanningDetail) => Promise<DocSection[]>): Promise<DocSection[]> => {
    const got = await planningOf(handle, tier, kind);
    // An older team server has none of these: the rest of the report is still worth having.
    if (got.error !== null) {
      if (tier === 'local') failed.push(got.error);
      return [];
    }
    const live = got.items.map((x: PlanningOut) => x.record as Target | Pattern).filter((r) => r.status !== 'archived').sort((a, b) => a.name.localeCompare(b.name));
    const out = new Map<string, DocSection[]>();
    const waiting = live.map((r) => r.id);
    await Promise.all(Array.from({ length: AT_ONCE }, async () => {
      for (let id = waiting.shift(); id !== undefined; id = waiting.shift()) {
        const detail = await read(handle.call('register.get_planning', { tier, id }));
        if (detail !== null) out.set(id, await one(id, detail));
      }
    }));
    return live.flatMap((r) => out.get(r.id) ?? []);
  };

  const check = async (params: Record<string, unknown>) => {
    const got = await principleCheckFor(handle, tier, params);
    if (got.error !== null) failed.push(got.error);
    return got;
  };
  /** The agreed principles and the drafts, as the list of principles has them, with how the register stands. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-43
  const principles = async (): Promise<DocSection[]> => {
    const [got, stands] = await Promise.all([planningOf(handle, tier, 'principle'), check({ results: [...SHOWS.departures] })]);
    if (got.error !== null && tier === 'local') failed.push(got.error);
    const counts = new Map(stands.counts.map((c) => [c.principle.id, c]));
    const live = got.items.map((x) => x.record as Principle).filter((p) => p.state !== 'retired');
    return principleReportSections(byState(live, (p) => p).map(({ state, items }) => ({ state, items: items.map((principle) => ({ principle, stands: standWords(principle, counts.get(principle.id)) })) })));
  };

  const as_of = todayHere(today);
  const range = yearsFrom(today);
  const [inventory, landscape, portfolio, radar, roadmap, maturity, fields] = await Promise.all([
    report('inventory'), report('landscape', { colour_by: 'application_count' }), report('portfolio', { as_of }), report('radar', { as_of }), report('roadmap', { ...range }), report('maturity_gap'),
    // The use of a field is counted on this computer only.
    tier === 'local' ? read(handle.call('register.field_use', {})) : null,
  ]);
  const targets = await records('target', async (id, detail) => {
    const [gap, view, against] = await Promise.all([report('target_gap', { target: id }), report('target_view', { target: id, context: true }), check({ target: id, results: [...SHOWS.departures] })]);
    const figure = <T,>(answer: ReportAnswer | null, key: string): T[] => (answer?.figures.find((f) => f.key === key)?.value ?? []) as T[];
    const nodes = figure<ViewNode>(view, 'nodes');
    const lines = new Map((detail.children ?? []).map((c) => [c.record.id, c.record as TargetLine]));
    return targetSections({
      target: detail.record.record as Target, gap, names: namesOf(detail), lineOf: (line) => lines.get(line), departures: against.rows,
      picture: nodes.length === 0 ? null : { picture: targetPicture(nodes, figure<ViewLink>(view, 'links'), figure<LineRow>(gap, 'lines'), 'target'), shown: 'target' },
    });
  });
  const patterns = await records('pattern', async (id, detail) => patternInFull(detail, await report('pattern_check', { pattern: id })));
  const rules = await principles();
  const lanes = (roadmap?.figures ?? []).filter((f) => f.key !== 'undated' && f.key !== 'target');
  const sections = [
    ...inventorySections(inventory),
    ...landscapeSections(landscapeBoxes(landscape), 'application_count'),
    ...portfolioSections(portfolio, as_of, t('register-doc-applications')),
    ...radarSections(radar, { as_of }, t('register-doc-technology')),
    ...roadmapSections({ lanes, all: lanes, ...range, today: as_of, markers: [], undated: (roadmap?.figures.find((f) => f.key === 'undated')?.value ?? []) as { name: string }[], isOpen: () => true }),
    ...targets, ...patterns, ...rules,
    ...maturitySections(capabilitiesOf(maturity)),
    ...fieldSections(fields ?? []),
  ];
  return { sections, error: failed[0] ?? null };
}
