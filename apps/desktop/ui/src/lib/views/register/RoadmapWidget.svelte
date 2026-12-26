<script lang="ts">
  // Roadmap (SM-RG-5, SM-RG-12): time runs left to right over a chosen range under a month axis, with a
  // line at today. One lane per objective holds its initiatives, each a frame with its bar at the top and,
  // folded or not, the elements it changes, each phase drawn from its start to the next one's, and an arrow
  // from the old element's phase out to the new one's phase in. An arrow between two bars, and words in the
  // frame, say which initiative waits for which (SM-RG-25). Names stand in a column of their own. With a
  // **Target** chosen only its initiatives are drawn, and a line marks its date and the date of each stage of it.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-5
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  // spec: ordin-desktop/components/ScreensModule#SM-RG-19
  // spec: ordin-desktop/components/ScreensModule#SM-RG-25
  import { tick } from 'svelte';

  import type { BackendHandle } from '../../backend/backend';
  import { i18n, t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { CoreType, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { dateWords, type Entry, isTarget, planningOf } from './planning-model';
  import PlanningMenu from './PlanningMenu.svelte';
  import { roadmapSections } from './register-document';
  import { kebab, months, outcome, PHASES, position, yearsFrom } from './register-model';
  import RelationForm from './RelationForm.svelte';
  import { type Changed, type Initiative, initiativesOf, phasesIn, replacementWords, roadmapLayout, ROWS } from './roadmap-picture';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    today?: Date;
    onopen?: (id: string) => void;
    onedit?: (id: string) => void;
    /** A relation was added, so everything drawn is to be read again. */
    onchanged?: () => void;
  }
  let { handle, tier, today = new Date(), onopen, onedit, onchanged }: Props = $props();
  // svelte-ignore state_referenced_locally
  const range = yearsFrom(today);
  let from = $state(range.from);
  let to = $state(range.to);
  let shown = $state('');
  let target = $state('');
  let targets = $state<{ id: string; name: string }[]>([]);
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  // The roadmap is drawn without its targets when they cannot be read, as from an older team server.
  $effect(() => {
    void planningOf(handle, tier, 'target').then((got) => {
      targets = got.items.map((x) => x.record).filter(isTarget).filter((x) => x.status === 'active').map((x) => ({ id: x.id, name: x.name })).sort((a, b) => a.name.localeCompare(b.name));
      if (!targets.some((x) => x.id === target)) target = '';
    });
  });
  $effect(() => {
    let current = true;
    const params: Record<string, unknown> = { from, to, ...(target === '' ? {} : { target }) };
    void handle.call('register.report', { tier, key: 'roadmap', params }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });

  const lanes = $derived((answer?.figures ?? []).filter((f) => f.key !== 'undated' && f.key !== 'target'));
  const visible = $derived(shown === '' ? lanes : lanes.filter((l) => l.key === shown));
  /** Whether every frame shows its items, and those the person folded or unfolded since. */
  let unfolded = $state(true);
  let turned = $state.raw<ReadonlySet<string>>(new Set());
  const isOpen = (id: string): boolean => unfolded !== turned.has(id);
  function turn(id: string): void {
    turned = new Set(turned.has(id) ? [...turned].filter((x) => x !== id) : [...turned, id]);
  }
  const drawing = $derived(roadmapLayout(visible, isOpen, lanes));
  const folds = $derived(lanes.some((l) => initiativesOf(l).some((i) => i.elements.length > 0)));

  /** The relation that is being added to an initiative, with its kind filled. */
  let adding = $state.raw<{ initiative: Initiative; kind: string } | null>(null);
  let host = $state<HTMLElement | null>(null);
  /** Closes the form and goes back to the initiative it was opened from, which may be far down. */
  async function putAway(): Promise<void> {
    const from = adding?.initiative.id;
    adding = null;
    await tick();
    const frame = Array.from(host?.querySelectorAll<HTMLElement>('.initiative') ?? []).find((f) => f.dataset.id === from);
    frame?.querySelector<HTMLElement>('[aria-haspopup="menu"]')?.focus();
  }
  const entriesOf = (initiative: Initiative): Entry[] => (tier !== 'local' ? [] : [
    ...(onedit !== undefined ? [{ label: 'register-edit-element', run: () => onedit(initiative.id) }] : []),
    { label: 'register-initiative-waits', run: () => (adding = { initiative, kind: 'waits_for' }) },
    { label: 'register-initiative-changes', run: () => (adding = { initiative, kind: 'changes' }) },
  ]);
  const together = (names: string[]): string => new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(names);
  const undated = $derived(((answer?.figures.find((f) => f.key === 'undated')?.value ?? []) as { id: string; name: string }[]));
  interface Dated { id: string; name: string; date: string }
  const marked = $derived((answer?.figures.find((f) => f.key === 'target')?.value ?? null) as (Dated & { stages: Dated[] }) | null);
  /** The target and its stages, by date; those outside the range are named, not drawn. */
  const markers = $derived(marked === null ? [] : [...marked.stages, marked]);
  const inside = $derived(markers.filter((m) => m.date >= from && m.date <= to));
  const outside = $derived(markers.filter((m) => m.date < from || m.date > to));
  const at = (date: string): number => position(date, from, to) * 100;
  const axis = $derived(months(from, to));
  const now = $derived(today.toISOString().slice(0, 10));
  const segments = (e: Changed) => phasesIn(e, from, to);

  /** What **Save as PDF…** writes of this view. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  export const sections = () => roadmapSections({ lanes: visible, all: lanes, from, to, today: now, markers: inside, outside, undated, target: targets.find((x) => x.id === target)?.name, isOpen });
</script>

{#snippet back()}
  {#each axis as m (m.start)}<span class="tick" class:year={m.year} style:left="{at(m.start)}%"></span>{/each}
  {#if now >= from && now <= to}<span class="now" style:left="{at(now)}%"></span>{/if}
  {#each inside as m (m.id)}<span class="mark" style:left="min({at(m.date)}%, 100% - 2px)"></span>{/each}
{/snippet}

<section bind:this={host} class="roadmap" aria-labelledby="register-roadmap-heading" data-widget="roadmap">
  <WidgetHeader id="register-roadmap-heading" title={t('register-roadmap')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label class="field">{t('register-target-one')}
        <select name="target" value={target} onchange={(e) => (target = e.currentTarget.value)}><option value="">{t('register-form-none')}</option>{#each targets as x (x.id)}<option value={x.id}>{x.name}</option>{/each}</select>
      </label>
      <label class="field">{t('register-show-objectives')}
        <select name="objective" value={shown} onchange={(e) => (shown = e.currentTarget.value)}><option value="">{t('register-objectives-all')}</option>{#each lanes as l (l.key)}<option value={l.key}>{l.key === 'no_objective' ? t('register-no-objective') : l.label}</option>{/each}</select>
      </label>
      {#if folds}<label class="tick-box"><input type="checkbox" name="unfolded" checked={unfolded} onchange={(e) => { unfolded = e.currentTarget.checked; turned = new Set(); }} /> {t('register-roadmap-show-changes')}</label>{/if}
      <label class="field">{t('register-from')} <input type="date" name="from" bind:value={from} /></label>
      <label class="field">{t('register-to')} <input type="date" name="to" bind:value={to} /></label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if adding !== null}
    <RelationForm {handle} element={{ id: adding.initiative.id, name: adding.initiative.name, core_type: 'initiative' as CoreType }} kind={adding.kind} onclose={() => void putAway()} onsaved={() => { adding = null; onchanged?.(); }} />
  {/if}
  {#if outside.length > 0}<p class="outside" data-testid="outside">{t('register-roadmap-outside', { names: outside.map((m) => `${m.name} (${dateWords(m.date)})`).join(', ') })}</p>{/if}
  {#if answer !== null && lanes.length === 0}
    <EmptyView message={target === '' ? 'register-roadmap-empty' : 'register-roadmap-target-empty'} how={target === '' ? undefined : 'register-roadmap-target-how'} />
  {/if}
  {#if answer !== null && (lanes.length > 0 || inside.length > 0)}
    <ul class="keys" aria-label={t('register-form-lifecycle')}>
      <li><span class="swatch bar-key"></span>{t('register-type-initiative')}</li>
      {#each PHASES as p (p)}<li><span class="swatch phase-{p}"></span>{t(`register-phase-${kebab(p)}`)}</li>{/each}
      {#if now >= from && now <= to}<li><span class="now-key"></span>{t('register-today')}</li>{/if}
      {#if drawing.arrows.length > 0}<li><svg width="26" height="10" aria-hidden="true"><path class="wait-key" d="M0,5 H20 M16,1 L21,5 L16,9" /></svg>{t('register-relation-waits-for')}</li>{/if}
    </ul>
    <div class="chart">
      <div class="line axis" aria-hidden="true">
        <span></span>
        <div class="track">{#each axis as m (m.start)}{#if m.label !== null}<span class="month" style:left="{at(m.start)}%">{m.label}</span>{/if}{/each}</div>
      </div>
      {#each inside as m (m.id)}
        <div class="line marker" data-marker={m.date}>
          <span class="name">{m.name}</span>
          <div class="track">{@render back()}<span class="date" class:before={at(m.date) > 70} style:left="{at(m.date)}%">{dateWords(m.date)}</span></div>
        </div>
      {/each}
      <div class="lanes" style:height="{drawing.height}px">
        {#each drawing.lanes as lane (lane.key)}
          <div class="lane" data-lane={lane.key} style:top="{lane.y}px" style:height="{lane.height}px">
            <h4 style:height="{ROWS.lane}px">{lane.key === 'no_objective' ? t('register-no-objective') : lane.label}</h4>
            {#each lane.frames as f (f.initiative.id)}
              {@const i = f.initiative}
              <div class="initiative" role="group" aria-label={i.name} data-id={i.id} style:height="{f.height}px" style:padding-block="{ROWS.pad}px" style:margin-block-end="{ROWS.gap}px">
                <div class="line" style:height="{ROWS.bar}px">
                  <span class="name head"><button type="button" class="link" title={i.name} onclick={() => onopen?.(i.id)}>{i.name}</button><PlanningMenu name={i.name} entries={entriesOf(i)} /></span>
                  <div class="track">{@render back()}<span class="bar" role="img" style:left="{at(i.start)}%" style:width="{Math.max(0.6, at(i.end) - at(i.start))}%" aria-label="{i.name}: {i.start} – {i.end}" title="{i.start} – {i.end}"></span></div>
                </div>
                {#each f.words as w (w.text)}<p class="order" class:clash={w.clash} title={w.text} style:height="{ROWS.words}px">{w.text}</p>{/each}
                {#if i.elements.length > 0}
                  <button type="button" class="link fold" aria-expanded={f.open} style:height="{ROWS.fold}px" onclick={() => turn(i.id)}><Icon name="chev" size="twist" /> {t('register-roadmap-changes', { count: i.elements.length })}</button>
                {/if}
                {#each f.rows as { element: e, also } (e.id)}
                  <div class="line element" data-id={e.id} style:height="{ROWS.element}px">
                    <button type="button" class="link name" title={e.name} onclick={() => onopen?.(e.id)}>{e.name}</button>
                    <div class="track">{@render back()}{#each segments(e) as s (s.phase.phase)}<span class="phase phase-{s.phase.phase}" style:left="{s.left}%" style:width="{Math.max(0, s.width)}%" title="{t(`register-phase-${kebab(s.phase.phase)}`)} {s.phase.start}">{t(`register-phase-${kebab(s.phase.phase)}`)}</span>{/each}</div>
                  </div>
                  {#if also.length > 0}<p class="also" style:height="{ROWS.words}px" title={together(also)}>{t('register-also-changed', { names: together(also) })}</p>{/if}
                {/each}
                {#each f.replaces as { replacement: r } (r.relation)}
                  {@const words = replacementWords(i, r)}
                  <div class="line replacement" style:height="{ROWS.element}px">
                    <span class="name replaced" title={words}>{words}</span>
                    <div class="track">{@render back()}
                      {#if r.old_phase_out !== null && r.new_phase_in !== null}
                        {@const a = at(r.old_phase_out)}
                        {@const b = at(r.new_phase_in)}
                        <svg class="arrow" viewBox="0 0 100 10" preserveAspectRatio="none" role="img" aria-label={words} data-from={r.old_phase_out} data-to={r.new_phase_in}><line x1={a} y1="5" x2={b} y2="5" /></svg>
                        <span class="head-mark" class:back={b < a} style:left="{b}%"></span>
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
            {/each}
          </div>
        {/each}
        <!-- An arrow goes down or up from the end of the bar that comes first, then across to the one that waits. -->
        <svg class="waits" height={drawing.height}>
          {#each drawing.arrows as w (w.key)}
            {@const [a, b, tip] = [at(w.end), at(w.start), w.y2 > w.turn ? w.y2 - 12 : w.y2 + 12]}
            <g role="img" aria-label={w.words} class:clash={w.clash} data-from={w.from} data-to={w.to}>
              <title>{w.words}</title>
              <line x1="{a}%" y1={w.y1} x2="{a}%" y2={w.turn} />
              <line x1="{a}%" y1={w.turn} x2="{b}%" y2={w.turn} />
              <line x1="{b}%" y1={w.turn} x2="{b}%" y2={tip} />
              <svg x="{b}%" y={tip} overflow="visible"><path d={w.y2 > w.turn ? 'M-5,-5 L5,-5 L0,3 z' : 'M-5,5 L5,5 L0,-3 z'} /></svg>
            </g>
          {/each}
        </svg>
      </div>
    </div>
  {/if}
  {#if undated.length > 0}
    <h4>{t('register-undated')}</h4>
    <ul class="undated">{#each undated as u (u.id)}<li><button type="button" class="link" onclick={() => onopen?.(u.id)}>{u.name}</button></li>{/each}</ul>
  {/if}
</section>

<style>
  h4 {
    margin: 0;
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    list-style: none;
    padding: 0;
    margin: 0;
    font-size: 13px;
  }
  .keys li {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  .swatch {
    inline-size: 22px;
    block-size: 12px;
    border-radius: 3px;
  }
  .now-key {
    inline-size: 0;
    block-size: 14px;
    border-inline-start: 2px dashed var(--color-danger);
  }
  .chart {
    overflow-x: auto;
  }
  .axis,
  .lanes {
    min-inline-size: 44rem;
  }
  .axis,
  .marker {
    padding-inline: calc(var(--space-sm) + 1px);
  }
  .lanes {
    position: relative;
  }
  .line {
    display: grid;
    grid-template-columns: 14rem 1fr;
    gap: var(--space-sm);
    align-items: center;
  }
  .lane {
    position: absolute;
    inset-inline: 0;
    box-sizing: border-box;
    box-shadow: inset 0 1px 0 var(--color-line-strong);
  }
  .lane h4 {
    display: flex;
    align-items: center;
  }
  /* The rows have fixed heights, so that the arrows between bars know where they are; a long name is cut
     and shown whole in its tooltip. */
  .initiative {
    box-sizing: border-box;
    padding-inline: var(--space-sm);
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-md);
    background: var(--color-surface);
  }
  .initiative > * {
    box-sizing: border-box;
  }
  .name {
    min-inline-size: 0;
    text-align: start;
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .marker .name {
    white-space: normal;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-04);
    overflow: visible;
  }
  .head > .link {
    min-inline-size: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 600;
  }
  .order,
  .also {
    margin: 0;
    font-size: 13px;
    line-height: 20px;
    color: var(--color-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .also {
    padding-inline-start: var(--space-md);
    color: var(--color-text-muted);
  }
  .order.clash {
    color: var(--color-danger);
    font-weight: 600;
  }
  .fold {
    display: flex;
    align-items: center;
    gap: var(--space-04);
    min-block-size: 0;
    font-size: 13px;
  }
  .tick-box {
    display: flex;
    align-items: center;
    gap: var(--space-06);
    block-size: 36px;
    font-size: 14px;
  }
  /* Drawn over the tracks: the column of names and the frame's own edge are left free. */
  .waits {
    position: absolute;
    inset-block-start: 0;
    inset-inline-start: calc(14rem + 2 * var(--space-sm) + 1px);
    inline-size: calc(100% - 14rem - 3 * var(--space-sm) - 2px);
    overflow: visible;
    pointer-events: none;
  }
  .waits line,
  .wait-key {
    fill: none;
    stroke: var(--color-text);
    stroke-width: 1.6px;
  }
  .waits path {
    fill: var(--color-text);
  }
  .waits .clash line {
    stroke: var(--color-danger);
    stroke-dasharray: 5 4;
  }
  .waits .clash path {
    fill: var(--color-danger);
  }
  .element .name,
  .replacement .name {
    padding-inline-start: var(--space-md);
    font-size: 13px;
  }
  .replaced {
    color: var(--color-text-muted);
  }
  .track {
    position: relative;
    block-size: 100%;
    min-block-size: 1.6rem;
  }
  .month {
    position: absolute;
    inset-block-end: 2px;
    font-size: 12px;
    color: var(--color-text-muted);
    padding-inline-start: 3px;
    white-space: nowrap;
  }
  .tick {
    position: absolute;
    inset-block: 0;
    border-inline-start: 1px solid var(--color-line);
  }
  .tick.year {
    border-color: var(--color-border-control);
  }
  .now {
    position: absolute;
    inset-block: 0;
    z-index: 1;
    border-inline-start: 2px dashed var(--color-danger);
  }
  .mark {
    position: absolute;
    inset-block: 0;
    z-index: 1;
    border-inline-start: 2px solid var(--color-accent);
  }
  .marker {
    min-inline-size: 44rem;
    font-weight: 600;
  }
  .marker .date {
    position: absolute;
    inset-block-start: 3px;
    padding-inline: var(--space-06);
    font-size: 13px;
    white-space: nowrap;
    background: var(--color-background);
    z-index: 2;
    margin-inline-start: 3px;
  }
  .marker .date.before {
    transform: translateX(calc(-100% - 6px));
  }
  .outside {
    margin: 0;
    font-size: 14px;
  }
  .bar,
  .phase {
    position: absolute;
    inset-block: 3px;
    box-sizing: border-box;
    border-radius: 4px;
    overflow: hidden;
    white-space: nowrap;
  }
  .bar,
  .bar-key {
    background: var(--chart-1);
  }
  .phase {
    font-size: 12px;
    padding-inline: var(--space-06);
    color: var(--color-text);
    display: flex;
    align-items: center;
  }
  .phase-plan { background: color-mix(in srgb, var(--chart-6) 25%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--chart-6); }
  .phase-phase_in { background: color-mix(in srgb, var(--chart-7) 25%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--chart-7); }
  .phase-active { background: color-mix(in srgb, var(--chart-3) 28%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--chart-3); }
  .phase-phase_out { background: color-mix(in srgb, var(--chart-2) 28%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--chart-2); }
  .phase-end_of_life { background: color-mix(in srgb, var(--color-danger) 28%, var(--color-surface)); box-shadow: inset 0 -3px 0 var(--color-danger); }
  .arrow {
    position: absolute;
    inset: 0;
    inline-size: 100%;
    block-size: 100%;
  }
  .arrow line {
    stroke: var(--color-text);
    stroke-width: 2px;
    vector-effect: non-scaling-stroke;
  }
  .head-mark {
    position: absolute;
    inset-block-start: calc(50% - 5px);
    margin-inline-start: -8px;
    border-block: 5px solid transparent;
    border-inline-start: 8px solid var(--color-text);
  }
  .head-mark.back {
    margin-inline-start: 0;
    transform: scaleX(-1);
  }
  .undated {
    margin: 0;
    padding-inline-start: var(--space-md);
  }
</style>
