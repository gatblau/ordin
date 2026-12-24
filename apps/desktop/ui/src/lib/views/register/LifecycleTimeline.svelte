<script lang="ts">
  // Lifecycle timeline (SM-RG-2): each element's lifecycle phases on one time line, each phase drawn
  // from its start to the next phase's start and named in words.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { ElementOut, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { everything, kebab, outcome, position } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, request }: { handle: BackendHandle; tier: Tier; request?: SearchRequest } = $props();
  let items = $state<ElementOut[]>([]);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    void handle.call('register.search', { ...(request ?? everything(tier)), tier }).then((out) => {
      const got = outcome(out);
      items = (got.value?.items ?? []).filter((i) => (i.element.lifecycle ?? []).length > 0);
      error = got.error;
    });
  });

  const starts = $derived(items.flatMap((i) => (i.element.lifecycle ?? []).map((p) => p.start)).sort());
  const from = $derived(starts[0] ?? '2000-01-01');
  const to = $derived(starts.length > 0 ? `${Number((starts[starts.length - 1] ?? '2000').slice(0, 4)) + 1}-12-31` : '2001-01-01');
</script>

<section class="timeline" aria-labelledby="register-timeline-heading" data-widget="lifecycle-timeline">
  <WidgetHeader id="register-timeline-heading" title={t('register-timeline')} {tier} revision={items[0]?.revision ?? null} />
  <ErrorLine {error} />
  {#each items as item (item.element.id)}
    {@const phases = item.element.lifecycle ?? []}
    <div class="row">
      <span class="name">{item.element.name}</span>
      <div class="track">
        {#each phases as p, n (p.phase)}
          {@const left = position(p.start, from, to)}
          {@const right = n + 1 < phases.length ? position(phases[n + 1]?.start ?? to, from, to) : 1}
          <span class="phase phase-{p.phase}" style:left="{left * 100}%" style:width="{Math.max(0, right - left) * 100}%">{t(`register-phase-${kebab(p.phase)}`)}</span>
        {/each}
      </div>
    </div>
  {/each}
</section>

<style>
  .row {
    display: grid;
    grid-template-columns: 12rem 1fr;
    gap: var(--space-sm);
    align-items: center;
  }
  .track {
    position: relative;
    height: 1.6rem;
  }
  .phase {
    position: absolute;
    top: 0;
    bottom: 0;
    border: 1px solid var(--color-border);
    overflow: hidden;
    white-space: nowrap;
    font-size: 0.85em;
  }
</style>
