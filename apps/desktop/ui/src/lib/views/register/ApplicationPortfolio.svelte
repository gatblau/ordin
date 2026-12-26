<script lang="ts">
  // Application portfolio (SM-RG-8): business fit upwards and technical fit to the right, each from Poor to
  // Excellent, in four quadrants: Invest, Migrate, Tolerate, Eliminate. Each assessed application is a
  // numbered mark named in the legend beside the chart; its shape and colour show its criticality, whose
  // word is in the legend and in the mark's name. An application without both fits is listed underneath.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-8
  // spec: ordin-desktop/components/ScreensModule#SM-RG-10
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Criticality, FitLevel, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { portfolioSections } from './register-document';
  import { CRITICALITIES, FITS, PORTFOLIO, cellPoint, fieldWords, kebab, outcome } from './register-model';
  import { type FitRow, portfolioRows } from './view-layouts';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    today?: Date;
    onopen?: (id: string) => void;
  }
  let { handle, tier, today = new Date(), onopen }: Props = $props();
  // svelte-ignore state_referenced_locally
  let as_of = $state(today.toISOString().slice(0, 10));
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    let current = true;
    const params = as_of === '' ? {} : { as_of };
    void handle.call('register.report', { tier, key: 'portfolio', params }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });

  type Row = FitRow;
  interface Mark { n: number; row: Row; quadrant: (typeof PORTFOLIO)[number]; x: number; y: number; r: number }
  const rowsOf = (key: (typeof PORTFOLIO)[number] | 'not_assessed'): Row[] => portfolioRows(answer, key);

  const LEFT = 100;
  /** The strips above and below the grid that hold the quadrants' names, clear of every mark. */
  const HEAD = 20;
  const FOOT = 60;
  const CELL = 100;
  const SIZE = CELL * FITS.length;
  const marks = $derived.by<Mark[]>(() => {
    const all = PORTFOLIO.flatMap((quadrant) => rowsOf(quadrant).map((row) => ({ quadrant, row })));
    const cellOf = (row: Row): string => `${row.business_fit}.${row.technical_fit}`;
    const total = new Map<string, number>();
    for (const { row } of all) total.set(cellOf(row), (total.get(cellOf(row)) ?? 0) + 1);
    const placed = new Map<string, number>();
    return all.map(({ quadrant, row }, i) => {
      const cell = cellOf(row);
      const n = placed.get(cell) ?? 0;
      placed.set(cell, n + 1);
      const p = cellPoint(n, total.get(cell) ?? 1, CELL);
      const column = FITS.indexOf(row.technical_fit as FitLevel);
      const up = FITS.indexOf(row.business_fit as FitLevel);
      return { n: i + 1, row, quadrant, x: LEFT + column * CELL + p.x, y: HEAD + (FITS.length - 1 - up) * CELL + p.y, r: p.r };
    });
  });
  const unassessed = $derived(rowsOf('not_assessed'));

  /** The corners of each criticality's shape on a circle of radius 1; none is the circle itself. */
  const SHAPES: Record<Criticality, [number, number][]> = {
    none: [],
    low: [[-0.8, -0.8], [0.8, -0.8], [0.8, 0.8], [-0.8, 0.8]],
    medium: [[0, -1], [0.95, 0.75], [-0.95, 0.75]],
    high: [[0, -1], [1, 0], [0, 1], [-1, 0]],
    mission_critical: [[-0.5, -0.87], [0.5, -0.87], [1, 0], [0.5, 0.87], [-0.5, 0.87], [-1, 0]],
  };
  const corners = (c: Criticality, x: number, y: number, r: number): string => SHAPES[c].map(([dx, dy]) => `${x + dx * r},${y + dy * r}`).join(' ');
  const QUADRANT_AT: Record<(typeof PORTFOLIO)[number], [number, number]> = { invest: [1, 0], migrate: [0, 0], tolerate: [1, 1], eliminate: [0, 1] };

  const criticalityWords = (c: Criticality): string => t(`register-criticality-${kebab(c)}`);
  const quadrantWords = (q: string): string => t(`register-portfolio-${q}`);
  const markWords = (m: Mark): string => `${m.n}. ${m.row.name} · ${quadrantWords(m.quadrant)} · ${criticalityWords(m.row.criticality)}`;
  const fitsOf = (row: Row): string =>
    (['business_fit', 'technical_fit'] as const)
      .filter((f) => row[f] !== null && row[f] !== undefined)
      .map((f) => ` · ${t('register-portfolio-fit', { fit: t(`register-field-${kebab(f)}`), level: fieldWords(f, row[f]) ?? '' })}`)
      .join('');
  function keyed(event: KeyboardEvent, id: string): void {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    onopen?.(id);
  }

  /** What **Save as PDF…** writes of this view. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  export const sections = () => portfolioSections(answer, as_of);
</script>

{#snippet shape(c: Criticality, x: number, y: number, r: number)}
  {#if c === 'none'}<circle cx={x} cy={y} {r} class="shape crit-none" />{:else}<polygon points={corners(c, x, y, r)} class="shape crit-{c}" />{/if}
{/snippet}

<section class="portfolio" aria-labelledby="register-portfolio-heading" data-widget="application-portfolio">
  <WidgetHeader id="register-portfolio-heading" title={t('register-portfolio')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label class="field">{t('register-as-of')} <input type="date" bind:value={as_of} /></label>
      {#if answer?.truncated}<span class="truncated">{t('register-portfolio-truncated')}</span>{/if}
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if answer !== null && marks.length === 0}
    <EmptyView message="register-portfolio-empty" />
  {:else}
  <div class="body">
    <svg viewBox="0 0 {LEFT + SIZE} {HEAD + SIZE + FOOT}" class="chart" role="group" aria-label={t('register-portfolio')}>
      {#each PORTFOLIO as q (q)}
        {@const at = QUADRANT_AT[q]}
        <rect x={LEFT + (at[0] * SIZE) / 2} y={HEAD + (at[1] * SIZE) / 2} width={SIZE / 2} height={SIZE / 2} class="quadrant quadrant-{q}" />
        <text x={LEFT + (at[0] * SIZE) / 2 + SIZE / 4} y={at[1] === 0 ? HEAD - 6 : HEAD + SIZE + 14} text-anchor="middle" class="quadrant-name" data-quadrant={q}>{quadrantWords(q)}</text>
      {/each}
      {#each FITS as fit, i (fit)}
        <text x={LEFT - 6} y={HEAD + SIZE - i * CELL - CELL / 2} text-anchor="end" class="level">{t(`register-fit-${fit}`)}</text>
        <text x={LEFT + i * CELL + CELL / 2} y={HEAD + SIZE + 32} text-anchor="middle" class="level">{t(`register-fit-${fit}`)}</text>
      {/each}
      <text x={LEFT - 6} y={HEAD - 6} text-anchor="end" class="axis">{t('register-field-business-fit')}</text>
      <text x={LEFT + SIZE / 2} y={HEAD + SIZE + 52} text-anchor="middle" class="axis">{t('register-field-technical-fit')}</text>
      {#each marks as m (m.row.id)}
        <g class="mark" role="button" tabindex="0" data-id={m.row.id} data-quadrant={m.quadrant} aria-label={markWords(m)} onclick={() => onopen?.(m.row.id)} onkeydown={(e) => keyed(e, m.row.id)}>
          {@render shape(m.row.criticality, m.x, m.y, m.r)}
          <text x={m.x} y={m.y} dy="0.35em" text-anchor="middle" style:font-size="{m.r * 0.9}px">{m.n}</text>
        </g>
      {/each}
    </svg>
    <div class="words">
      <ul class="shapes" aria-label={t('register-field-criticality')}>
        {#each CRITICALITIES as c (c)}
          <li><svg viewBox="0 0 18 18" width="18" height="18" aria-hidden="true">{@render shape(c, 9, 9, 8)}</svg> {criticalityWords(c)}</li>
        {/each}
      </ul>
      <ol class="legend">
        {#each marks as m (m.row.id)}
          <li data-id={m.row.id}><button type="button" class="link" onclick={() => onopen?.(m.row.id)}>{markWords(m)}</button></li>
        {/each}
      </ol>
    </div>
  </div>
  {/if}
  {#if unassessed.length > 0}
    <h4>{t('register-not-assessed')}</h4>
    <ul class="unassessed">
      {#each unassessed as u (u.id)}<li data-id={u.id}><button type="button" class="link" onclick={() => onopen?.(u.id)}>{u.name}{fitsOf(u)}</button></li>{/each}
    </ul>
  {/if}
</section>

<style>
  /* Chart and legend side by side where both fit; else the legend below. */
  .body {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr));
    gap: var(--space-md) var(--space-32);
    align-items: start;
  }
  .chart {
    inline-size: 100%;
    block-size: auto;
    max-inline-size: 52rem;
  }
  .quadrant {
    stroke: var(--color-border-control);
  }
  .quadrant-invest {
    fill: color-mix(in srgb, var(--chart-3) 10%, var(--color-surface));
  }
  .quadrant-migrate {
    fill: color-mix(in srgb, var(--chart-1) 10%, var(--color-surface));
  }
  .quadrant-tolerate {
    fill: color-mix(in srgb, var(--chart-5) 10%, var(--color-surface));
  }
  .quadrant-eliminate {
    fill: color-mix(in srgb, var(--chart-2) 10%, var(--color-surface));
  }
  h4,
  .shapes,
  .legend,
  .unassessed {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .words {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  .shapes {
    font-size: 14px;
  }
  .legend {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 18rem), 1fr));
    gap: var(--space-06) var(--space-md);
  }
  .quadrant-name,
  .axis {
    font-size: 14px;
    font-weight: 600;
    fill: var(--color-text);
  }
  .level {
    font-size: 13px;
    fill: var(--color-text-muted);
  }
  .mark {
    cursor: pointer;
  }
  .mark text {
    fill: var(--color-text);
  }
  .shape {
    fill: var(--color-surface);
    stroke: var(--color-line-strong);
  }
  .crit-low {
    fill: var(--color-chip);
  }
  .crit-medium {
    fill: var(--color-accent-soft);
    stroke: var(--color-accent);
  }
  .crit-high {
    fill: var(--color-waiting-soft);
    stroke: var(--color-waiting-text);
  }
  .crit-mission_critical {
    fill: var(--color-danger-soft);
    stroke: var(--color-danger);
  }
  .mark:focus-visible {
    outline: 2px solid var(--color-focus);
  }
  .shapes {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
  }
  .shapes li {
    display: flex;
    align-items: center;
    gap: var(--space-04);
  }
  ul,
  ol {
    list-style: none;
    padding: 0;
  }
</style>
