<script lang="ts">
  // Relation graph (SM-RG-2): the links around one element, 1–3 steps, filtered by kind. The nodes sit
  // on a circle around the element; every link is also listed in words, so the drawing is not the only
  // way to read it (11 §10).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { NeighboursAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, id, name }: { handle: BackendHandle; tier: Tier; id: string; name: string } = $props();
  const KINDS = ['supports', 'uses', 'provided_by', 'consumed_by', 'owns', 'changes', 'contributes_to', 'replaces',
    'depends_on', 'provides', 'groups', 'accesses', 'creates', 'carries'];

  let depth = $state(1);
  let kind = $state('');
  let answer = $state<NeighboursAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    const ask = { tier, id, kinds: kind === '' ? [] : [kind], direction: 'both' as const, depth };
    void handle.call('register.neighbours', ask).then((out) => {
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
  });

  const SIZE = 320;
  const names = $derived(new Map((answer?.elements ?? []).map((e) => [e.element.id, e.element.name])));
  const nodes = $derived((answer?.elements ?? []).map((e, n, all) => {
    const angle = (2 * Math.PI * n) / Math.max(1, all.length);
    return { id: e.element.id, name: e.element.name, x: SIZE / 2 + 120 * Math.cos(angle), y: SIZE / 2 + 120 * Math.sin(angle) };
  }));
  const at = (nodeId: string): { x: number; y: number } => nodes.find((n) => n.id === nodeId) ?? { x: SIZE / 2, y: SIZE / 2 };
  const label = (nodeId: string): string => (nodeId === id ? name : (names.get(nodeId) ?? nodeId));
</script>

<section class="relation-graph" aria-labelledby="register-graph-heading" data-widget="relation-graph">
  <WidgetHeader id="register-graph-heading" title={t('register-graph', { name })} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label>{t('register-hops')} <select bind:value={depth}>{#each [1, 2, 3] as d (d)}<option value={d}>{d}</option>{/each}</select></label>
      <label>{t('register-kind')} <select bind:value={kind}><option value="">{t('register-kind-all')}</option>{#each KINDS as k (k)}<option value={k}>{k}</option>{/each}</select></label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if answer}
    <svg viewBox="0 0 {SIZE} {SIZE}" width={SIZE} height={SIZE} role="img" aria-label={t('register-graph', { name })}>
      {#each answer.relations as r (r.relation.id)}
        <line x1={at(r.relation.from).x} y1={at(r.relation.from).y} x2={at(r.relation.to).x} y2={at(r.relation.to).y} class="edge" />
      {/each}
      <circle cx={SIZE / 2} cy={SIZE / 2} r="8" class="centre" />
      {#each nodes as n (n.id)}<circle cx={n.x} cy={n.y} r="6" class="node"><title>{n.name}</title></circle>{/each}
    </svg>
    <ul class="links">
      {#each answer.relations as r (r.relation.id)}<li>{label(r.relation.from)} — {r.relation.kind} → {label(r.relation.to)}</li>{/each}
    </ul>
  {/if}
</section>

<style>
  .edge {
    stroke: var(--color-border-strong, currentColor);
  }
  .centre {
    fill: var(--color-accent, currentColor);
  }
  .node {
    fill: var(--color-surface-strong, currentColor);
  }
</style>
