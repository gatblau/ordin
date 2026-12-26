<script lang="ts">
  // Roadmap (SM-RG-5, SM-RG-12): time runs left to right over a chosen range under a month axis, with a
  // line at today. One lane per objective holds its initiatives as bars; under each initiative are the
  // elements it changes, each phase drawn from its start to the next one's, and an arrow from the old
  // element's phase out to the new one's phase in. Names stand in a column of their own.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { LifecyclePhase, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { kebab, months, outcome, PHASES, position, yearsFrom } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, today = new Date(), onopen }: { handle: BackendHandle; tier: Tier; today?: Date; onopen?: (id: string) => void } = $props();
  // svelte-ignore state_referenced_locally
  const range = yearsFrom(today);
  let from = $state(range.from);
  let to = $state(range.to);
  let shown = $state('');
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    let current = true;
    const params: Record<string, unknown> = { from, to };
    void handle.call('register.report', { tier, key: 'roadmap', params }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });

  interface Changed { id: string; name: string; lifecycle: LifecyclePhase[] }
  interface Replacement { relation: string; new: string; old: string; old_phase_out: string | null; new_phase_in: string | null }
  interface Initiative { id: string; name: string; start: string; end: string; elements: Changed[]; replaces: Replacement[] }
  const lanes = $derived((answer?.figures ?? []).filter((f) => f.key !== 'undated'));
  const visible = $derived(shown === '' ? lanes : lanes.filter((l) => l.key === shown));
  const undated = $derived(((answer?.figures.find((f) => f.key === 'undated')?.value ?? []) as { id: string; name: string }[]));
  const at = (date: string): number => position(date, from, to) * 100;
  const nameOf = (i: Initiative, id: string): string => i.elements.find((e) => e.id === id)?.name ?? id;
  const axis = $derived(months(from, to));
  const now = $derived(today.toISOString().slice(0, 10));
  /** The phases that touch the range, each from its start to the next one's. */
  const segments = (e: Changed): { phase: LifecyclePhase; left: number; width: number }[] => {
    const sorted = [...e.lifecycle].sort((a, b) => a.start.localeCompare(b.start));
    return sorted.map((phase, n) => ({ phase, end: sorted[n + 1]?.start ?? '9999-12-31' }))
      .filter((s) => s.phase.start <= to && s.end > from)
      .map((s) => ({ phase: s.phase, left: at(s.phase.start), width: (s.end > to ? 100 : at(s.end)) - at(s.phase.start) }));
  };
</script>

{#snippet back()}
  {#each axis as m (m.start)}<span class="tick" class:year={m.year} style:left="{at(m.start)}%"></span>{/each}
  {#if now >= from && now <= to}<span class="now" style:left="{at(now)}%"></span>{/if}
{/snippet}

<section class="roadmap" aria-labelledby="register-roadmap-heading" data-widget="roadmap">
  <WidgetHeader id="register-roadmap-heading" title={t('register-roadmap')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label class="field">{t('register-show-objectives')}
        <select name="objective" value={shown} onchange={(e) => (shown = e.currentTarget.value)}><option value="">{t('register-objectives-all')}</option>{#each lanes as l (l.key)}<option value={l.key}>{l.key === 'no_objective' ? t('register-no-objective') : l.label}</option>{/each}</select>
      </label>
      <label class="field">{t('register-from')} <input type="date" name="from" bind:value={from} /></label>
      <label class="field">{t('register-to')} <input type="date" name="to" bind:value={to} /></label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if answer !== null && lanes.length === 0}
    <EmptyView message="register-roadmap-empty" />
  {:else if answer !== null}
    <ul class="keys" aria-label={t('register-form-lifecycle')}>
      <li><span class="swatch bar-key"></span>{t('register-type-initiative')}</li>
      {#each PHASES as p (p)}<li><span class="swatch phase-{p}"></span>{t(`register-phase-${kebab(p)}`)}</li>{/each}
      {#if now >= from && now <= to}<li><span class="now-key"></span>{t('register-today')}</li>{/if}
    </ul>
    <div class="chart">
      <div class="line axis" aria-hidden="true">
        <span></span>
        <div class="track">{#each axis as m (m.start)}{#if m.label !== null}<span class="month" style:left="{at(m.start)}%">{m.label}</span>{/if}{/each}</div>
      </div>
      {#each visible as lane (lane.key)}
        {@const initiatives = ((lane.value as { initiatives: Initiative[] }).initiatives ?? [])}
        <div class="lane" data-lane={lane.key}>
          <h4>{lane.key === 'no_objective' ? t('register-no-objective') : lane.label}</h4>
          {#each initiatives as i (i.id)}
            <div class="initiative" data-id={i.id}>
              <div class="line">
                <button type="button" class="link name" onclick={() => onopen?.(i.id)}>{i.name}</button>
                <div class="track">{@render back()}<span class="bar" role="img" style:left="{at(i.start)}%" style:width="{Math.max(0.6, at(i.end) - at(i.start))}%" aria-label="{i.name}: {i.start} – {i.end}" title="{i.start} – {i.end}"></span></div>
              </div>
              {#each i.elements as e (e.id)}
                <div class="line element" data-id={e.id}>
                  <button type="button" class="link name" onclick={() => onopen?.(e.id)}>{e.name}</button>
                  <div class="track">{@render back()}{#each segments(e) as s (s.phase.phase)}<span class="phase phase-{s.phase.phase}" style:left="{s.left}%" style:width="{Math.max(0, s.width)}%" title="{t(`register-phase-${kebab(s.phase.phase)}`)} {s.phase.start}">{t(`register-phase-${kebab(s.phase.phase)}`)}</span>{/each}</div>
                </div>
              {/each}
              {#each i.replaces as r (r.relation)}
                {@const words = t('register-replaces', { new: nameOf(i, r.new), old: nameOf(i, r.old) })}
                <div class="line replacement">
                  <span class="name replaced">{words}</span>
                  <div class="track">{@render back()}
                    {#if r.old_phase_out !== null && r.new_phase_in !== null}
                      {@const a = at(r.old_phase_out)}
                      {@const b = at(r.new_phase_in)}
                      <svg class="arrow" viewBox="0 0 100 10" preserveAspectRatio="none" role="img" aria-label={words} data-from={r.old_phase_out} data-to={r.new_phase_in}><line x1={a} y1="5" x2={b} y2="5" /></svg>
                      <span class="head" class:back={b < a} style:left="{b}%"></span>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {/each}
        </div>
      {/each}
    </div>
  {/if}
  {#if undated.length > 0}
    <h4>{t('register-undated')}</h4>
    <ul class="undated">{#each undated as u (u.id)}<li><button type="button" class="link" onclick={() => onopen?.(u.id)}>{u.name}</button></li>{/each}</ul>
  {/if}
</section>

<style>
  h4 {
    margin: 0;
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    list-style: none;
    padding: 0;
    margin: 0;
    font-size: 13px;
  }
  .keys li {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  .swatch {
    inline-size: 22px;
    block-size: 12px;
    border-radius: 3px;
  }
  .now-key {
    inline-size: 0;
    block-size: 14px;
    border-inline-start: 2px dashed var(--color-danger);
  }
  .chart {
    overflow-x: auto;
  }
  .axis,
  .lane {
    min-inline-size: 44rem;
  }
  .line {
    display: grid;
    grid-template-columns: 14rem 1fr;
    gap: var(--space-sm);
    align-items: center;
  }
  .lane {
    padding: var(--space-sm) 0;
    border-block-start: 1px solid var(--color-line-strong);
  }
  .lane h4 {
    margin-block-end: var(--space-06);
  }
  .initiative + .initiative {
    margin-block-start: var(--space-sm);
  }
  .name {
    min-inline-size: 0;
    text-align: start;
    font-size: 14px;
    overflow-wrap: anywhere;
  }
  .element .name,
  .replacement .name {
    padding-inline-start: var(--space-md);
    font-size: 13px;
  }
  .replaced {
    color: var(--color-text-muted);
  }
  .track {
    position: relative;
    block-size: 1.9rem;
  }
  .element .track,
  .replacement .track {
    block-size: 1.6rem;
  }
  .month {
    position: absolute;
    inset-block-end: 2px;
    font-size: 12px;
    color: var(--color-text-muted);
    padding-inline-start: 3px;
    white-space: nowrap;
  }
  .tick {
    position: absolute;
    inset-block: 0;
    border-inline-start: 1px solid var(--color-line);
  }
  .tick.year {
    border-color: var(--color-border-control);
  }
  .now {
    position: absolute;
    inset-block: 0;
    z-index: 1;
    border-inline-start: 2px dashed var(--color-danger);
  }
  .bar,
  .phase {
    position: absolute;
    inset-block: 3px;
    box-sizing: border-box;
    border-radius: 4px;
    overflow: hidden;
    white-space: nowrap;
  }
  .bar,
  .bar-key {
    background: var(--chart-1);
  }
  .phase {
    font-size: 12px;
    padding-inline: var(--space-06);
    color: var(--color-text);
    display: flex;
    align-items: center;
  }
  .phase-plan { background: color-mix(in srgb, var(--chart-6) 25%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--chart-6); }
  .phase-phase_in { background: color-mix(in srgb, var(--chart-7) 25%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--chart-7); }
  .phase-active { background: color-mix(in srgb, var(--chart-3) 28%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--chart-3); }
  .phase-phase_out { background: color-mix(in srgb, var(--chart-2) 28%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--chart-2); }
  .phase-end_of_life { background: color-mix(in srgb, var(--color-danger) 28%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--color-danger); }
  .arrow {
    position: absolute;
    inset: 0;
    inline-size: 100%;
    block-size: 100%;
  }
  .arrow line {
    stroke: var(--color-text);
    stroke-width: 2px;
    vector-effect: non-scaling-stroke;
  }
  .head {
    position: absolute;
    inset-block-start: calc(50% - 5px);
    margin-inline-start: -8px;
    border-block: 5px solid transparent;
    border-inline-start: 8px solid var(--color-text);
  }
  .head.back {
    margin-inline-start: 0;
    transform: scaleX(-1);
  }
  .undated {
    margin: 0;
    padding-inline-start: var(--space-md);
  }
</style>
