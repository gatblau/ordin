<script lang="ts">
  // Technology radar (SM-RG-5): four sectors, one per quadrant, each with the four rings from the centre
  // (Adopt, Trial, Assess, Hold). Each IT component is a numbered mark named in the legend beside it; with
  // a second date each also carries its movement in words, never colour alone. Components with no ring
  // are counted under the radar and not drawn.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  // spec: ordin-desktop/components/ScreensModule#SM-RG-7
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { QUADRANTS, RINGS, kebab, outcome, radarPoint } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, asOf = '', compareWith = '' }: { handle: BackendHandle; tier: Tier; asOf?: string; compareWith?: string } = $props();
  // svelte-ignore state_referenced_locally
  let as_of = $state(asOf);
  // svelte-ignore state_referenced_locally
  let compare_to = $state(compareWith);
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    const params: Record<string, string> = {};
    if (as_of !== '') params.as_of = as_of;
    if (compare_to !== '') params.compare_to = compare_to;
    void handle.call('register.report', { tier, key: 'radar', params }).then((out) => {
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
  });

  interface Mark { n: number; id: string; name: string; quadrant: number; ring: number; movement: string | null }
  const marks = $derived.by<Mark[]>(() => {
    const out: Mark[] = [];
    for (const f of answer?.figures ?? []) {
      if (f.key === 'ring_none') continue;
      const [quadrant, ring] = f.key.split('.');
      const q = QUADRANTS.indexOf(quadrant as (typeof QUADRANTS)[number]);
      const r = RINGS.indexOf(ring as (typeof RINGS)[number]);
      for (const row of (f.value as { id: string; name: string; movement?: string }[]) ?? []) {
        out.push({ n: out.length + 1, id: row.id, name: row.name, quadrant: q, ring: r, movement: row.movement ?? null });
      }
    }
    return out;
  });
  const none = $derived(Number(answer?.figures.find((f) => f.key === 'ring_none')?.value ?? 0));
  const SIZE = 360;
  const place = (m: Mark) => {
    const same = marks.filter((o) => o.quadrant === m.quadrant && o.ring === m.ring);
    return radarPoint(m.quadrant, m.ring, same.indexOf(m), same.length, SIZE);
  };
  /** A component can have a ring and no quadrant: it has no place on the chart, and the legend says so. */
  const quadrantWords = (m: Mark): string => {
    const quadrant = QUADRANTS[m.quadrant];
    return quadrant === undefined ? t('register-quadrant-none') : t(`register-quadrant-${kebab(quadrant)}`);
  };
  const markWords = (m: Mark): string =>
    `${m.n} ${m.name}, ${quadrantWords(m)}, ${t(`register-ring-${kebab(RINGS[m.ring] ?? '')}`)}${m.movement !== null ? `, ${t(`register-move-${kebab(m.movement)}`)}` : ''}`;
</script>

<section class="radar" aria-labelledby="register-radar-heading" data-widget="technology-radar">
  <WidgetHeader id="register-radar-heading" title={t('register-radar')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label>{t('register-as-of')} <input type="date" bind:value={as_of} /></label>
      <label>{t('register-compare-with')} <input type="date" bind:value={compare_to} /></label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  <div class="body">
    <svg viewBox="0 0 {SIZE} {SIZE}" width={SIZE} height={SIZE} role="img" aria-label={t('register-radar')}>
      {#each RINGS as ring, r (ring)}
        <circle cx={SIZE / 2} cy={SIZE / 2} r={(SIZE / 2 / RINGS.length) * (r + 1)} class="ring"><title>{t(`register-ring-${kebab(ring)}`)}</title></circle>
      {/each}
      <line x1="0" y1={SIZE / 2} x2={SIZE} y2={SIZE / 2} class="axis" />
      <line x1={SIZE / 2} y1="0" x2={SIZE / 2} y2={SIZE} class="axis" />
      {#each marks.filter((m) => m.quadrant >= 0) as m (m.id)}
        {@const p = place(m)}
        <g class="mark" data-id={m.id} aria-label={markWords(m)}>
          <circle cx={p.x} cy={p.y} r="9" />
          <text x={p.x} y={p.y + 4} text-anchor="middle">{m.n}</text>
        </g>
      {/each}
    </svg>
    <ol class="legend">
      {#each marks as m (m.id)}
        <li data-id={m.id} data-quadrant={QUADRANTS[m.quadrant]} data-ring={RINGS[m.ring]}>{m.n}. {m.name} · {quadrantWords(m)} · {t(`register-ring-${kebab(RINGS[m.ring] ?? '')}`)}{#if m.movement !== null} · <span class="movement">{t(`register-move-${kebab(m.movement)}`)}</span>{/if}</li>
      {/each}
    </ol>
  </div>
  <p class="none" data-testid="radar-none">{t('register-radar-none', { count: none })}</p>
</section>

<style>
  .body {
    display: flex;
    gap: var(--space-md);
    flex-wrap: wrap;
  }
  .ring {
    fill: none;
    stroke: var(--color-line);
  }
  .axis {
    stroke: var(--color-line);
  }
  .mark circle {
    fill: var(--color-chip);
    stroke: var(--color-line-strong);
  }
  .mark text {
    font-size: 10px;
  }
  .legend {
    list-style: none;
    padding: 0;
  }
</style>
