<script lang="ts">
  // Dependency map (SM-RG-5, SM-RG-14): from one element, what depends on it (upstream) on the left and
  // what it depends on (downstream) on the right, in columns by distance, joined by the links between
  // them. Each element carries its criticality in words; a single point of failure carries the mark and
  // the words "Single point of failure". Without an element the register starts from the one most others
  // depend on, and **Start from** chooses another. A truncated answer says "Showing the nearest 2,000".
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { CoreType, Element, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { elementsOf, kebab, kindWords, outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    /** Absent on the map's own screen, which offers **Start from**. */
    id?: string;
    name?: string;
    onopen?: (id: string) => void;
  }
  let { handle, tier, id, name, onopen }: Props = $props();
  let steps = $state(6);
  let from = $state('');
  let choices = $state<Element[]>([]);
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);
  const asked = $derived(id ?? (from === '' ? undefined : from));
  $effect(() => {
    let current = true;
    void handle.call('register.report', { tier, key: 'dependency_impact', params: { ...(asked !== undefined ? { id: asked } : {}), steps } }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });
  $effect(() => {
    if (id !== undefined) return;
    void elementsOf(handle, tier, ['application', 'it_component', 'interface']).then((got) => (choices = got.items));
  });

  interface Row { id: string; name: string; core_type?: CoreType; distance: number; criticality: string; single_point_of_failure: boolean }
  const value = <T,>(key: string): T | undefined => answer?.figures.find((f) => f.key === key)?.value as T | undefined;
  const side = (key: string): Row[] => value<{ rows?: Row[] }>(key)?.rows ?? [];
  const start = $derived(value<Row | null>('start') ?? null);
  const title = $derived(name ?? start?.name ?? '');
  const empty = $derived(answer !== null && side('upstream').length === 0 && side('downstream').length === 0);

  const WIDTH = 220;
  const HEIGHT = 58;
  const ACROSS = 80;
  const DOWN = 14;
  const TOP = 30;
  interface Node { row: Row; column: number; x: number; y: number }
  /** Columns by signed distance, each centred on the tallest. */
  const drawing = $derived.by(() => {
    const centre: Row = { id: start?.id ?? asked ?? '', name: title, core_type: start?.core_type, distance: 0, criticality: start?.criticality ?? 'none', single_point_of_failure: start?.single_point_of_failure ?? false };
    const seen = new Set([centre.id]);
    const columns = new Map<number, Row[]>([[0, [centre]]]);
    for (const [key, sign] of [['downstream', 1], ['upstream', -1]] as const) {
      for (const r of side(key)) {
        // An element on both sides, as in a circle of dependencies, is drawn once.
        if (seen.has(r.id)) continue;
        seen.add(r.id);
        const at = sign * r.distance;
        columns.set(at, [...(columns.get(at) ?? []), r]);
      }
    }
    const order = [...columns.keys()].sort((a, b) => a - b);
    const tallest = Math.max(...[...columns.values()].map((c) => c.length));
    const height = tallest * (HEIGHT + DOWN) - DOWN;
    const nodes = new Map<string, Node>();
    order.forEach((column, i) => {
      const rows = columns.get(column) ?? [];
      const offset = (height - (rows.length * (HEIGHT + DOWN) - DOWN)) / 2;
      rows.forEach((row, n) => nodes.set(row.id, { row, column, x: i * (WIDTH + ACROSS), y: TOP + offset + n * (HEIGHT + DOWN) }));
    });
    return { nodes, order, width: order.length * (WIDTH + ACROSS) - ACROSS, height: height + TOP };
  });
  interface Link { from: string; to: string; kind: string }
  const links = $derived((value<{ links?: Link[] }>('links')?.links ?? []).flatMap((l) => {
    const a = drawing.nodes.get(l.from);
    const b = drawing.nodes.get(l.to);
    if (a === undefined || b === undefined) return [];
    const [y1, y2] = [a.y + HEIGHT / 2, b.y + HEIGHT / 2];
    // Forwards from the right edge to the next left edge; a link within a column, or backwards, loops round.
    const path = b.x > a.x
      ? `M${a.x + WIDTH},${y1} C${a.x + WIDTH + ACROSS / 2},${y1} ${b.x - ACROSS / 2},${y2} ${b.x - 2},${y2}`
      : `M${a.x + WIDTH},${y1} C${a.x + WIDTH + ACROSS / 2},${y1} ${b.x + WIDTH + ACROSS / 2},${y2} ${b.x + WIDTH + 2},${y2}`;
    return [{ ...l, path, words: `${a.row.name} → ${b.row.name}: ${kindWords([l.kind])}` }];
  }));
  const sideNodes = (sign: number): Node[] => [...drawing.nodes.values()].filter((n) => Math.sign(n.column) === sign);
  const marker = $props.id();
</script>

{#snippet node(n: Node)}
  <button type="button" class="node crit-{n.row.criticality}" class:spof={n.row.single_point_of_failure} class:start={n.column === 0} onclick={() => onopen?.(n.row.id)}>
    <strong>{n.row.name}</strong>
    <span>{#if n.row.core_type}{t(`register-type-${kebab(n.row.core_type)}`)}{' · '}{/if}{t(`register-criticality-${kebab(n.row.criticality)}`)}</span>
    {#if n.row.single_point_of_failure}<span class="spof-mark">⚠ {t('register-spof')}</span>{/if}
  </button>
{/snippet}

<section class="dependency-map" aria-labelledby="register-dependencies-heading" data-widget="dependency-map">
  <WidgetHeader id="register-dependencies-heading" title={title === '' ? t('register-dependency-map') : t('register-dependencies', { name: title })} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      {#if id === undefined && choices.length > 0}
        <label class="field">{t('register-start-from')} <select name="start" value={from !== '' ? from : (start?.id ?? '')} onchange={(e) => (from = e.currentTarget.value)}>{#each choices as c (c.id)}<option value={c.id}>{c.name}</option>{/each}</select></label>
      {/if}
      <label class="field">{t('register-steps')} <select name="steps" bind:value={steps}>{#each [1, 2, 3, 4, 5, 6] as s (s)}<option value={s}>{s}</option>{/each}</select></label>
      {#if answer?.truncated}<span class="truncated">{t('register-nearest')}</span>{/if}
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if empty}
    <EmptyView message={start === null ? 'register-dependencies-empty' : 'register-dependencies-none'} how="register-dependencies-how" />
  {:else if answer !== null}
    <p class="hint">{t('register-dependencies-read')}</p>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (the drawing scrolls, so the keyboard must reach it) -->
    <div class="scroll" role="region" aria-label={t('register-dependency-map')} tabindex="0">
      <div class="drawing" style:width="{drawing.width}px" style:height="{drawing.height}px">
        <svg width={drawing.width} height={drawing.height} aria-hidden="true">
          <defs><marker id="arrow-{marker}" viewBox="0 0 8 8" refX="7" refY="4" markerWidth="8" markerHeight="8" markerUnits="userSpaceOnUse" orient="auto-start-reverse"><path d="M0,0 L8,4 L0,8 z" /></marker></defs>
          {#each links as l (l.from + l.to + l.kind)}<path class="link-line" d={l.path} marker-end="url(#arrow-{marker})" data-from={l.from} data-to={l.to}><title>{l.words}</title></path>{/each}
        </svg>
        {#each drawing.order as column, i (column)}
          <span class="column-name" style:left="{i * (WIDTH + ACROSS)}px" style:width="{WIDTH}px">{column === 0 ? '' : `${t(column < 0 ? 'register-upstream' : 'register-downstream')} · ${t('register-distance', { distance: Math.abs(column) })}`}</span>
        {/each}
        {#each [['upstream', -1], ['start', 0], ['downstream', 1]] as const as [key, sign] (key)}
          <ul data-side={key} aria-label={key === 'start' ? title : t(`register-${key}`)}>
            {#each sideNodes(sign) as n (n.row.id)}<li data-id={n.row.id} data-distance={n.row.distance} style:left="{n.x}px" style:top="{n.y}px" style:width="{WIDTH}px" style:height="{HEIGHT}px">{@render node(n)}</li>{/each}
          </ul>
        {/each}
      </div>
    </div>
    <details>
      <summary>{t('register-dependencies-links', { count: links.length })}</summary>
      <ul class="in-words">{#each links as l (l.from + l.to + l.kind)}<li>{l.words}</li>{/each}</ul>
    </details>
  {/if}
</section>

<style>
  .hint {
    margin: 0;
    font-size: 14px;
    color: var(--color-text-muted);
  }
  .scroll {
    overflow: auto;
    max-block-size: max(24rem, calc(100dvh - 20rem));
    padding: var(--space-14);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
    background: var(--color-background);
  }
  .drawing {
    position: relative;
    margin-inline: auto;
  }
  .drawing svg {
    position: absolute;
    inset: 0;
    overflow: visible;
  }
  .link-line {
    fill: none;
    stroke: var(--color-border-control);
    stroke-width: 1.5px;
  }
  marker path {
    fill: var(--color-border-control);
  }
  .column-name {
    position: absolute;
    inset-block-start: 0;
    font-size: 12px;
    color: var(--color-text-muted);
  }
  .drawing ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .drawing li {
    position: absolute;
  }
  .node {
    inline-size: 100%;
    block-size: 100%;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 0;
    padding: 2px var(--space-14);
    text-align: start;
    font-size: 11.5px;
    line-height: 1.3;
    border-color: var(--color-line-strong);
    border-inline-start: 4px solid var(--color-line-strong);
    overflow: hidden;
  }
  .node > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .node strong {
    font-size: 13.5px;
  }
  .node.start {
    outline: 3px solid var(--color-accent);
    outline-offset: 1px;
  }
  .crit-medium { background: var(--color-accent-soft); border-inline-start-color: var(--color-accent); }
  .crit-high { background: var(--color-waiting-soft); border-inline-start-color: var(--color-waiting); }
  .crit-mission_critical { background: var(--color-danger-soft); border-inline-start-color: var(--color-danger); }
  .spof {
    border: 2px dashed var(--color-danger);
  }
  .spof-mark {
    font-weight: 600;
    color: var(--color-danger);
  }
  .in-words {
    font-size: 14px;
  }
</style>
