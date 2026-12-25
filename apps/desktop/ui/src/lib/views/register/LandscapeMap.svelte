<script lang="ts">
  // Landscape map (SM-RG-2, SM-RG-6): the capability hierarchy as nested boxes holding their supporting
  // applications, coloured by a field or a measure. A measure is drawn in five equal-width classes from
  // 0 to the highest value shown; each box prints its number and its class's words, and a box with no
  // value says "Not assessed". Selecting a box opens the element list behind its number.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-6
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Figure, ReportAnswer, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { classOf, classes, kebab, outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, ondrill }: { handle: BackendHandle; tier: Tier; ondrill?: (request: SearchRequest) => void } = $props();
  const CHOICES = ['field:criticality', 'application_count', 'it_component_count', 'maturity_gap'] as const;
  let colourBy = $state<(typeof CHOICES)[number]>('field:criticality');
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    void handle.call('register.report', { tier, key: 'landscape', params: { colour_by: colourBy } }).then((out) => {
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
  });

  interface Box { figure: Figure; parent: string | null; value: unknown }
  const boxes = $derived<Box[]>((answer?.figures ?? []).map((f) => {
    const v = f.value as { parent: string | null; value: unknown };
    return { figure: f, parent: v.parent ?? null, value: v.value };
  }));
  const measure = $derived(colourBy !== 'field:criticality');
  const highest = $derived(Math.max(0, ...boxes.map((b) => (typeof b.value === 'number' ? b.value : 0))));
  const legend = $derived(classes(highest));
  const children = (parent: string | null): Box[] => boxes.filter((b) => b.parent === parent || (parent === null && b.parent !== null && !boxes.some((o) => o.figure.key === b.parent)));
  const label = (choice: string): string => t(`register-colour-${kebab(choice.replace('field:', ''))}`);
  const words = (b: Box): string => {
    if (!measure) return typeof b.value === 'string' ? t(`register-criticality-${kebab(b.value)}`) : '';
    if (typeof b.value !== 'number') return t('register-not-assessed');
    const c = classOf(b.value, legend);
    return `${b.value} · ${c === null ? '' : t('register-class', { from: c.from, to: c.to })}`;
  };
  const classAttr = (b: Box): string => {
    if (!measure) return typeof b.value === 'string' ? `crit-${b.value}` : '';
    const c = classOf(typeof b.value === 'number' ? b.value : null, legend);
    return c === null ? 'unassessed' : `class-${c.index}`;
  };
</script>

{#snippet level(parent: string | null)}
  {#each children(parent) as b (b.figure.key)}
    <div class="box {classAttr(b)}" data-key={b.figure.key}>
      <button type="button" class="link" aria-label={`${b.figure.label}: ${words(b)}`} onclick={() => ondrill?.(b.figure.drill_down)}>
        <strong>{b.figure.label}</strong> <span class="value">{words(b)}</span>
      </button>
      {@render level(b.figure.key)}
    </div>
  {/each}
{/snippet}

<section class="landscape" aria-labelledby="register-landscape-heading" data-widget="landscape-map">
  <WidgetHeader id="register-landscape-heading" title={t('register-landscape')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label>{t('register-colour-by')} <select value={colourBy} onchange={(e) => (colourBy = e.currentTarget.value as (typeof CHOICES)[number])}>{#each CHOICES as c (c)}<option value={c}>{label(c)}</option>{/each}</select></label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if measure}
    <ul class="legend" aria-label={label(colourBy)}>
      {#each legend as c (c.index)}<li class="class-{c.index}">{t('register-class', { from: c.from, to: c.to })}</li>{/each}
      <li class="unassessed">{t('register-not-assessed')}</li>
    </ul>
  {/if}
  <div class="map">{@render level(null)}</div>
</section>

<style>
  .map {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
  }
  .box {
    border: 1px solid var(--color-line);
    padding: var(--space-sm);
    border-radius: var(--radius-sm);
  }
  .box .box {
    margin-top: var(--space-04);
  }
  .legend {
    display: flex;
    gap: var(--space-sm);
    list-style: none;
    padding: 0;
  }
  .class-0 { background: color-mix(in srgb, var(--color-accent) 8%, var(--color-surface)); }
  .class-1 { background: color-mix(in srgb, var(--color-accent) 17%, var(--color-surface)); }
  .class-2 { background: color-mix(in srgb, var(--color-accent) 26%, var(--color-surface)); }
  .class-3 { background: color-mix(in srgb, var(--color-accent) 35%, var(--color-surface)); }
  .class-4 { background: color-mix(in srgb, var(--color-accent) 45%, var(--color-surface)); }
  .unassessed { background: transparent; }
</style>
