<script lang="ts">
  // Technology radar (SM-RG-5, SM-RG-14): four sectors, each with the rings Adopt, Trial, Assess and Hold
  // from the centre, all named on the chart. Each component is a numbered mark in its sector's colour,
  // named in the legend; one no application uses yet is drawn hollow and says so. **Family** narrows the
  // radar to the components one technical stack groups, so each family has a radar of its own. With a
  // second date every mark also carries the word of its movement.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { QUADRANTS, RING_EDGES, RINGS, kebab, outcome, radarPoint } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props { handle: BackendHandle; tier: Tier; asOf?: string; compareWith?: string; onopen?: (id: string) => void }
  let { handle, tier, asOf = '', compareWith = '', onopen }: Props = $props();
  // svelte-ignore state_referenced_locally
  let as_of = $state(asOf !== '' ? asOf : new Date().toISOString().slice(0, 10));
  // svelte-ignore state_referenced_locally
  let compare_to = $state(compareWith);
  let family = $state('');
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    let current = true;
    const params: Record<string, string> = {};
    if (as_of !== '') params.as_of = as_of;
    if (compare_to !== '') params.compare_to = compare_to;
    if (family !== '') params.family = family;
    void handle.call('register.report', { tier, key: 'radar', params }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });

  interface Mark { n: number; id: string; name: string; quadrant: number; ring: number; movement: string | null; inUse: boolean }
  const marks = $derived.by<Mark[]>(() => {
    const all: Omit<Mark, 'n'>[] = [];
    for (const f of answer?.figures ?? []) {
      if (f.key === 'ring_none' || f.key === 'families') continue;
      const [quadrant, ring] = f.key.split('.');
      const q = QUADRANTS.indexOf(quadrant as (typeof QUADRANTS)[number]);
      const r = RINGS.indexOf(ring as (typeof RINGS)[number]);
      for (const row of (f.value as { id: string; name: string; movement?: string; in_use?: boolean }[]) ?? []) {
        all.push({ id: row.id, name: row.name, quadrant: q, ring: r, movement: row.movement ?? null, inUse: row.in_use !== false });
      }
    }
    // Numbered as the legend reads: sector by sector, from the centre outwards, those with no sector last.
    const sector = (m: { quadrant: number }): number => (m.quadrant < 0 ? QUADRANTS.length : m.quadrant);
    return all.sort((a, b) => sector(a) - sector(b) || a.ring - b.ring).map((m, i) => ({ ...m, n: i + 1 }));
  });
  const none = $derived(Number(answer?.figures.find((f) => f.key === 'ring_none')?.value ?? 0));
  const families = $derived((answer?.figures.find((f) => f.key === 'families')?.value ?? []) as { id: string; name: string; count: number }[]);
  const SIZE = 420;
  const edge = (r: number): number => (SIZE / 2) * (RING_EDGES[r] ?? 1);
  const place = (m: Mark) => {
    const same = marks.filter((o) => o.quadrant === m.quadrant && o.ring === m.ring);
    return radarPoint(m.quadrant, m.ring, same.indexOf(m), same.length, SIZE);
  };
  /** Each sector's name sits in the corner outside its quarter: the first is top right, then anticlockwise. */
  const CORNERS: readonly [x: number, y: number, anchor: 'start' | 'end'][] = [[SIZE + 20, 14, 'end'], [-20, 14, 'start'], [-20, SIZE - 4, 'start'], [SIZE + 20, SIZE - 4, 'end']];
  /** A component can have a ring and no quadrant: it has no place on the chart, and the legend says so. */
  const quadrantWords = (m: Mark): string => {
    const quadrant = QUADRANTS[m.quadrant];
    return quadrant === undefined ? t('register-quadrant-none') : t(`register-quadrant-${kebab(quadrant)}`);
  };
  const ringWords = (r: number): string => t(`register-ring-${kebab(RINGS[r] ?? '')}`);
  const markWords = (m: Mark): string =>
    [`${m.n} ${m.name}`, quadrantWords(m), ringWords(m.ring), ...(m.inUse ? [] : [t('register-radar-not-in-use')]), ...(m.movement !== null ? [t(`register-move-${kebab(m.movement)}`)] : [])].join(', ');
  const sectors = $derived([...QUADRANTS.map((q, i) => ({ q: i, title: t(`register-quadrant-${kebab(q)}`) })), { q: -1, title: t('register-quadrant-none') }]
    .map((s) => ({ ...s, marks: marks.filter((m) => m.quadrant === s.q) })).filter((s) => s.marks.length > 0));
  function keyed(event: KeyboardEvent, id: string): void {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    onopen?.(id);
  }
</script>

<section class="radar" aria-labelledby="register-radar-heading" data-widget="technology-radar">
  <WidgetHeader id="register-radar-heading" title={t('register-radar')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label class="field">{t('register-family')} <select name="family" value={family} onchange={(e) => (family = e.currentTarget.value)}><option value="">{t('register-family-all')}</option>{#each families as f (f.id)}<option value={f.id}>{f.name} ({f.count})</option>{/each}</select></label>
      <label class="field">{t('register-as-of')} <input type="date" name="as_of" bind:value={as_of} /></label>
      <label class="field">{t('register-compare-with')} <input type="date" name="compare_to" bind:value={compare_to} /></label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if answer !== null && marks.length === 0}
    <EmptyView message="register-radar-empty" />
  {:else}
    <div class="body">
      <svg viewBox="-24 0 {SIZE + 48} {SIZE}" class="chart" role="group" aria-label={t('register-radar')}>
        {#each [...RINGS.keys()].reverse() as r (r)}
          <circle cx={SIZE / 2} cy={SIZE / 2} r={edge(r)} class="ring ring-{r}" />
        {/each}
        <line x1="0" y1={SIZE / 2} x2={SIZE} y2={SIZE / 2} class="axis" />
        <line x1={SIZE / 2} y1="0" x2={SIZE / 2} y2={SIZE} class="axis" />
        {#each RINGS as ring, r (ring)}
          <text x={SIZE / 2} y={SIZE / 2 - edge(r) + 13} text-anchor="middle" class="ring-name">{ringWords(r)}</text>
        {/each}
        {#each QUADRANTS as q, i (q)}
          {@const at = CORNERS[i] ?? [0, 0, 'start']}
          <text x={at[0]} y={at[1]} text-anchor={at[2]} class="sector sector-{i}" data-quadrant={q}>{t(`register-quadrant-${kebab(q)}`)}</text>
        {/each}
        {#each marks.filter((m) => m.quadrant >= 0) as m (m.id)}
          {@const p = place(m)}
          <g class="mark sector-{m.quadrant}" class:hollow={!m.inUse} role="button" tabindex="0" data-id={m.id} aria-label={markWords(m)} onclick={() => onopen?.(m.id)} onkeydown={(e) => keyed(e, m.id)}>
            <title>{m.name}</title>
            <circle cx={p.x} cy={p.y} r="11" />
            <text x={p.x} y={p.y} dy="0.35em" text-anchor="middle">{m.n}</text>
          </g>
        {/each}
      </svg>
      <div class="legend">
        {#each sectors as s (s.q)}
          <div class="sector-list sector-{s.q}">
            <h4>{s.title}</h4>
            <ol>
              {#each s.marks as m (m.id)}
                <li data-id={m.id} data-quadrant={QUADRANTS[m.quadrant]} data-ring={RINGS[m.ring]}>
                  <button type="button" class="link" onclick={() => onopen?.(m.id)}>{m.n}. {m.name}</button> · {ringWords(m.ring)}{#if !m.inUse}{' · '}<span class="not-in-use">{t('register-radar-not-in-use')}</span>{/if}{#if m.movement !== null}{' · '}<span class="movement">{t(`register-move-${kebab(m.movement)}`)}</span>{/if}
                </li>
              {/each}
            </ol>
          </div>
        {/each}
      </div>
    </div>
  {/if}
  {#if answer !== null}
    <p class="note" data-testid="radar-none">{t('register-radar-none', { count: none })}</p>
    {#if families.length === 0}<p class="note" data-testid="radar-no-family">{t('register-family-hint')}</p>{/if}
  {/if}
</section>

<style>
  .body {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr));
    gap: var(--space-md) var(--space-32);
    align-items: start;
  }
  .chart {
    inline-size: 100%;
    block-size: auto;
    max-inline-size: 44rem;
  }
  .sector-0 { --tone: var(--chart-1); }
  .sector-1 { --tone: var(--chart-3); }
  .sector-2 { --tone: var(--chart-4); }
  .sector-3 { --tone: var(--chart-2); }
  .ring {
    stroke: var(--color-border-control);
  }
  .ring-0 { fill: color-mix(in srgb, var(--chart-3) 20%, var(--color-surface)); }
  .ring-1 { fill: color-mix(in srgb, var(--chart-3) 11%, var(--color-surface)); }
  .ring-2 { fill: color-mix(in srgb, var(--chart-5) 8%, var(--color-surface)); }
  .ring-3 { fill: color-mix(in srgb, var(--chart-6) 7%, var(--color-surface)); }
  .axis {
    stroke: var(--color-border-control);
  }
  .ring-name {
    font-size: 11px;
    fill: var(--color-text-secondary);
    paint-order: stroke;
    stroke: var(--color-surface);
    stroke-width: 4px;
  }
  .sector {
    font-size: 12.5px;
    font-weight: 600;
    fill: var(--tone);
  }
  .mark {
    cursor: pointer;
  }
  .mark circle {
    fill: var(--tone);
    stroke: var(--color-surface);
    stroke-width: 1.5px;
  }
  .mark text {
    font-size: 11px;
    font-weight: 600;
    fill: var(--color-on-accent);
  }
  .mark.hollow circle {
    fill: var(--color-surface);
    stroke: var(--tone);
    stroke-width: 2px;
    stroke-dasharray: 4 2;
  }
  .mark.hollow text {
    fill: var(--color-text);
  }
  .mark:focus-visible {
    outline: 2px solid var(--color-focus);
  }
  .legend {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 17rem), 1fr));
    gap: var(--space-md);
  }
  h4 {
    margin: 0 0 var(--space-04);
    padding-block-end: 2px;
    border-block-end: 2px solid var(--tone, var(--color-line-strong));
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: 14px;
    line-height: 1.7;
  }
  .note {
    margin: 0;
    font-size: 14px;
    color: var(--color-text-muted);
  }
</style>
