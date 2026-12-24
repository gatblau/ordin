<script lang="ts">
  // Maturity assessment (SM-RG-5): capabilities in their hierarchy, each with a bar for the current score,
  // a marker for the target, the gap as a number, the assessed date and a trend with one point per past
  // score. Scores read "L2 Repeatable". Unassessed capabilities are listed apart; an Average per level
  // line shows the report's averages.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { MaturityLevel, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { kebab, outcome, score } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier }: { handle: BackendHandle; tier: Tier } = $props();
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);
  $effect(() => {
    void handle.call('register.report', { tier, key: 'maturity_gap', params: {} }).then((out) => {
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
  });

  interface Row { maturity_current: MaturityLevel; maturity_target: MaturityLevel | null; gap: number | null; maturity_assessed_on: string | null; level: number; trend: { date: string; maturity: MaturityLevel }[] }
  const rows = $derived((answer?.figures ?? []).filter((f) => f.key !== 'levels' && f.key !== 'not_assessed'));
  const levels = $derived((answer?.figures.find((f) => f.key === 'levels')?.value ?? []) as { level: number; average_current: number | null; average_gap: number | null }[]);
  const unassessed = $derived((answer?.figures.find((f) => f.key === 'not_assessed')?.value ?? []) as { id: string; name: string }[]);
  const pct = (level: MaturityLevel): number => (score(level) / 5) * 100;
</script>

<section class="maturity" aria-labelledby="register-maturity-heading" data-widget="maturity-assessment">
  <WidgetHeader id="register-maturity-heading" title={t('register-maturity')} {tier} revision={answer?.revision ?? null} />
  <ErrorLine {error} />
  <ul class="rows">
    {#each rows as f (f.key)}
      {@const r = f.value as Row}
      <li data-id={f.key} style:padding-left="{r.level * 1.2}rem">
        <span class="name">{f.label}</span>
        <span class="track"><span class="bar" style:width="{pct(r.maturity_current)}%"></span>{#if r.maturity_target}<span class="target" style:left="{pct(r.maturity_target)}%" aria-hidden="true"></span>{/if}</span>
        <span class="score">{t(`register-maturity-${kebab(r.maturity_current)}`)}</span>
        {#if r.maturity_target}<span class="target-words">{t('register-target', { level: t(`register-maturity-${kebab(r.maturity_target)}`) })}</span>{/if}
        {#if r.gap !== null}<span class="gap">{t('register-gap', { gap: r.gap })}</span>{/if}
        {#if r.maturity_assessed_on}<span class="assessed">{t('register-assessed', { date: r.maturity_assessed_on })}</span>{/if}
        <span class="trend" aria-label={t('register-trend')} data-points={r.trend.length}>{r.trend.map((p) => p.maturity).join(' → ')}</span>
      </li>
    {/each}
  </ul>
  <p class="average">{t('register-average')}: {levels.map((l) => t('register-average-level', { level: l.level, current: l.average_current ?? '—', gap: l.average_gap ?? '—' })).join('; ')}</p>
  {#if unassessed.length > 0}
    <h4>{t('register-not-assessed')}</h4>
    <ul class="unassessed">{#each unassessed as u (u.id)}<li data-id={u.id}>{u.name}</li>{/each}</ul>
  {/if}
</section>

<style>
  .rows {
    list-style: none;
    padding: 0;
  }
  .rows li {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
    flex-wrap: wrap;
  }
  .track {
    position: relative;
    display: inline-block;
    width: 8rem;
    height: 0.8rem;
    border: 1px solid var(--color-border);
  }
  .bar {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    background: var(--color-accent);
  }
  .target {
    position: absolute;
    top: -2px;
    bottom: -2px;
    width: 2px;
    background: var(--color-text);
  }
</style>
