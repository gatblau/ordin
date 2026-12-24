<script lang="ts">
  // Report figure (SM-RG-2): one report's figures; pressing a figure opens the element list behind it
  // (the figure's own drill-down request).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { ReportAnswer, ReportKey, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { kebab, outcome } from './register-model';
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
  const shown = (value: unknown): string => (typeof value === 'number' ? String(value) : typeof value === 'object' && value !== null && 'count' in value ? String((value as { count: unknown }).count) : '');
</script>

<section class="report-figure" aria-labelledby="register-report-heading" data-widget="report-figure">
  <WidgetHeader id="register-report-heading" title={t(`register-report-${kebab(report)}`)} {tier} revision={answer?.revision ?? null} />
  <ErrorLine {error} />
  <ul class="figures">
    {#each answer?.figures ?? [] as f (f.key)}
      <li>
        <button type="button" class="figure" data-key={f.key} aria-label={t('register-figure-open', { label: f.label })} onclick={() => ondrill?.(f.drill_down)}>
          <span class="number">{shown(f.value)}</span> <span class="label">{f.label}</span>
        </button>
      </li>
    {/each}
  </ul>
</section>

<style>
  .figures {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    list-style: none;
    padding: 0;
  }
  .number {
    font-size: 1.4em;
    font-weight: 600;
  }
</style>
