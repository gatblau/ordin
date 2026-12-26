<script lang="ts">
  // Landscape map (SM-RG-2, SM-RG-6): the capability hierarchy as nested boxes holding their supporting
  // applications, coloured by a field or a measure. A measure is drawn in five equal-width classes from
  // 0 to the highest value shown, named by the whole numbers in them; each box prints its number in words, and a box with no
  // value says "Not assessed". Selecting a box opens the element list behind its number; selecting an
  // application opens its card.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-6
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Figure, ReportAnswer, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import ModelSelect from './ModelSelect.svelte';
  import { classOf, classes, CRITICALITIES, kebab, models, outcome, wholeClasses, within } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props { handle: BackendHandle; tier: Tier; ondrill?: (request: SearchRequest) => void; onopen?: (id: string) => void }
  let { handle, tier, ondrill, onopen }: Props = $props();
  const CHOICES = ['application_count', 'it_component_count', 'maturity_gap', 'field:criticality'] as const;
  let colourBy = $state<(typeof CHOICES)[number]>('application_count');
  let model = $state('');
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    let current = true;
    void handle.call('register.report', { tier, key: 'landscape', params: { colour_by: colourBy } }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });

  interface Named { id: string; name: string }
  interface Box { id: string; name: string; figure: Figure; parent: string | null; value: unknown; applications: Named[] }
  const every = $derived<Box[]>((answer?.figures ?? []).map((f) => {
    const v = f.value as { parent: string | null; value: unknown; applications?: Named[] };
    return { id: f.key, name: f.label, figure: f, parent: v.parent ?? null, value: v.value, applications: v.applications ?? [] };
  }));
  const boxes = $derived(within(every, model));
  const measure = $derived(colourBy !== 'field:criticality');
  const highest = $derived(Math.max(0, ...boxes.map((b) => (typeof b.value === 'number' ? b.value : 0))));
  const ranges = $derived(classes(highest));
  const legend = $derived(wholeClasses(highest));
  const WORDS = { application_count: 'register-count-applications', it_component_count: 'register-count-components', maturity_gap: 'register-gap' } as const;
  const children = (parent: string | null): Box[] => boxes.filter((b) => (parent === null ? b.parent === null || !boxes.some((o) => o.id === b.parent) : b.parent === parent));
  const label = (choice: string): string => t(`register-colour-${kebab(choice.replace('field:', ''))}`);
  const words = (b: Box): string => {
    if (!measure) return typeof b.value === 'string' ? t(`register-criticality-${kebab(b.value)}`) : '';
    if (typeof b.value !== 'number') return t('register-not-assessed');
    return t(WORDS[colourBy as keyof typeof WORDS], { count: b.value, gap: b.value });
  };
  const classAttr = (b: Box): string => {
    if (!measure) return typeof b.value === 'string' ? `crit-${b.value}` : 'unassessed';
    const c = classOf(typeof b.value === 'number' ? b.value : null, ranges);
    return c === null ? 'unassessed' : `class-${c.index}`;
  };
  /** The applications a box names; the rest are behind its number. */
  const CHIPS = 8;
</script>

{#snippet level(parent: string | null, depth: number)}
  {#each children(parent) as b (b.id)}
    {@const under = children(b.id)}
    <div class="box depth-{Math.min(depth, 2)}" class:group={under.length > 0} data-key={b.id}>
      <button type="button" class="head {classAttr(b)}" aria-label={`${b.name}: ${words(b)}`} onclick={() => ondrill?.(b.figure.drill_down)}>
        <strong>{b.name}</strong> <span class="value">{words(b)}</span>
      </button>
      {#if b.applications.length > 0}
        <ul class="apps" aria-label={t('register-landscape-applications', { name: b.name })}>
          {#each b.applications.slice(0, CHIPS) as a (a.id)}<li><button type="button" class="chip" data-id={a.id} onclick={() => onopen?.(a.id)}>{a.name}</button></li>{/each}
          {#if b.applications.length > CHIPS}<li class="rest">{t('register-and-more', { count: b.applications.length - CHIPS })}</li>{/if}
        </ul>
      {:else if under.length === 0}
        <p class="none">{t('register-landscape-no-applications')}</p>
      {/if}
      {#if under.length > 0}<div class="map inner">{@render level(b.id, depth + 1)}</div>{/if}
    </div>
  {/each}
{/snippet}

<section class="landscape by-{kebab(colourBy.replace('field:', ''))}" aria-labelledby="register-landscape-heading" data-widget="landscape-map">
  <WidgetHeader id="register-landscape-heading" title={t('register-landscape')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <ModelSelect options={models(every)} bind:value={model} />
      <label class="field">{t('register-colour-by')} <select name="colour" value={colourBy} onchange={(e) => (colourBy = e.currentTarget.value as (typeof CHOICES)[number])}>{#each CHOICES as c (c)}<option value={c}>{label(c)}</option>{/each}</select></label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if answer !== null && every.length === 0}
    <EmptyView message="register-landscape-empty" />
  {:else if answer !== null}
    <ul class="legend" aria-label={label(colourBy)}>
      {#if measure}
        {#each legend as c (c.index)}<li><span class="swatch class-{c.index}"></span>{c.from === c.to ? c.from : t('register-class', { from: c.from, to: c.to })}</li>{/each}
        {#if boxes.some((b) => typeof b.value !== 'number')}<li><span class="swatch unassessed"></span>{t('register-not-assessed')}</li>{/if}
      {:else}
        {#each CRITICALITIES as c (c)}<li><span class="swatch crit-{c}"></span>{t(`register-criticality-${kebab(c)}`)}</li>{/each}
      {/if}
    </ul>
    <div class="map">{@render level(null, 0)}</div>
  {/if}
</section>

<style>
  .landscape {
    --heat: var(--chart-1);
  }
  .by-it-component-count {
    --heat: var(--chart-4);
  }
  .by-maturity-gap {
    --heat: var(--chart-2);
  }
  .map {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 16rem), 1fr));
    gap: var(--space-14);
    align-items: stretch;
  }
  .box {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-md);
    background: var(--color-surface);
    overflow: hidden;
    min-inline-size: 0;
  }
  /* A capability that holds others takes the whole row, with its own under it. */
  .box.group {
    grid-column: 1 / -1;
    background: var(--color-background);
  }
  .inner {
    padding: var(--space-sm) var(--space-14) var(--space-14);
    gap: var(--space-sm);
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: 0 var(--space-sm);
    inline-size: 100%;
    border: 0;
    border-radius: 0;
    text-align: start;
    padding: var(--space-sm) var(--space-14);
  }
  .head:hover {
    filter: brightness(0.96);
  }
  .head:focus-visible {
    outline-offset: -3px;
  }
  .depth-0 > .head {
    font-size: 15px;
  }
  .value {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .apps {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04);
    list-style: none;
    padding: var(--space-sm) var(--space-14);
    margin: 0;
  }
  .chip {
    min-height: 26px;
    padding: 1px var(--space-sm);
    font-size: 13px;
    border: 1px solid var(--color-line-strong);
    background: var(--color-chip);
    border-radius: 999px;
  }
  .chip:hover {
    border-color: var(--color-accent);
  }
  .rest,
  .none {
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .none {
    margin: 0;
    padding: var(--space-sm) var(--space-14);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    list-style: none;
    padding: 0;
    margin: 0;
    font-size: 13px;
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  .swatch {
    inline-size: 22px;
    block-size: 14px;
    border-radius: 3px;
    border: 1px solid var(--color-border-control);
  }
  .class-0 { background: color-mix(in srgb, var(--heat) 8%, var(--color-surface)); color: var(--color-text); }
  .class-1 { background: color-mix(in srgb, var(--heat) 18%, var(--color-surface)); color: var(--color-text); }
  .class-2 { background: color-mix(in srgb, var(--heat) 30%, var(--color-surface)); color: var(--color-text); }
  .class-3 { background: color-mix(in srgb, var(--heat) 45%, var(--color-surface)); color: var(--color-text); }
  .class-4 { background: var(--heat); color: var(--color-on-accent); }
  .unassessed { background: repeating-linear-gradient(135deg, var(--color-surface) 0 6px, var(--color-chip) 6px 12px); color: var(--color-text); }
  .crit-none { background: var(--color-surface); box-shadow: inset 4px 0 0 var(--color-line-strong); color: var(--color-text); }
  .crit-low { background: var(--color-chip); box-shadow: inset 4px 0 0 var(--color-border-control); color: var(--color-text); }
  .crit-medium { background: var(--color-accent-soft); box-shadow: inset 4px 0 0 var(--color-accent); color: var(--color-text); }
  .crit-high { background: var(--color-waiting-soft); box-shadow: inset 4px 0 0 var(--color-waiting); color: var(--color-text); }
  .crit-mission_critical { background: var(--color-danger-soft); box-shadow: inset 4px 0 0 var(--color-danger); color: var(--color-text); }
</style>
