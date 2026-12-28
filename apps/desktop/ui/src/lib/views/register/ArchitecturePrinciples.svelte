<script lang="ts">
  // Architecture principles (SM-RG-38 to SM-RG-41): the principles under their states, each with how many
  // items depart from it, and one principle with its text, its links and a table of how each item stands, departures first.
  // Every result is in words. What a person may do is in the ⋯ menus, on "Your draft" only.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-38
  // spec: ordin-desktop/components/ScreensModule#SM-RG-40
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  // spec: ordin-desktop/components/ScreensModule#SM-RG-60
  import { tick, untrack } from 'svelte';

  import { i18n, t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { PlanningDetail, PlanningOut, Principle, PrincipleState, SharedRevision, Strength, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import {
    appliesWords, byState, conflicting, countsWords, dateWords, dayWords, departuresOf, type Entry, namesOf, planningOf, principleCheck, type PrincipleCounts, type PrincipleRow, reasonOf, reviewWords,
    savePlanning, SHOWS, type Shows, standingWords, standWords, todayHere,
  } from './planning-model';
  import PlanningMenu from './PlanningMenu.svelte';
  import PrincipleForm from './PrincipleForm.svelte';
  import { standingEntries, type StandingActs, type StandingFormOf } from './principle-acts';
  import { principleListSections, principleSections } from './register-document';
  import { outcome, type RegisterHandle } from './register-model';
  import StandingForm from './StandingForm.svelte';
  import WidgetHeader from './WidgetHeader.svelte';

  type Form = { kind: 'principle'; was: PlanningOut | null } | StandingFormOf;
  interface Props {
    handle: RegisterHandle;
    /** The register's name, for the form that adds to it. */
    register: string;
    tier: Tier;
    /** The principle that is open; `null` is the list. */
    chosen?: string | null;
    /** Whether a form is open; the screen sets it to ask for a new principle. */
    adding?: boolean;
    onopen?: (id: string) => void;
    /** Something was written, which this view has read again itself. */
    onedited?: () => void;
  }
  let { handle, register, tier, chosen = $bindable(null), adding = $bindable(false), onopen, onedited }: Props = $props();
  /** More agreed principles than this are said to be many. */
  const MANY = 20;
  /** The rows drawn at first, and again each time the person comes near the last one: 2,000 at once would be slow. */
  const PART = 100;
  const NEAR_PX = 1_000;

  let principles = $state.raw<PlanningOut[]>([]);
  /** How the register stands against each agreed principle, by its id. */
  let counts = $state.raw<ReadonlyMap<string, PrincipleCounts>>(new Map());
  let rows = $state.raw<PrincipleRow[]>([]);
  let truncated = $state(false);
  let drawnTo = $state(PART);
  let loaded = $state(false);
  let retired = $state(false);
  let first = $state<Strength>('must');
  let detail = $state.raw<PlanningDetail | null>(null);
  let error = $state<ServiceError | null>(null);
  let form = $state.raw<Form | null>(null);
  let show = $state<Shows | null>(null);
  /** The row whose dates are shown, and the one whose menu is drawn, by the item's id. */
  let opened = $state<string | null>(null);
  let menuAt = $state<string | null>(null);
  let menu = $state<{ openMenu: () => Promise<void> } | null>(null);
  /** What goes with the principle that is to be deleted. */
  let confirming = $state.raw<string[] | null>(null);
  let root = $state<HTMLElement | null>(null);
  let revision = $state<SharedRevision | null>(null);

  const check = (id: string, which: Shows) => principleCheck(handle, tier, { principle: id, ...(SHOWS[which] === null ? {} : { results: [...SHOWS[which]] }) });

  /** The person went to another principle or to the list, whose button is gone: the focus follows. */
  let moving = false;
  function go(id: string | null): void {
    moving = true;
    chosen = id;
  }

  /** The last reading that was asked for: an earlier one that answers later is not drawn. */
  let reading = 0;
  async function loadList(): Promise<void> {
    const mine = ++reading;
    const [got, stands] = await Promise.all([planningOf(handle, tier, 'principle'), principleCheck(handle, tier, { results: [...SHOWS.departures] })]);
    if (mine !== reading) return;
    error = got.error ?? stands.error;
    principles = got.items;
    counts = new Map(stands.counts.map((c) => [c.principle.id, c]));
    revision = principles[0]?.revision ?? null;
    loaded = true;
  }
  /** Reads the open principle and its table; the first time, the table starts with what there is most to say about. */
  async function loadOne(id: string): Promise<void> {
    const mine = ++reading;
    let which: Shows = show ?? 'departures';
    const [one, first] = await Promise.all([handle.call('register.get_planning', { tier, id }), check(id, which)]);
    let stands = first;
    const total = first.counts[0];
    if (show === null && total !== undefined && departuresOf(total) === 0) {
      which = total.not_assessed > 0 ? 'not_assessed' : 'all';
      stands = await check(id, which);
    }
    if (mine !== reading) return;
    const got = outcome(one);
    detail = got.value;
    error = got.error ?? stands.error;
    counts = new Map(stands.counts.map((c) => [c.principle.id, c]));
    rows = stands.rows;
    truncated = stands.truncated;
    if (total !== undefined) show = which;
    if (got.error?.code === 'RGS_NOT_FOUND') chosen = null;
  }
  const load = (): Promise<void> => (chosen === null ? loadList() : loadOne(chosen));
  $effect(() => {
    void [tier, chosen, handle];
    untrack(() => {
      confirming = null;
      opened = menuAt = show = null;
      drawnTo = PART;
      void load().then(async () => {
        if (!moving) return;
        moving = false;
        await tick();
        root?.focus();
      });
    });
  });
  $effect(() => {
    if (adding && form === null) form = { kind: 'principle', was: null };
  });

  const of = (out: PlanningOut): Principle => out.record as Principle;
  const guidance = (p: Principle): boolean => (p.applies_to?.types ?? []).length === 0;
  const principle = $derived(detail !== null && detail.record.record.id === chosen ? of(detail.record) : null);
  const names = $derived(namesOf(detail));
  const nameOf = (id: string): string => names.get(id)?.name || t('register-reason-gone');
  const editable = $derived(tier === 'local' && detail !== null && !conflicting(detail.record));
  const total = $derived(principle === null ? null : (counts.get(principle.id) ?? null));
  const agreed = $derived(principles.filter((x) => of(x).state === 'agreed').length);
  const shown = $derived(principles.filter((x) => retired || of(x).state !== 'retired'));
  const states = $derived(byState(shown, of, first));
  /** The other principles that have a principle's code, by name. */
  const sameCode = $derived.by(() => {
    const by = new Map<string, Principle[]>();
    for (const x of shown) if (of(x).code) by.set(of(x).code ?? '', [...(by.get(of(x).code ?? '') ?? []), of(x)]);
    return (p: Principle): string => (by.get(p.code ?? '') ?? []).filter((o) => o.id !== p.id).map((o) => o.name).join(', ');
  });
  const stateWords = (p: Principle): string => t(`register-principle-state-${p.state ?? 'draft'}`);
  const strengthWords = (p: Principle): string => t(`register-principle-strength-${p.strength ?? 'must'}`);
  const overdue = (p: Principle): string | null => (p.review_on && p.review_on < todayHere() ? reviewWords(p.review_on) : null);
  // Up to 2,000 rows share few days, and wording a day is the slowest part of a row.
  const said = new Map<string, string>();
  const kept = (key: string, word: () => string): string => {
    const now = said.get(key) ?? word();
    said.set(key, now);
    return now;
  };
  const day = (date: string): string => kept(date, () => dateWords(date));
  const dayOf = (at: string): string => kept(at.slice(0, 13), () => dayWords(at));

  async function open(next: Form): Promise<void> {
    form = next;
    adding = true;
  }
  /** Closes the form; the focus goes back to the row it was opened from, or to the view. */
  async function close(): Promise<void> {
    form = null;
    adding = false;
    await back();
  }
  async function back(): Promise<void> {
    await tick();
    const row = menuAt === null ? null : root?.querySelector<HTMLElement>(`tr[data-id="${menuAt}"] [aria-haspopup]`);
    (row ?? root)?.focus();
  }
  async function saved(id?: string): Promise<void> {
    form = null;
    adding = false;
    onedited?.();
    // Another principle is read by itself, once it is the one that is open.
    if (id && id !== chosen) return go(id);
    await load();
    await back();
  }
  /** One act of a menu: written at once, then the view is read again where it stands. */
  async function act(run: () => Promise<{ error: ServiceError | null }>): Promise<void> {
    const got = await run();
    if (got.error === null) return saved();
    error = got.error;
  }
  const remove = (id: string) => async () => outcome(await handle.call('register.delete', { id }));
  const turn = (state: PrincipleState, was: PlanningOut) => () => void act(() => savePlanning(handle, { state }, was));
  async function askDelete(id: string): Promise<void> {
    const got = outcome(await handle.call('register.count_deletion', { what: { scope: 'items', ids: [id] } }));
    error = got.error;
    if (got.value === null) return;
    const exceptions = detail?.children.filter((x) => x.record.kind === 'principle_exception').length ?? 0;
    // The principle itself is one of the records counted.
    const assessments = Math.max(0, got.value.planning - 1 - exceptions);
    confirming = [...(assessments > 0 ? [t('register-count-assessments', { count: assessments })] : []), ...(exceptions > 0 ? [t('register-count-exceptions', { count: exceptions })] : [])];
    await tick();
    root?.querySelector<HTMLElement>('.confirm button')?.focus();
  }
  async function confirmDelete(id: string): Promise<void> {
    const got = await remove(id)();
    confirming = null;
    error = got.error;
    if (got.error !== null) return;
    onedited?.();
    go(null);
  }

  const principleEntries = $derived.by((): Entry[] => {
    if (!editable || principle === null || detail === null) return [];
    const { record: was } = detail;
    const { id, state = 'draft' } = principle;
    return [
      { label: 'register-edit-element', run: () => void open({ kind: 'principle', was }) },
      ...(state === 'draft' ? [{ label: 'register-principle-agree', run: turn('agreed', was) }] : [{ label: 'register-principle-to-draft', run: turn('draft', was) }]),
      ...(state === 'retired' ? [] : [{ label: 'register-principle-retire', run: turn('retired', was) }]),
      { label: 'register-delete-element', run: () => void askDelete(id), danger: true },
    ];
  });
  const acts: StandingActs = { handle: () => handle, open: (next) => void open(next), act: (run) => void act(run), read: (e) => (error = e) };
  const rowEntries = (row: PrincipleRow): Entry[] => (editable && principle !== null ? standingEntries(row, principle.strength ?? 'must', acts) : []);
  function further(e: Event & { currentTarget: HTMLElement }): void {
    const box = e.currentTarget;
    if (drawnTo < rows.length && box.scrollTop + box.clientHeight > box.scrollHeight - NEAR_PX) drawnTo += PART;
  }
  /** Draws the menu of one row and opens it: 2,000 menus would be slow to draw and are never open together. */
  async function openRowMenu(id: string): Promise<void> {
    menuAt = id;
    await tick();
    await menu?.openMenu();
  }
  function byKeyboard(e: KeyboardEvent | MouseEvent, id: string): void {
    if (e instanceof KeyboardEvent && !(e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey))) return;
    if (!editable) return;
    e.preventDefault();
    void openRowMenu(id);
  }
  function choose(row: PrincipleRow): void {
    opened = opened === row.element.id ? null : row.element.id;
    if (opened !== null) onopen?.(row.element.id);
  }

  /** What **Save as PDF…** writes: the principle that is open, or the list. */
  export const sections = () => (principle !== null
    ? principleSections({ principle, names, clashedBy: detail?.clashed_by ?? [], counts: total, rows, truncated })
    : principleListSections(states.map(({ state, items }) => ({ state, items: items.map((x) => ({ principle: of(x), stands: standWords(of(x), counts.get(x.record.id)) })) }))));
</script>

{#snippet links(label: string, ids: readonly string[] | undefined, opens: boolean)}
  {#if (ids ?? []).length > 0}
    <dt>{t(label)}</dt>
    <dd>{#each ids ?? [] as id, n (id)}{#if n > 0}, {/if}{#if opens && !(names.get(id)?.gone ?? true)}<button type="button" class="link" onclick={() => onopen?.(id)}>{nameOf(id)}</button>{:else}{nameOf(id)}{/if}{/each}</dd>
  {/if}
{/snippet}
{#snippet list(label: string, items: readonly string[] | undefined)}
  {#if (items ?? []).length > 0}<dt>{t(label)}</dt><dd><ul class="plain">{#each items ?? [] as one, n (n)}<li>{one}</li>{/each}</ul></dd>{/if}
{/snippet}
{#snippet clash(id: string, name: string, gone: boolean, note: string)}
  <li>{#if gone}{name}{:else}<button type="button" class="link" onclick={() => go(id)}>{name}</button>{/if}: {note}</li>
{/snippet}

{#if form !== null}
  {#if form.kind === 'principle'}
    <PrincipleForm {handle} {register} was={form.was} {names} onclose={() => void close()} onsaved={(id) => void saved(id)} />
  {:else}
    <StandingForm {handle} {form} onclose={() => void close()} onsaved={() => void saved()} />
  {/if}
{:else if principle === null}
  <section class="principles" aria-labelledby="register-principles-heading" data-widget="architecture-principles" bind:this={root} tabindex="-1">
    <WidgetHeader id="register-principles-heading" title={t('register-principles')} {tier} {revision}>
      {#snippet controls()}
        {#if principles.length > 0}<label class="field">{t('register-principles-order')}
          <select name="order" value={first} onchange={(e) => (first = e.currentTarget.value as Strength)}>{#each ['must', 'should'] as const as s (s)}<option value={s}>{t(`register-principles-${s}-first`)}</option>{/each}</select>
        </label>{/if}
        {#if principles.some((x) => of(x).state === 'retired')}<label class="tick"><input type="checkbox" name="retired" bind:checked={retired} /> {t('register-principles-show-retired')}</label>{/if}{/snippet}
    </WidgetHeader>
    <p class="note">{t('register-principles-about')}</p>
    <ErrorLine {error} />
    {#if agreed > MANY}<p class="note" role="status">{t('register-principles-many', { count: agreed })}</p>{/if}
    {#if loaded && error === null && shown.length === 0}
      <EmptyView message="register-principles-empty" how={tier === 'local' ? 'register-principles-how' : null} />
    {/if}
    {#each states as { state, items } (state)}
      <h4 id="register-principles-{state}">{t(`register-principles-in-${state}`, { count: items.length })}</h4>
      <ul class="cards {state}" aria-labelledby="register-principles-{state}">
        {#each items as x (x.record.id)}
          {@const p = of(x)}
          {@const review = overdue(p)}
          {@const same = sameCode(p)}
          {@const stands = standWords(p, counts.get(p.id))}
          <li data-id={p.id}>
            <span class="name">{#if p.code}<span class="code">{p.code}</span>{' '}{/if}<button type="button" class="link" onclick={() => go(p.id)}>{p.name}</button></span>
            <span class="labels">
              {#if state === 'draft'}<span class="draft-word">{stateWords(p)}</span>{/if}
              <span class="badge {p.strength ?? 'must'}">{strengthWords(p)}</span>
              <span class="badge plain">{t(`register-principle-area-${p.area ?? 'general'}`)}</span>
            </span>
            <span class="wide">{p.statement}</span>
            {#if state === 'agreed' && stands !== ''}<span class="wide note" data-testid="stands">{stands}</span>{/if}
            {#if conflicting(x)}<span class="wide note">{t('register-state-conflicting')}</span>{/if}
            {#if same !== ''}<span class="wide note">{t('register-principle-same-code', { names: same })}</span>{/if}
            {#if review !== null}<span class="wide note">{review}</span>{/if}
          </li>
        {/each}
      </ul>
    {/each}
  </section>
{:else}
  {@const clashes = principle.clashes ?? []}
  {@const against = detail?.clashed_by ?? []}
  <section class="principles" aria-labelledby="register-principle-heading" data-widget="architecture-principle" bind:this={root} tabindex="-1">
    <button type="button" class="link back" onclick={() => go(null)}>{t('register-principles-all')}</button>
    <WidgetHeader id="register-principle-heading" title={principle.name} {tier} revision={detail?.record.revision ?? null}>
      {#snippet controls()}<PlanningMenu name={principle.name} entries={principleEntries} />{/snippet}
    </WidgetHeader>
    <p class="note" data-testid="principle-facts">{[principle.code, t(`register-principle-area-${principle.area ?? 'general'}`), strengthWords(principle), principle.state === 'agreed' && principle.agreed_at ? t('register-principle-agreed-on', { date: dayWords(principle.agreed_at) }) : stateWords(principle), principle.owner_note, reviewWords(principle.review_on)].filter(Boolean).join(' · ')}</p>
    <ErrorLine {error} />
    {#if conflicting(detail?.record)}<p class="note">{t('register-state-conflicting')}</p>{/if}
    {#if confirming !== null}
      <div class="confirm" role="alertdialog" aria-label={t('register-delete-ask', { name: principle.name })}>
        <p>{t('register-delete-ask', { name: principle.name })}</p>
        {#if confirming.length > 0}<p class="note">{t('register-block-remove-with', { items: new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(confirming) })}</p>{/if}
        <div class="actions"><button type="button" class="danger small" onclick={() => void confirmDelete(principle.id)}>{t('register-delete-confirm')}</button> <button type="button" class="small" onclick={() => { confirming = null; void back(); }}>{t('register-form-cancel')}</button></div>
      </div>
    {/if}
    <p class="text statement">{principle.statement}</p>
    <dl>
      {#if principle.rationale}<dt>{t('register-principle-why')}</dt><dd>{principle.rationale}</dd>{/if}
      {@render list('register-principle-practice', principle.implications)}
      {#if principle.test}<dt>{t('register-principle-test')}</dt><dd>{principle.test}</dd>{/if}
      <dt>{t('register-principle-applies')}</dt><dd>{appliesWords(principle.applies_to)}</dd>
      {@render links('register-principle-objectives', principle.objectives, true)}
      {@render links('register-principle-patterns', principle.patterns, false)}
      {@render links('register-principle-initiatives', principle.initiatives, true)}
      {@render list('register-principle-sources', principle.sources)}
      {#if clashes.length + against.length > 0}
        <dt>{t('register-principle-clashes')}</dt>
        <dd><ul class="plain" data-testid="clashes">
          {#each clashes as c (c.principle)}{@render clash(c.principle, nameOf(c.principle), names.get(c.principle)?.gone ?? true, c.note)}{/each}
          {#each against as c (c.id)}{@render clash(c.id, c.name, false, c.note)}{/each}
        </ul></dd>
      {/if}
    </dl>
    <h4 id="register-principle-stand">{t('register-principle-stand')}</h4>
    {#if guidance(principle)}<p class="note">{t('register-principle-guidance')}</p>
    {:else if principle.state !== 'agreed'}<p class="note">{t('register-principle-not-yet')}</p>
    {:else if total !== null}
      {#if total.total === 0}<p class="note">{t('register-principle-none-fit')}</p>
      {:else}
        <p data-testid="counts">{countsWords(total)}{#if total.by_agent > 0}<br /><span class="note">{t('register-principle-by-agent', { count: total.by_agent })}</span>{/if}</p>
        <label class="field">{t('register-principle-show')}
          <select name="show" value={show} onchange={(e) => { show = e.currentTarget.value as Shows; opened = menuAt = null; drawnTo = PART; void load(); }}>
            <option value="departures">{t('register-principle-show-departures')}</option><option value="not_assessed">{t('register-principle-show-not-assessed')}</option><option value="all">{t('register-principle-show-all')}</option>
          </select>
        </label>
        {#if truncated}<p class="note">{t('register-principle-first')}</p>{/if}
        {#if rows.length === 0}<p class="note" data-testid="none-shown">{t('register-principle-none-shown')}</p>
        {:else}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div class="scroll" role="group" aria-labelledby="register-principle-stand" tabindex="0" onscroll={further}>
            <table aria-rowcount={rows.length + 1}>
              <thead><tr><th scope="col">{t('register-principle-col-item')}</th><th scope="col">{t('register-principle-col-result')}</th><th scope="col">{t('register-principle-col-note')}</th><th scope="col">{t('register-principle-col-date')}</th>{#if editable}<td></td>{/if}</tr></thead>
              <tbody>
                {#each rows.slice(0, drawnTo) as row (row.element.id)}
                  {@const id = row.element.id}
                  {@const words = standingWords(row, day)}
                  <tr data-id={id} data-result={row.result} onkeydown={(e) => byKeyboard(e, id)} oncontextmenu={(e) => byKeyboard(e, id)}>
                    <th scope="row"><button type="button" class="link" aria-expanded={opened === id} onclick={() => choose(row)}>{row.element.name}</button></th>
                    <td><span class="result {row.result}">{words.result}</span>{#each words.also as one (one)}<small>{one}</small>{/each}</td>
                    <td>{reasonOf(row)}</td>
                    <td>{row.assessment === null ? '–' : dayOf(row.assessment.made_at)}</td>
                    {#if editable}<td class="more">{#if menuAt === id}<PlanningMenu bind:this={menu} name={row.element.name} entries={rowEntries(row)} />{:else}<button type="button" class="icon-button" aria-label={t('more-actions-for', { name: row.element.name })} title={t('more-actions-for', { name: row.element.name })} aria-haspopup="menu" aria-expanded="false" onmousedown={(e) => e.preventDefault()} onclick={() => void openRowMenu(id)}><Icon name="more" /></button>{/if}</td>{/if}
                  </tr>
                  {#if opened === id}
                    <tr class="behind"><td colspan={editable ? 5 : 4} data-testid="dates">{[row.assessment && t('register-principle-assessed-on', { date: dayOf(row.assessment.made_at) }), row.element_changed_at && t('register-principle-changed-on', { date: dayOf(row.element_changed_at) })].filter(Boolean).join(' · ')}</td></tr>
                  {/if}
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      {/if}
    {/if}
  </section>
{/if}

<style>
  .principles {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  /* Focused by the screen, not by the person. */
  .principles:focus {
    outline: none;
  }
  h4,
  p,
  dl,
  dd {
    margin: 0;
  }
  .back {
    align-self: start;
    font-size: 14px;
  }
  .tick,
  .field {
    display: flex;
    gap: var(--space-06);
    align-items: center;
    font-size: 14px;
  }
  .cards {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .cards li {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--space-04) var(--space-md);
    align-items: baseline;
    padding: var(--space-sm) 0;
    border-block-end: 1px solid var(--color-line);
    font-size: 14px;
  }
  .cards .wide {
    grid-column: 1 / -1;
    max-inline-size: 80ch;
  }
  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .name .link {
    text-align: start;
    font-weight: inherit;
  }
  .code {
    color: var(--color-text-muted);
    font-weight: 400;
  }
  .labels {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-items: center;
    gap: var(--space-06);
  }
  .cards.draft li {
    border-inline-start: 2px dashed var(--color-line-strong);
    padding-inline-start: var(--space-sm);
  }
  .draft-word {
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .badge.must {
    background: var(--color-danger-soft);
    color: var(--color-danger);
  }
  .badge.should {
    background: var(--color-waiting-soft);
    color: var(--color-waiting-text);
  }
  .badge.plain {
    background: none;
    border: 1px solid var(--color-line);
  }
  .badge {
    padding: 1px var(--space-06);
    border-radius: var(--radius-sm);
    background: var(--color-chip);
    font-size: 13px;
  }
  .note {
    color: var(--color-text-muted);
    font-size: 13px;
  }
  .text,
  dd {
    max-inline-size: 80ch;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .statement {
    font-weight: 600;
  }
  dl {
    display: flex;
    flex-direction: column;
    font-size: 14px;
  }
  dt {
    margin-block-start: var(--space-sm);
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .plain {
    margin: 0;
    padding-inline-start: var(--space-md);
  }
  /* The first row and column stay in view while the rest scrolls. */
  .scroll {
    overflow: auto;
    max-block-size: 70vh;
  }
  table {
    inline-size: 100%;
    border-collapse: separate;
    border-spacing: 0;
    font-size: 14px;
  }
  th,
  td {
    text-align: start;
    vertical-align: top;
    padding: var(--space-06) var(--space-sm);
    border-block-end: 1px solid var(--color-line);
    background: var(--color-background);
    overflow-wrap: anywhere;
  }
  thead > tr > * {
    position: sticky;
    inset-block-start: 0;
    z-index: 1;
  }
  .more {
    inline-size: 2.5rem;
  }
  th .link {
    text-align: start;
  }
  small {
    display: block;
    color: var(--color-text-muted);
    font-size: 13px;
  }
  .result {
    display: inline-block;
    padding-inline-start: var(--space-06);
    box-shadow: inset 3px 0 0 var(--color-line-strong);
  }
  .result.follows {
    box-shadow: inset 3px 0 0 var(--chart-3);
  }
  .result.departs,
  .result.departs_explained {
    box-shadow: inset 3px 0 0 var(--chart-2);
  }
  .result.accepted {
    box-shadow: inset 3px 0 0 var(--chart-1);
  }
  .behind td {
    color: var(--color-text-muted);
  }
  .confirm {
    padding: var(--space-sm);
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-md);
  }
  .actions {
    display: flex;
    gap: var(--space-sm);
    margin-block-start: var(--space-sm);
  }
</style>
