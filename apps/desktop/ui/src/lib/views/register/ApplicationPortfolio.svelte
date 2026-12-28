<script lang="ts">
  // Application portfolio (SM-RG-8): business fit upwards and technical fit to the right, each from Poor to
  // Excellent, in four quadrants: Invest, Migrate, Tolerate, Eliminate. Each assessed application is a
  // numbered mark named in the legend beside the chart; its shape and colour show its criticality, whose
  // word is in the legend and in the mark's name. An application without both fits is listed underneath.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-8
  // spec: ordin-desktop/components/ScreensModule#SM-RG-10
  import { t } from '../../i18n/fluent';
  import type { Criticality, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { portfolioSections } from './register-document';
  import { CRITICALITIES, FITS, PORTFOLIO, fieldWords, kebab, outcome, type RegisterHandle } from './register-model';
  import { criticalityCorners, type FitRow, PORTFOLIO_CHART, type PortfolioMark, portfolioMarks, portfolioRows, QUADRANT_AT } from './view-layouts';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: RegisterHandle;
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

  const { left: LEFT, head: HEAD, foot: FOOT, cell: CELL, size: SIZE } = PORTFOLIO_CHART;
  const marks = $derived(portfolioMarks(answer));
  const unassessed = $derived(portfolioRows(answer, 'not_assessed'));

  const corners = (c: Criticality, x: number, y: number, r: number): string => criticalityCorners(c, x, y, r).map((p) => p.join(',')).join(' ');

  const criticalityWords = (c: Criticality): string => t(`register-criticality-${kebab(c)}`);
  const quadrantWords = (q: string): string => t(`register-portfolio-${q}`);
  const markWords = (m: PortfolioMark): string => `${m.n}. ${m.row.name} · ${quadrantWords(m.quadrant)} · ${criticalityWords(m.row.criticality)}`;
  const fitsOf = (row: FitRow): string =>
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
