<script lang="ts">
  // Element card (SM-RG-2): core fields, extra fields, lifecycle, relations, external links and where
  // each value came from; opens in a pane. "Show dependencies" is an action of the element, so it sits
  // in the card's ⋯ menu (UX-A14, SM-RG-7). On the person's own draft the card also edits: **Edit** is an
  // icon in its header and, with **Add a relation…** and **Delete…**, in words in the menu (SM-RG-13). It also
  // shows how the item stands against each principle, an initiative what departs among the items it changes, and an
  // objective which principles serve it.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-7
  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  // spec: ordin-desktop/components/ScreensModule#SM-RG-70
  // spec: ordin-desktop/components/ScreensModule#SM-CI-6
  import { tick, untrack } from 'svelte';
  import { i18n, t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { ElementDetail, Principle, Provenance, Strength, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import DepartureList from './DepartureList.svelte';
  import { byState, dayWords, type Entry, planningOf, type PrincipleCheck, principleCheckFor, type PrincipleRow, reasonOf, SHOWS, STANDINGS, standingWords } from './planning-model';
  import PlanningMenu from './PlanningMenu.svelte';
  import { standingEntries, type StandingFormOf } from './principle-acts';
  import { fieldWords, kebab, kindWords, outcome, type RegisterHandle, sourceFieldLabel, sourceValue } from './register-model';
  import RelationForm from './RelationForm.svelte';
  import StandingForm from './StandingForm.svelte';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: RegisterHandle;
    tier: Tier;
    id: string;
    /** The element whose relations to this one the card opens at (SM-RG-9). */
    relatedTo?: { id: string; name: string } | null;
    /** Counts what was written beside the card; the principles are then read again. */
    edits?: number;
    ondependencies?: (id: string, name: string) => void;
    /** Opens the form that edits this element; absent where the card only shows, as in a conversation. */
    onedit?: (id: string) => void;
    /** Called when a relation was added or removed, something was said about a principle, or the element was deleted. */
    onchanged?: (what: 'relations' | 'principles' | 'deleted') => void;
    /** Opens another element's card. */
    onopen?: (id: string) => void;
    onclose?: () => void;
    /** Called once the card of `id` is drawn, at its full height. */
    ondrawn?: (id: string) => void;
  }
  let { handle, tier, id, relatedTo = null, edits = 0, ondependencies, onedit, onchanged, onopen, onclose, ondrawn }: Props = $props();

  let detail = $state<ElementDetail | null>(null);
  /** The names of the elements one step away, by id. */
  let names = $state<Map<string, string>>(new Map());
  let error = $state<ServiceError | null>(null);
  let menuOpen = $state(false);
  let adding = $state(false);
  let confirming = $state(false);
  /** Only the person's own draft is edited; the shared register changes by publishing. */
  const editable = $derived(tier === 'local' && onedit !== undefined && detail?.element.meta?.state !== 'conflicting');

  async function load(): Promise<void> {
    const asked = id;
    // A relation holds only the ids of its ends, so the names come with the elements one step away.
    const [card, near] = await Promise.all([
      handle.call('register.get', { tier, id }),
      handle.call('register.neighbours', { tier, id, kinds: [], direction: 'both', depth: 1 }),
    ]);
    const got = outcome(card);
    names = new Map((outcome(near).value?.elements ?? []).map((n) => [n.element.id, n.element.name]));
    detail = got.value;
    error = got.error;
    if (got.value !== null) await loadPrinciples();
    await tick();
    ondrawn?.(asked);
  }
  $effect(() => {
    void id;
    void tier;
    untrack(() => {
      // What belonged to another element, or tier, is not drawn under this one.
      form = null;
      stands = [];
      changes = null;
      serving = [];
      void load();
    });
  });

  // ---- principles ----
  /** How the item stands against each principle that applies to it, departures first. */
  let stands = $state.raw<PrincipleRow[]>([]);
  let strengths = $state.raw<ReadonlyMap<string, Strength>>(new Map());
  /** What departs among the items an initiative changes. */
  let changes = $state.raw<PrincipleCheck | null>(null);
  /** The principles that serve an objective, agreed ones first; retired ones are left out. */
  let serving = $state.raw<Principle[]>([]);
  let unread = $state<ServiceError | null>(null);
  let form = $state.raw<StandingFormOf | null>(null);
  /** The principle whose row opened the form. */
  let openedFrom = '';
  let host = $state<HTMLElement | null>(null);

  /** The last reading that was asked for: an earlier one that answers later is not drawn. */
  let reading = 0;
  async function loadPrinciples(): Promise<void> {
    const mine = ++reading;
    const type = detail?.element.element.core_type;
    const [own, theirs, all] = await Promise.all([
      principleCheckFor(handle, tier, { element: id }),
      type === 'initiative' ? principleCheckFor(handle, tier, { initiative: id, results: [...SHOWS.departures] }) : null,
      type === 'objective' ? planningOf(handle, tier, 'principle') : null,
    ]);
    if (mine !== reading) return;
    // The sort keeps the order the principles came in.
    stands = [...own.rows].sort((a, b) => STANDINGS.indexOf(a.result) - STANDINGS.indexOf(b.result));
    strengths = new Map(own.counts.map((c) => [c.principle.id, c.principle.strength]));
    changes = theirs;
    serving = byState((all?.items ?? []).map((x) => x.record as Principle).filter((p) => (p.objectives ?? []).includes(id)), (p) => p).filter((s) => s.state !== 'retired').flatMap((s) => s.items);
    unread = own.error ?? theirs?.error ?? (tier === 'local' ? (all?.error ?? null) : null);
  }
  // svelte-ignore state_referenced_locally
  let seen = edits;
  $effect(() => {
    if (edits === seen) return;
    seen = edits;
    untrack(() => void loadPrinciples());
  });
  const entriesOf = (row: PrincipleRow): Entry[] => standingEntries(row, strengths.get(row.principle.id) ?? 'must', {
    handle: () => handle,
    open: (next) => {
      openedFrom = row.principle.id;
      form = next;
    },
    act: (run) => void run().then((got) => {
      error = got.error;
      if (got.error === null) onchanged?.('principles');
    }),
    read: (refused) => (error = refused),
  });
  /** The form was closed: the focus goes back to the row it was opened from. */
  async function closeForm(): Promise<void> {
    form = null;
    await tick();
    host?.querySelector<HTMLElement>(`[data-principle="${openedFrom}"] [aria-haspopup]`)?.focus();
  }

  async function removeRelation(relation: string): Promise<void> {
    const got = outcome(await handle.call('register.delete', { id: relation }));
    error = got.error;
    if (got.error !== null) return;
    await load();
    onchanged?.('relations');
  }
  async function removeElement(): Promise<void> {
    const got = outcome(await handle.call('register.delete', { id }));
    error = got.error;
    confirming = false;
    if (got.error === null) onchanged?.('deleted');
  }
  const source = (p: Provenance): string =>
    p.source === 'connector' ? t('register-source-connector', { name: p.name }) : t(`register-source-${kebab(p.source)}`);
  const CORE = ['description', 'subtype', 'owner_note', 'criticality', 'radar_ring', 'radar_quadrant', 'radar_note',
    'maturity_current', 'maturity_target', 'maturity_assessed_on', 'maturity_note',
    'business_fit', 'technical_fit', 'fit_assessed_on', 'fit_note', 'start', 'end'] as const;
  /** Where LeanIX is the source; the shared tier has none. */
  const fromLeanix = $derived(tier === 'local' ? (detail?.sources ?? []).filter((s) => s.connector === 'leanix') : []);
  /** Longer than about three lines of the card: it is folded. */
  const isLong = (words: string): boolean => words.length > 240 || words.split('\n').length > 3;
  const differsWords = (field: string): string => {
    const name = sourceFieldLabel(field);
    // Within the sentence in English; the other languages quote the label.
    return t('register-leanix-differs', { field: i18n.locale.startsWith('en') ? name.toLowerCase() : name });
  };
  const shown = (value: unknown): string => (typeof value === 'string' ? value : JSON.stringify(value));

  let related = $state<HTMLUListElement | null>(null);
  $effect(() => {
    if (relatedTo !== null && detail?.element.element.id === id) related?.querySelector<HTMLElement>('.related')?.focus();
  });
</script>

<section class="element-card" aria-labelledby="register-card-heading" data-widget="element-card" bind:this={host}>
  {#if detail}
    {@const e = detail.element.element}
    <WidgetHeader id="register-card-heading" title={e.name} {tier}>
      {#snippet controls()}
        {#if editable}<button type="button" class="icon-button" aria-label={t('register-edit-element')} title={t('register-edit-element')} onclick={() => onedit?.(e.id)}><Icon name="edit" /></button>{/if}
        <div class="menu-host">
          <button type="button" class="icon-button" aria-label={t('register-card-menu')} title={t('register-card-menu')} aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" /></button>
          {#if menuOpen}
            <div role="menu">
              {#if editable}
                <button type="button" role="menuitem" onclick={() => { menuOpen = false; onedit?.(e.id); }}>{t('register-edit-element')}</button>
                <button type="button" role="menuitem" onclick={() => { menuOpen = false; adding = true; }}>{t('register-add-relation')}</button>
              {/if}
              <button type="button" role="menuitem" onclick={() => { menuOpen = false; ondependencies?.(e.id, e.name); }}>{t('register-show-dependencies')}</button>
              {#if editable}<button type="button" role="menuitem" onclick={() => { menuOpen = false; confirming = true; }}>{t('register-delete-element')}</button>{/if}
            </div>
          {/if}
        </div>
        {#if onclose}<button type="button" class="icon-button" aria-label={t('register-card-close')} title={t('register-card-close')} onclick={onclose}><Icon name="remove" /></button>{/if}
      {/snippet}
    </WidgetHeader>
    <p class="hint">{t(`register-type-${kebab(e.core_type)}`)} · {t(`register-status-${kebab(e.status)}`)} · {t('register-card-provenance', { source: source(e.provenance ?? { source: 'local' }) })}</p>
    {#if confirming}
      <div class="confirm" role="alertdialog" aria-label={t('register-delete-ask', { name: e.name })}>
        <p>{t('register-delete-ask', { name: e.name })}</p>
        <p class="hint">{t('register-delete-links', { count: detail.relations.length })}</p>
        <div class="actions">
          <button type="button" class="danger small" onclick={() => void removeElement()}>{t('register-delete-confirm')}</button>
          <button type="button" class="small" onclick={() => (confirming = false)}>{t('register-form-cancel')}</button>
        </div>
      </div>
    {/if}
    {#if adding}<RelationForm {handle} element={e} onclose={() => (adding = false)} onsaved={() => { adding = false; void load(); onchanged?.('relations'); }} />{/if}
    <h4>{t('register-card-fields')}</h4>
    <dl>
      {#each CORE as field (field)}
        {@const value = fieldWords(field, e[field])}
        {#if value !== null}
          <dt>{t(`register-field-${kebab(field)}`)}</dt>
          <dd>{value}</dd>
        {/if}
      {/each}
    </dl>
    {#if Object.keys(e.extra ?? {}).length > 0}
      <h4>{t('register-card-extra')}</h4>
      <dl>
        {#each Object.entries(e.extra ?? {}) as [key, value] (key)}
          <dt>{key}</dt>
          <dd>{shown(value.value)}</dd>
        {/each}
      </dl>
    {/if}
    {#if (e.lifecycle ?? []).length > 0}
      <h4>{t('register-card-lifecycle')}</h4>
      <ol class="phases">
        {#each e.lifecycle ?? [] as p (p.phase)}<li>{t(`register-phase-${kebab(p.phase)}`)} {p.start}</li>{/each}
      </ol>
    {/if}
    {#each fromLeanix as s (s.scope)}
      <div class="source" data-testid="card-leanix">
        <p>{t('register-leanix-from', { date: dayWords(s.read_at) })}</p>
        {#each s.differs as d (d.field)}
          {@const theirs = sourceValue(d.field, d.theirs)}
          {#if isLong(theirs)}<details><summary>{differsWords(d.field)}</summary><p class="value">{theirs}</p></details>
          {:else}<p>{differsWords(d.field)} <span class="value">{theirs}</span></p>{/if}
        {/each}
      </div>
    {/each}
    {#if detail.relations.length > 0}
      <h4>{t('register-card-relations')}</h4>
      <ul class="relations" bind:this={related}>
        {#each detail.relations as r (r.relation.id)}
          {@const other = r.relation.from === e.id ? r.relation.to : r.relation.from}
          {@const chosen = other === relatedTo?.id}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (only -1: a matrix cell moves the focus here) -->
          <li class:related={chosen} tabindex={chosen ? -1 : undefined}><span>{kindWords([r.relation.kind])} · {#if onopen}<button type="button" class="link" onclick={() => onopen(other)}>{chosen ? relatedTo?.name : (names.get(other) ?? other)}</button>{:else}{chosen ? relatedTo?.name : (names.get(other) ?? other)}{/if}</span>{#if editable}<button type="button" class="icon-button remove" aria-label={t('register-relation-remove', { name: names.get(other) ?? other })} title={t('register-relation-remove', { name: names.get(other) ?? other })} onclick={() => void removeRelation(r.relation.id)}><Icon name="remove" /></button>{/if}</li>
        {/each}
      </ul>
    {/if}
    {#if stands.length > 0}
      <h4>{t('register-card-principles')}</h4>
      <ul class="stands" data-testid="card-principles">
        {#each stands as row (row.principle.id)}
          {@const said = standingWords(row)}
          {@const reason = reasonOf(row)}
          <li data-principle={row.principle.id} data-result={row.result}>
            <span><strong>{row.principle.name}</strong> · {said.result}{#each said.also as one (one)}<small>{one}</small>{/each}{#if reason !== ''}<small>{reason}</small>{/if}</span>
            {#if editable}<PlanningMenu name={row.principle.name} entries={entriesOf(row)} />{/if}
          </li>
        {/each}
      </ul>
      {#if form !== null}<StandingForm {handle} {form} onclose={() => void closeForm()} onsaved={() => { form = null; onchanged?.('principles'); }} />{/if}
    {/if}
    {#if serving.length > 0}
      <h4>{t('register-card-serving')}</h4>
      <ul class="stands" data-testid="card-serving">
        {#each serving as p (p.id)}<li data-principle={p.id}><span><strong>{p.name}</strong> · {t(`register-principle-strength-${p.strength ?? 'must'}`)} · {t(`register-principle-state-${p.state ?? 'draft'}`)}</span></li>{/each}
      </ul>
    {/if}
    <DepartureList rows={changes?.rows ?? []} truncated={changes?.truncated} />
    <ErrorLine error={unread} onretry={() => void loadPrinciples()} />
    {#if (e.external_links ?? []).length > 0}
      <h4>{t('register-card-links')}</h4>
      <ul>
        {#each e.external_links ?? [] as l (l.connector + l.scope)}<li>{l.connector} · {l.external_id}</li>{/each}
      </ul>
    {/if}
  {/if}
  <ErrorLine {error} onretry={() => void load()} />
</section>

<style>
  dl {
    margin: 0;
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-04) var(--space-md);
  }
  dt {
    color: var(--color-text-muted);
  }
  dd {
    margin: 0;
  }
  .source p {
    margin: var(--space-04) 0 0;
  }
  .value {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .related {
    background: var(--color-accent-soft);
  }
  .hint {
    color: var(--color-text-muted);
  }
  h4 {
    margin: var(--space-sm) 0 0;
  }
  .relations,
  .stands {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .relations li,
  .stands li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-sm);
    min-block-size: 32px;
    border-block-end: 1px solid var(--color-line);
  }
  .stands small {
    display: block;
    color: var(--color-text-muted);
    font-size: 13px;
  }
  .remove {
    min-block-size: 28px;
    block-size: 28px;
    inline-size: 28px;
    padding: 0;
    border-color: transparent;
    color: var(--color-text-muted);
  }
  .remove:hover {
    border-color: var(--color-border-control);
    color: var(--color-danger);
  }
  .confirm {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    padding: var(--space-14);
    border-radius: var(--radius-md);
    background: var(--color-danger-soft);
  }
  .confirm p {
    margin: 0;
  }
  .actions {
    display: flex;
    gap: var(--space-sm);
  }
  [role='menu'] button {
    white-space: nowrap;
    text-align: start;
  }
  .menu-host {
    position: relative;
  }
  [role='menu'] {
    position: absolute;
    right: 0;
    display: flex;
    flex-direction: column;
    background: var(--color-surface);
    border: 1px solid var(--color-line);
    z-index: 2;
  }
</style>
