<script lang="ts">
  // Maturity assessment (SM-RG-5, SM-RG-14): the capabilities in their hierarchy on one L0–L5 scale, each
  // with a bar for the current score, a marker for the target, the gap, the date and a trend line; the
  // unassessed listed apart. **Capability model** narrows it to one model. A capability's name opens its
  // card, where the person edits its scores.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { MaturityLevel, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import ModelSelect from './ModelSelect.svelte';
  import { kebab, LEVELS, models, outcome, score, treeOrder, within } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, onopen }: { handle: BackendHandle; tier: Tier; onopen?: (id: string) => void } = $props();
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);
  let model = $state('');
  $effect(() => {
    void handle.call('register.report', { tier, key: 'maturity_gap', params: {} }).then((out) => {
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
  });

  interface Row { maturity_current: MaturityLevel; maturity_target: MaturityLevel | null; gap: number | null; maturity_assessed_on: string | null; level: number; parent?: string | null; trend: { date: string; maturity: MaturityLevel }[] }
  interface Capability { id: string; name: string; parent: string | null; row: Row | null }
  const every = $derived<Capability[]>([
    ...(answer?.figures ?? []).filter((f) => f.key !== 'levels' && f.key !== 'not_assessed').map((f) => ({ id: f.key, name: f.label, parent: (f.value as Row).parent ?? null, row: f.value as Row })),
    ...((answer?.figures.find((f) => f.key === 'not_assessed')?.value ?? []) as { id: string; name: string; parent?: string | null }[]).map((u) => ({ id: u.id, name: u.name, parent: u.parent ?? null, row: null })),
  ]);
  const chosen = $derived(within(every, model));
  /** An unassessed capability above an assessed one is drawn as a heading, so the hierarchy stays readable. */
  const rows = $derived.by(() => {
    const byId = new Map(chosen.map((c) => [c.id, c]));
    const above = new Set<string>();
    for (const c of chosen) {
      if (c.row === null) continue;
      for (let p = c.parent; p !== null && !above.has(p); p = byId.get(p)?.parent ?? null) above.add(p);
    }
    return treeOrder(chosen).filter(({ item }) => item.row !== null || above.has(item.id));
  });
  const assessed = $derived(chosen.flatMap((c) => (c.row === null ? [] : [c.row])));
  const unassessed = $derived(chosen.filter((c) => c.row === null));
  const mean = (all: number[]): string => (all.length === 0 ? '–' : (Math.round((all.reduce((a, b) => a + b, 0) / all.length) * 10) / 10).toString());
  const levels = $derived((answer?.figures.find((f) => f.key === 'levels')?.value ?? []) as { level: number; average_current: number | null; average_gap: number | null }[]);
  const pct = (level: MaturityLevel): number => (score(level) / 5) * 100;
  const line = (trend: Row['trend']): string => trend.map((p, n) => `${trend.length === 1 ? 50 : (n / (trend.length - 1)) * 96 + 2},${22 - score(p.maturity) * 4}`).join(' ');
</script>

<section class="maturity" aria-labelledby="register-maturity-heading" data-widget="maturity-assessment">
  <WidgetHeader id="register-maturity-heading" title={t('register-maturity')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}<ModelSelect options={models(every)} bind:value={model} />{/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if answer !== null && assessed.length === 0}
    <EmptyView message="register-maturity-empty" how={unassessed.length > 0 ? 'register-maturity-how' : 'register-empty-how'} />
  {:else if answer !== null}
    <ul class="summary">
      <li><strong>{assessed.length} / {chosen.length}</strong> {t('register-maturity-assessed-count')}</li>
      <li><strong>{mean(assessed.map((r) => score(r.maturity_current)))}</strong> {t('register-maturity-mean')}</li>
      <li><strong>{mean(assessed.flatMap((r) => (r.gap === null ? [] : [r.gap])))}</strong> {t('register-maturity-mean-gap')}</li>
    </ul>
    <div class="scroll">
      <div class="scale" aria-hidden="true"><span></span><span class="marks">{#each LEVELS as l (l)}<span style:left="{pct(l)}%">{l}</span>{/each}</span></div>
      <ul class="rows">
        {#each rows as { item, depth } (item.id)}
          {@const r = item.row}
          <li data-id={item.id} class:heading={r === null}>
            <button type="button" class="link name" style:padding-inline-start="{depth * 1.1}rem" onclick={() => onopen?.(item.id)}>{item.name}</button>
            {#if r !== null}
              <span class="track">
                {#each LEVELS as l (l)}<span class="tick" style:left="{pct(l)}%"></span>{/each}
                {#if r.maturity_target && r.gap}<span class="to-go" style:left="{pct(r.maturity_current)}%" style:width="{pct(r.maturity_target) - pct(r.maturity_current)}%"></span>{/if}
                <span class="bar level-{r.maturity_current}" style:width="{Math.max(1.5, pct(r.maturity_current))}%"></span>
                {#if r.maturity_target}<span class="target" style:left="{pct(r.maturity_target)}%" aria-hidden="true"></span>{/if}
              </span>
              <span class="words"><span class="score">{t(`register-maturity-${kebab(r.maturity_current)}`)}</span>{#if r.maturity_target}<span class="target-words">{t('register-target', { level: t(`register-maturity-${kebab(r.maturity_target)}`) })}</span>{/if}</span>
              <span class="words"><span>{#if r.gap !== null}<span class="gap" class:open={r.gap > 0}>{t('register-gap', { gap: r.gap })}</span>{/if}</span>{#if r.maturity_assessed_on}<span class="assessed">{t('register-assessed', { date: r.maturity_assessed_on })}</span>{/if}</span>
              <svg class="trend" viewBox="0 0 100 24" role="img" aria-label="{t('register-trend')}: {r.trend.map((p) => `${p.maturity} ${p.date}`).join(', ')}" data-points={r.trend.length}>
                <polyline points={line(r.trend)} />
                {#each r.trend as p, n (p.date + n)}{@const xy = (line(r.trend).split(' ')[n] ?? '0,0').split(',')}<circle cx={xy[0]} cy={xy[1]} r="2.2" />{/each}
              </svg>
            {/if}
          </li>
        {/each}
      </ul>
    </div>
    {#if model === ''}<p class="average">{t('register-average')}: {levels.filter((l) => l.average_current !== null).map((l) => t('register-average-level', { level: l.level, current: l.average_current ?? '–', gap: l.average_gap ?? '–' })).join('; ')}</p>{/if}
  {/if}
  {#if unassessed.length > 0}
    <h4>{t('register-not-assessed')}</h4>
    <ul class="unassessed">{#each unassessed as u (u.id)}<li data-id={u.id}><button type="button" class="link" onclick={() => onopen?.(u.id)}>{u.name}</button></li>{/each}</ul>
  {/if}
</section>

<style>
  .summary {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .summary li {
    flex: 1 1 12rem;
    padding: var(--space-sm) var(--space-14);
    border-radius: var(--radius-md);
    background: var(--color-chip);
    font-size: 14px;
  }
  .summary strong {
    display: block;
    font-size: 22px;
  }
  .scroll {
    overflow-x: auto;
  }
  .scale,
  .rows li {
    display: grid;
    grid-template-columns: minmax(9rem, 14rem) minmax(11rem, 1fr) 9.5rem 9rem 6rem;
    gap: var(--space-md);
    align-items: center;
    min-inline-size: 49rem;
  }
  .scale {
    font-size: 12px;
    color: var(--color-text-muted);
  }
  .marks {
    position: relative;
    block-size: 1.2rem;
  }
  .marks > span {
    position: absolute;
    transform: translateX(-50%);
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .rows li {
    padding-block: var(--space-06);
    border-block-start: 1px solid var(--color-line);
  }
  .name {
    text-align: start;
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  .heading .name {
    font-weight: 600;
  }
  .track {
    position: relative;
    block-size: 1.1rem;
    background: var(--color-chip);
    border-radius: 3px;
  }
  .tick {
    position: absolute;
    inset-block: 0;
    border-inline-start: 1px solid var(--color-line-strong);
  }
  .bar,
  .to-go {
    position: absolute;
    inset-block: 0;
    border-radius: 3px;
  }
  .bar {
    inset-inline-start: 0;
    background: var(--chart-3);
  }
  .level-L0,
  .level-L1 {
    background: var(--chart-2);
  }
  .level-L2 {
    background: var(--chart-5);
  }
  .to-go {
    background: repeating-linear-gradient(135deg, var(--color-line-strong) 0 3px, transparent 3px 7px);
  }
  .target {
    position: absolute;
    inset-block: -4px;
    inline-size: 4px;
    margin-inline-start: -2px;
    border-radius: 2px;
    background: var(--color-text);
  }
  .words {
    display: flex;
    flex-direction: column;
    font-size: 13px;
  }
  .score {
    font-weight: 600;
  }
  .target-words,
  .assessed {
    color: var(--color-text-muted);
  }
  .gap.open {
    font-weight: 600;
    color: var(--color-waiting-text);
  }
  .trend {
    inline-size: 100%;
    block-size: 28px;
  }
  .trend polyline {
    fill: none;
    stroke: var(--color-accent);
    stroke-width: 1.5px;
  }
  .trend circle {
    fill: var(--color-accent);
  }
  .average {
    margin: 0;
    font-size: 14px;
    color: var(--color-text-muted);
  }
  h4 {
    margin: 0;
  }
  .unassessed {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    list-style: none;
    margin: 0;
    padding: 0;
  }
</style>
