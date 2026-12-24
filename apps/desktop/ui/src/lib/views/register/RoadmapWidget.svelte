<script lang="ts">
  // Roadmap (SM-RG-5): time left to right over the chosen range (default the current year); one lane per
  // objective chosen in Show objectives, holding its initiatives as bars from start to end; under each
  // initiative the elements it changes with their lifecycle phases; a replacement is an arrow from the
  // old element's phase-out to the new one's phase-in. Undated initiatives are listed under it.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { LifecyclePhase, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { kebab, outcome, position, yearOf } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, today = new Date() }: { handle: BackendHandle; tier: Tier; today?: Date } = $props();
  // svelte-ignore state_referenced_locally
  const year = yearOf(today);
  let from = $state(year.from);
  let to = $state(year.to);
  let shown = $state<string[]>([]);
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    const params: Record<string, unknown> = { from, to };
    void handle.call('register.report', { tier, key: 'roadmap', params }).then((out) => {
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
  });

  interface Changed { id: string; name: string; lifecycle: LifecyclePhase[] }
  interface Replacement { relation: string; new: string; old: string; old_phase_out: string | null; new_phase_in: string | null }
  interface Initiative { id: string; name: string; start: string; end: string; elements: Changed[]; replaces: Replacement[] }
  const lanes = $derived((answer?.figures ?? []).filter((f) => f.key !== 'undated'));
  const visible = $derived(shown.length === 0 ? lanes : lanes.filter((l) => shown.includes(l.key)));
  const undated = $derived(((answer?.figures.find((f) => f.key === 'undated')?.value ?? []) as { id: string; name: string }[]));
  const at = (date: string | null | undefined): number => (date ? position(date, from, to) * 100 : 0);
  const nameOf = (i: Initiative, id: string): string => i.elements.find((e) => e.id === id)?.name ?? id;
</script>

<section class="roadmap" aria-labelledby="register-roadmap-heading" data-widget="roadmap">
  <WidgetHeader id="register-roadmap-heading" title={t('register-roadmap')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label>{t('register-from')} <input type="date" bind:value={from} /></label>
      <label>{t('register-to')} <input type="date" bind:value={to} /></label>
      <label>{t('register-show-objectives')}
        <select multiple bind:value={shown}>{#each lanes as l (l.key)}<option value={l.key}>{l.key === 'no_objective' ? t('register-no-objective') : l.label}</option>{/each}</select>
      </label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#each visible as lane (lane.key)}
    {@const initiatives = ((lane.value as { initiatives: Initiative[] }).initiatives ?? [])}
    <div class="lane" data-lane={lane.key}>
      <h4>{lane.key === 'no_objective' ? t('register-no-objective') : lane.label}</h4>
      {#each initiatives as i (i.id)}
        <div class="initiative" data-id={i.id}>
          <div class="track"><span class="bar" style:left="{at(i.start)}%" style:width="{at(i.end) - at(i.start)}%" aria-label="{i.name}: {i.start} – {i.end}">{i.name}</span></div>
          {#each i.elements as e (e.id)}
            <div class="track element" data-id={e.id}>
              <span class="name">{e.name}</span>
              {#each e.lifecycle as p (p.phase)}<span class="phase phase-{p.phase}" style:left="{at(p.start)}%">{t(`register-phase-${kebab(p.phase)}`)}</span>{/each}
            </div>
          {/each}
          {#each i.replaces as r (r.relation)}
            <svg class="arrow" viewBox="0 0 100 10" preserveAspectRatio="none" role="img" aria-label={t('register-replaces', { new: nameOf(i, r.new), old: nameOf(i, r.old) })} data-from={r.old_phase_out} data-to={r.new_phase_in}>
              <line x1={at(r.old_phase_out)} y1="5" x2={at(r.new_phase_in)} y2="5" />
            </svg>
          {/each}
        </div>
      {/each}
    </div>
  {/each}
  {#if undated.length > 0}
    <h4>{t('register-undated')}</h4>
    <ul class="undated">{#each undated as u (u.id)}<li>{u.name}</li>{/each}</ul>
  {/if}
</section>

<style>
  .track {
    position: relative;
    height: 1.6rem;
  }
  .bar,
  .phase {
    position: absolute;
    top: 0;
    bottom: 0;
    border: 1px solid var(--color-border);
    white-space: nowrap;
    overflow: hidden;
  }
  .arrow {
    width: 100%;
    height: 10px;
  }
  .arrow line {
    stroke: currentColor;
  }
</style>
