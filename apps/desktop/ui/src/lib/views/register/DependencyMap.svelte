<script lang="ts">
  // Dependency map (SM-RG-5): from one element, what it depends on (downstream) on one side and what
  // depends on it (upstream) on the other, in layers by distance, up to the report's 6 steps (Steps 1–6).
  // Each element carries its criticality in words; a single point of failure carries the mark and the
  // words "Single point of failure". A truncated answer says "Showing the nearest 2,000".
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { kebab, outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, id, name }: { handle: BackendHandle; tier: Tier; id: string; name: string } = $props();
  let steps = $state(6);
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);
  $effect(() => {
    void handle.call('register.report', { tier, key: 'dependency_impact', params: { id, steps } }).then((out) => {
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
  });

  interface Row { id: string; name: string; distance: number; criticality: string; single_point_of_failure: boolean }
  const side = (key: string): Row[] => ((answer?.figures.find((f) => f.key === key)?.value as { rows?: Row[] } | undefined)?.rows ?? []);
  const layers = (rows: Row[]): [number, Row[]][] => {
    const by = new Map<number, Row[]>();
    for (const r of rows) by.set(r.distance, [...(by.get(r.distance) ?? []), r]);
    return [...by.entries()].sort((a, b) => a[0] - b[0]);
  };
</script>

{#snippet column(key: string, title: string)}
  <div class="side" data-side={key}>
    <h4>{title}</h4>
    {#each layers(side(key)) as [distance, rows] (distance)}
      <div class="layer" data-distance={distance}>
        <span class="distance">{t('register-distance', { distance })}</span>
        <ul>
          {#each rows as r (r.id)}
            <li data-id={r.id} class="crit-{r.criticality}" class:spof={r.single_point_of_failure}>
              {r.name} · {t(`register-criticality-${kebab(r.criticality)}`)}{#if r.single_point_of_failure} · <strong class="spof-mark">⚠ {t('register-spof')}</strong>{/if}
            </li>
          {/each}
        </ul>
      </div>
    {/each}
  </div>
{/snippet}

<section class="dependency-map" aria-labelledby="register-dependencies-heading" data-widget="dependency-map">
  <WidgetHeader id="register-dependencies-heading" title={t('register-dependencies', { name })} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label>{t('register-steps')} <select bind:value={steps}>{#each [1, 2, 3, 4, 5, 6] as s (s)}<option value={s}>{s}</option>{/each}</select></label>
      {#if answer?.truncated}<span class="truncated">{t('register-nearest')}</span>{/if}
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  <div class="sides">
    {@render column('downstream', t('register-downstream'))}
    {@render column('upstream', t('register-upstream'))}
  </div>
</section>

<style>
  .sides {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-md);
  }
  ul {
    list-style: none;
    padding: 0;
  }
</style>
