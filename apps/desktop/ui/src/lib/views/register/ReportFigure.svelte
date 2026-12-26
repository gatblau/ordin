<script lang="ts">
  // Report figure (SM-RG-2): one report's figures; pressing a figure opens the element list behind it
  // (the figure's own drill-down request). The inventory is drawn as three groups of cards, one card per
  // kind of element in use, with its count, its share of the largest kind and its archived ones; the kinds
  // with none are named in one line (SM-RG-12).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { CoreType, Figure, ReportAnswer, ReportKey, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { kebab, outcome, TYPE_GROUPS } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    report?: ReportKey;
    params?: Record<string, unknown>;
    ondrill?: (request: SearchRequest) => void;
  }
  let { handle, tier, report = 'inventory', params = {}, ondrill }: Props = $props();
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    void handle.call('register.report', { tier, key: report, params }).then((out) => {
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
  });
  const typeWords = (type: CoreType): string => t(`register-type-${kebab(type)}`);
  const numberOf = (f: Figure | undefined): number => (typeof f?.value === 'number' ? f.value : 0);
  const at = (type: CoreType, status: string): Figure | undefined => answer?.figures.find((f) => f.key === `${type}.${status}`);
  const groups = $derived(TYPE_GROUPS.map((g) => ({
    id: g.id,
    cards: g.types
      .map((type) => ({ type, active: at(type, 'active'), archived: at(type, 'archived') }))
      .filter((c) => numberOf(c.active) + numberOf(c.archived) > 0),
  })).filter((g) => g.cards.length > 0));
  const unused = $derived(TYPE_GROUPS.flatMap((g) => g.types).filter((type) => numberOf(at(type, 'active')) + numberOf(at(type, 'archived')) === 0));
  const largest = $derived(Math.max(1, ...groups.flatMap((g) => g.cards.map((c) => numberOf(c.active)))));
  const shown = (value: unknown): string => (typeof value === 'number' ? String(value) : typeof value === 'object' && value !== null && 'count' in value ? String((value as { count: unknown }).count) : '');
</script>

<section class="report-figure" aria-labelledby="register-report-heading" data-widget="report-figure">
  <WidgetHeader id="register-report-heading" title={t(`register-report-${kebab(report)}`)} {tier} revision={answer?.revision ?? null} />
  <ErrorLine {error} />
  {#if report === 'inventory'}
    {#if answer !== null && groups.length === 0}
      <EmptyView message="register-inventory-empty" />
    {/if}
    {#each groups as g (g.id)}
      <div class="group group-{g.id}" data-group={g.id}>
        <h4>{t(`register-group-${g.id}`)}</h4>
        <ul class="cards">
          {#each g.cards as c (c.type)}
            <li class="card">
              <button type="button" class="figure" data-key="{c.type}.active" aria-label={t('register-figure-count', { count: numberOf(c.active), label: typeWords(c.type) })} onclick={() => c.active && ondrill?.(c.active.drill_down)}>
                <span class="number">{numberOf(c.active)}</span>
                <span class="label">{typeWords(c.type)}</span>
                <span class="share" aria-hidden="true"><span style:inline-size="{(numberOf(c.active) / largest) * 100}%"></span></span>
              </button>
              {#if numberOf(c.archived) > 0}<button type="button" class="link archived" data-key="{c.type}.archived" onclick={() => c.archived && ondrill?.(c.archived.drill_down)}>{t('register-archived-count', { count: numberOf(c.archived) })}</button>{/if}
            </li>
          {/each}
        </ul>
      </div>
    {/each}
    {#if answer !== null && groups.length > 0 && unused.length > 0}
      <p class="unused" data-testid="inventory-unused">{t('register-inventory-unused', { types: unused.map(typeWords).join(', ') })}</p>
    {/if}
  {:else}
    <ul class="cards">
      {#each answer?.figures ?? [] as f (f.key)}
        <li class="card">
          <button type="button" class="figure" data-key={f.key} aria-label={t('register-figure-open', { label: f.label })} onclick={() => ondrill?.(f.drill_down)}>
            <span class="number">{shown(f.value)}</span> <span class="label">{f.label}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .group {
    --tone: var(--chart-1);
  }
  .group-applications {
    --tone: var(--chart-3);
  }
  .group-technology {
    --tone: var(--chart-4);
  }
  h4 {
    margin: var(--space-sm) 0;
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  h4::before {
    content: '';
    inline-size: 10px;
    block-size: 10px;
    border-radius: 3px;
    background: var(--tone);
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 13rem), 1fr));
    gap: var(--space-sm);
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .figure {
    display: grid;
    gap: 2px;
    inline-size: 100%;
    text-align: start;
    padding: var(--space-14);
    border-color: var(--color-line-strong);
    border-inline-start: 4px solid var(--tone, var(--chart-1));
  }
  .figure:hover {
    background: color-mix(in srgb, var(--tone, var(--chart-1)) 8%, var(--color-surface));
  }
  .number {
    font-size: 28px;
    line-height: 1.1;
    font-weight: 700;
  }
  .label {
    font-size: 14px;
    color: var(--color-text-secondary);
  }
  .share {
    margin-block-start: var(--space-06);
    block-size: 6px;
    border-radius: 3px;
    background: var(--color-chip);
    overflow: hidden;
  }
  .share > span {
    display: block;
    block-size: 100%;
    border-radius: 3px;
    background: var(--tone, var(--chart-1));
  }
  .archived {
    align-self: start;
    font-size: 13px;
  }
  .unused {
    margin: 0;
    font-size: 14px;
    color: var(--color-text-muted);
  }
</style>
