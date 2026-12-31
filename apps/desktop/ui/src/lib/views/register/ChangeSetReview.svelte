<script lang="ts">
  // Change set review (SM-RG-2, SM-RG-3): the local changes before a publish, every one selected, with a
  // message field and **Publish N changes**. A refusal names the items the team changed, each with its choices
  // below, and those that break a rule, each opening where it can be mended (SM-RG-66). An item that needs a choice offers Keep mine, Take theirs and Edit per field;
  // its choices are sent together once every field has one. Targets, patterns and what is under them are
  // listed after the elements, each by its kind and name.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-3
  // spec: ordin-desktop/components/ScreensModule#SM-RG-20
  // spec: ordin-desktop/components/ScreensModule#SM-RG-66
  import { t } from '../../i18n/fluent';
  import type { Choice, ConflictOut, DraftState, ElementDetail, ElementOut, ElementPage, ItemMeta, PlanningOut, PublishProblem, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { namesOf, PLANNING_KINDS, planningOf } from './planning-model';
  import { codeWords, everything, kebab, outcome, type RegisterHandle, type RegisterView, valueWords } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: RegisterHandle;
    tier: Tier;
    /** Whether there is a place to publish to, and the person may; without it the changes are only shown. */
    connected?: boolean;
    onpublished?: () => void;
    onresolved?: () => void;
    onpull?: () => void;
    /** Opens an element's card. */
    onopen?: (id: string) => void;
    /** Opens a target, a pattern or a principle on its screen. */
    onrecord?: (view: RegisterView, id: string) => void;
  }
  let { handle, tier, connected = true, onpublished, onresolved, onpull, onopen, onrecord }: Props = $props();

  /** An item, or a link of it, with the other side of its conflict. */
  interface Waiting {
    id: string;
    /** The element it is listed under. */
    under: string;
    /** The kind of a link; `null` for the element itself. */
    link: string | null;
    mine: Record<string, unknown>;
    conflict: ConflictOut;
    /** A target, a pattern or a record under one; its choices go by a command of their own. */
    planning?: boolean;
  }
  /** One line of the review: an element, or a planning record by its kind and name. */
  interface Listed {
    id: string;
    name: string;
    state: ItemMeta['state'];
    planning: boolean;
    /** Where a planning record opens: its target, pattern or principle. */
    at?: { view: RegisterView; id: string } | null;
  }

  let loaded = $state(false);
  let elements = $state.raw<ElementOut[]>([]);
  let changes = $state.raw<Listed[]>([]);
  /** The names behind the ids a planning record holds. */
  let known = $state.raw<ReadonlyMap<string, string>>(new Map());
  let waiting = $state.raw<Waiting[]>([]);
  /** Conflicts no element here carries: a field two people declared differently. */
  let declarations = $state(0);
  /** Every change that waits, links included. */
  let waitingToGo = $state(0);
  let chosen = $state.raw(new Set<string>());
  let message = $state('');
  let error = $state<ServiceError | null>(null);
  /** What stopped the last publish; `behind` when what others published is not here yet. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-66
  let refused = $state.raw<{ conflicts: string[]; problems: PublishProblem[]; behind: boolean } | null>(null);
  /** Changed items whose shared file cannot be read: a publish replaces it. */
  let replaces = $state.raw<ReadonlySet<string>>(new Set());
  let busy = $state(false);
  /** The choices made so far, by `<item id>|<field>`. */
  let choices = $state.raw<ReadonlyMap<string, Choice>>(new Map());
  let editing = $state<string | null>(null);
  let edited = $state('');

  const PAGE = 200;
  async function all(states: SearchRequest['states']): Promise<ElementOut[]> {
    const items: ElementOut[] = [];
    let cursor: string | null = null;
    do {
      const search: SearchRequest = { ...everything('local'), states, limit: PAGE, ...(cursor === null ? {} : { cursor }) };
      const got: { value: ElementPage | null; error: ServiceError | null } = outcome(await handle.call('register.search', search));
      if (got.value === null) {
        error = got.error;
        break;
      }
      items.push(...got.value.items);
      cursor = got.value.next_cursor ?? null;
    } while (cursor !== null);
    return items;
  }
  const detail = async (id: string): Promise<ElementDetail | null> => {
    const got = outcome(await handle.call('register.get', { tier: 'local', id }));
    if (got.error !== null) error = got.error;
    return got.value;
  };

  const CHANGED: DraftState[] = ['new', 'edited', 'deleted', 'conflicting'];
  const ID = /[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}/g;
  /** The changed planning records, named by kind, and those that need a choice. */
  async function plans(): Promise<{ listed: Listed[]; waiting: Waiting[] }> {
    const kinds = await Promise.all(PLANNING_KINDS.map((kind) => planningOf(handle, 'local', kind, { states: CHANGED })));
    const failed = kinds.find((k) => k.error !== null);
    if (failed?.error) error = failed.error;
    const all = kinds.flatMap((k) => k.items);
    const names = new Map<string, string>();
    const learn = async (id: string): Promise<void> => {
      const got = outcome(await handle.call('register.get_planning', { tier: 'local', id })).value;
      const r = got?.record.record;
      if (r !== undefined && 'name' in r) names.set(id, r.name);
      if (r?.kind === 'pattern_following') {
        for (const [one, n] of namesOf(got)) names.set(one, n.name);
        names.set(id, names.get(r.application) ?? '');
      }
    };
    for (const { record: r } of all) if ('name' in r) names.set(r.id, r.name);
    // A following, an exception, a connection and an assessment are called by what they join.
    for (const { record: r } of all) {
      for (const id of r.kind === 'pattern_following' ? [r.id, r.pattern] : r.kind === 'pattern_exception' ? [r.following, r.role] : r.kind === 'pattern_link' ? [r.from, r.to].filter((x) => x !== null && x !== undefined) : r.kind === 'principle_assessment' || r.kind === 'principle_exception' ? [r.principle] : []) {
        if (!names.has(id)) await learn(id);
      }
    }
    const patternOf = new Map(all.flatMap(({ record: r }) => (r.kind === 'pattern_following' ? [[r.id, r.pattern] as const] : [])));
    for (const { record: r } of all) {
      if (r.kind !== 'pattern_exception' || patternOf.has(r.following)) continue;
      const of = outcome(await handle.call('register.get_planning', { tier: 'local', id: r.following })).value?.record.record;
      if (of?.kind === 'pattern_following') patternOf.set(of.id, of.pattern);
    }
    const placeOf = ({ record: r }: PlanningOut): Listed['at'] => {
      if (r.kind === 'target') return { view: 'targets', id: r.id };
      if (r.kind === 'target_line') return { view: 'targets', id: r.target };
      if (r.kind === 'pattern') return { view: 'patterns', id: r.id };
      if (r.kind === 'pattern_exception') return patternOf.has(r.following) ? { view: 'patterns', id: patternOf.get(r.following) ?? '' } : null;
      if (r.kind === 'principle') return { view: 'principles', id: r.id };
      if (r.kind === 'principle_assessment' || r.kind === 'principle_exception') return { view: 'principles', id: r.principle };
      return { view: 'patterns', id: r.pattern };
    };
    const nameOf = ({ record: r }: PlanningOut): string => {
      if (r.kind === 'target_line') return t('register-change-target-line', { outcome: t(`register-outcome-${r.outcome}`), name: r.item_name ?? '' });
      if (r.kind === 'pattern_following') return t('register-change-pattern-following', { application: names.get(r.id) ?? '', pattern: names.get(r.pattern) ?? '' });
      if (r.kind === 'pattern_exception') return t('register-change-pattern-exception', { role: names.get(r.role) ?? '', application: names.get(r.following) ?? '' });
      if (r.kind === 'pattern_link') {
        const end = (role: string | null | undefined): string => (role ? (names.get(role) ?? '') : t('register-block-application-inside'));
        return t('register-change-pattern-link', { from: end(r.from), to: end(r.to) });
      }
      // spec: ordin-desktop/components/RegisterService#RGS-AP-11
      if (r.kind === 'principle_assessment' || r.kind === 'principle_exception') return t(`register-change-${kebab(r.kind)}`, { element: r.element_name ?? '', principle: names.get(r.principle) ?? '' });
      return t(`register-change-${kebab(r.kind)}`, { name: r.name });
    };
    const found: Waiting[] = [];
    for (const one of all.filter((x) => x.meta?.state === 'conflicting')) {
      const id = one.record.id;
      const got = outcome(await handle.call('register.get_planning', { tier: 'local', id })).value;
      if (!got?.conflict) continue;
      for (const [other, n] of namesOf(got)) names.set(other, n.name);
      for (const other of new Set(JSON.stringify(got.conflict.theirs).match(ID) ?? [])) {
        const element = names.has(other) ? null : outcome(await handle.call('register.get', { tier: 'local', id: other })).value;
        if (element !== null) names.set(other, element.element.element.name);
      }
      found.push({ id, under: id, link: null, mine: { ...one.record }, conflict: got.conflict, planning: true });
    }
    known = names;
    return { listed: all.map((x) => ({ id: x.record.id, name: nameOf(x), state: x.meta?.state ?? 'new', planning: true, at: placeOf(x) })), waiting: found };
  }

  /** Reads what waits; `keep` is what stays chosen, everything when it is not given. */
  async function load(keep?: ReadonlySet<string>): Promise<void> {
    error = null;
    const listed = await all(['new', 'edited', 'deleted', 'conflicting']);
    const conflicting = listed.length === 0 ? [] : await all(['conflicting']);
    const found: Waiting[] = [];
    for (const item of conflicting) {
      const one = await detail(item.element.id);
      if (one === null) continue;
      const under = item.element.id;
      if (one.conflict) found.push({ id: under, under, link: null, mine: { ...one.element.element }, conflict: one.conflict });
      for (const r of one.relations) {
        if (r.conflict && r.relation.from === under) found.push({ id: r.relation.id, under, link: r.relation.kind, mine: { ...r.relation }, conflict: r.conflict });
      }
    }
    const planned = await plans();
    found.push(...planned.waiting);
    const status = outcome(await handle.call('register.status', {}));
    waitingToGo = status.value?.changes ?? 0;
    declarations = Math.max(0, (status.value?.conflicts ?? 0) - found.length);
    const unread = (status.value?.shared?.left_out ?? 0) === 0 ? null : outcome(await handle.call('register.left_out', {})).value;
    replaces = new Set((unread ?? []).flatMap((one) => one.path.match(ID) ?? []));
    const blocked = new Set(found.map((w) => w.under));
    waiting = found;
    choices = new Map();
    elements = listed;
    changes = [...listed.map((c) => ({ id: c.element.id, name: c.element.name, state: c.meta?.state ?? 'new', planning: false })), ...planned.listed];
    chosen = new Set(changes.map((c) => c.id).filter((id) => !blocked.has(id) && (keep === undefined || keep.has(id))));
    loaded = true;
  }
  $effect(() => {
    void load();
  });

  const blocked = $derived(new Set(waiting.map((w) => w.under)));
  const names = $derived(new Map(changes.map((c) => [c.id, c.name])));

  function toggle(id: string, on: boolean): void {
    const next = new Set(chosen);
    if (on) next.add(id);
    else next.delete(id);
    chosen = next;
  }

  /** The chosen elements and their changed links; a link to a new element that stays behind stays too. */
  async function narrowed(): Promise<string[]> {
    const left = new Set(elements.filter((c) => c.meta?.state === 'new' && !chosen.has(c.element.id)).map((c) => c.element.id));
    const ids: string[] = changes.filter((c) => c.planning && chosen.has(c.id)).map((c) => c.id);
    for (const c of elements) {
      if (!chosen.has(c.element.id)) continue;
      if (c.meta?.state !== 'clean') ids.push(c.element.id);
      if (c.meta?.state === 'deleted') continue;
      const one = await detail(c.element.id);
      for (const r of one?.relations ?? []) {
        if (r.relation.from === c.element.id && r.meta?.state !== 'clean' && !left.has(r.relation.to)) ids.push(r.relation.id);
      }
    }
    return ids;
  }

  /** The most changes one publish sends; the rest wait for the next. */
  const PART = 2_000;
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  const inParts = $derived(chosen.size === changes.length && waitingToGo > PART);
  async function publish(): Promise<void> {
    busy = true;
    refused = null;
    const whole = chosen.size === changes.length;
    const input = whole ? { message: message.trim() } : { items: await narrowed(), message: message.trim() };
    const got = outcome(await handle.call('register.publish', input));
    busy = false;
    error = got.error;
    if (got.value?.outcome === 'refused') {
      const { conflicts, problems = [] } = got.value;
      // What the team published is in the draft by now, so the review is read again.
      await load(new Set(chosen));
      refused = { conflicts, problems, behind: conflicts.length > 0 && !conflicts.some(waits) };
      onresolved?.();
    } else if (got.value !== null) onpublished?.();
  }
  const waits = (id: string): boolean => waiting.some((w) => w.id === id || w.under === id);
  /** The items of the refusal that still need a choice. */
  const unsettled = $derived((refused?.conflicts ?? []).filter((id) => refused?.behind === true || waits(id)));
  const called = (id: string): string => names.get(id) ?? names.get(waiting.find((w) => w.id === id)?.under ?? '') ?? id;
  let root = $state<HTMLElement | null>(null);
  /** Takes the person to the choices of an item in conflict. */
  function toChoices(id: string): void {
    const under = waiting.find((w) => w.id === id)?.under ?? id;
    const first = root?.querySelector<HTMLElement>(`[data-change="${under}"] .choice button`);
    first?.focus();
    first?.scrollIntoView?.({ block: 'nearest' });
  }
  /** Opens what a refusal names; a link opens the element it is under. */
  async function openItem(id: string): Promise<void> {
    const one = changes.find((c) => c.id === id);
    if (one?.planning) return one.at ? onrecord?.(one.at.view, one.at.id) : undefined;
    if (one !== undefined) return onopen?.(id);
    for (const c of elements) {
      const of = await detail(c.element.id);
      if (of?.relations.some((r) => r.relation.id === id)) return onopen?.(c.element.id);
    }
  }

  const keyOf = (item: Waiting, field: string): string => `${item.id}|${field}`;
  async function choose(item: Waiting, field: string, choice: Choice): Promise<void> {
    editing = null;
    const next = new Map(choices).set(keyOf(item, field), choice);
    choices = next;
    const made = item.conflict.fields.flatMap((f) => {
      const one = next.get(keyOf(item, f));
      return one === undefined ? [] : [{ field: f, choice: one }];
    });
    if (made.length < item.conflict.fields.length) return;
    const got = outcome(await handle.call(item.planning ? 'register.resolve_planning' : 'register.resolve', { id: item.id, choices: made }));
    if (got.error !== null) {
      error = got.error;
      return;
    }
    await load(new Set([...chosen, item.under]));
    onresolved?.();
  }
  const theirs = (item: Waiting, field: string): unknown => (item.conflict.theirs as Record<string, unknown> | null)?.[field];
  // Only text can be typed here; a list or a set of dates is changed on the item itself, after a choice.
  const typed = (item: Waiting, field: string): boolean => field !== 'deleted' && (!item.planning || TYPED.includes(field)) && typeof (item.mine[field] ?? theirs(item, field)) === 'string';
  const made = (item: Waiting, field: string): Choice['choice'] | undefined => choices.get(keyOf(item, field))?.choice;
  const stateWords = (c: Listed): string => (c.state === 'clean' ? t('register-state-links') : t(`register-state-${kebab(c.state)}`));
  const shown = (item: Waiting, value: unknown): string => (item.planning ? valueWords(value).replace(ID, (id) => known.get(id) ?? t('register-reason-gone')) : valueWords(value));
  // What a person types here is one plain text; an id, a date or a fixed choice is changed on the record itself.
  const TYPED = ['name', 'description', 'scope', 'owner_note', 'note', 'reason', 'statement', 'rationale', 'test', 'code'];
  const FIELD: Record<string, string> = {
    name: 'register-col-name', description: 'register-field-description', scope: 'register-target-scope', date: 'register-target-date', state: 'register-target-state', status: 'register-field-status',
    objectives: 'register-target-objectives', leads_to: 'register-target-leads-to', owner_note: 'register-field-owner-note', review_on: 'register-planning-review-on',
    outcome: 'register-line-outcome', item: 'register-line-item', proposed: 'register-line-about-proposed', replacement: 'register-line-replacement', proposed_replacement: 'register-line-replacement',
    wanted_maturity: 'register-line-wanted', done: 'register-line-met', initiatives: 'register-line-initiatives', note: 'register-line-note',
    required: 'register-role-required', expects: 'register-role-expects', approved: 'register-role-approved', family: 'register-family', application: 'register-type-application',
    reason: 'register-exception-reason', ends_on: 'register-exception-ends',
    // spec: ordin-desktop/components/ScreensModule#SM-RG-43
    statement: 'register-principle-statement', area: 'register-principle-area', strength: 'register-principle-strength', code: 'register-principle-code', rationale: 'register-principle-why', implications: 'register-principle-practice',
    test: 'register-principle-test', applies_to: 'register-principle-applies', sources: 'register-principle-sources', patterns: 'register-principle-patterns', clashes: 'register-principle-clashes',
    principle: 'register-principle-one', element: 'register-principle-col-item', result: 'register-principle-col-result', initiative: 'register-principle-exception-initiative',
  };
  /** What a principle calls the fields it shares with a target. */
  const PRINCIPLE: Record<string, string> = { state: 'register-principle-state', objectives: 'register-principle-objectives', initiatives: 'register-principle-initiatives' };
  const fieldLabel = (item: Waiting, field: string): string => (!item.planning || FIELD[field] === undefined ? field : t(PRINCIPLE[field] !== undefined && 'statement' in item.mine ? PRINCIPLE[field] : FIELD[field]));
</script>

<section class="change-set" bind:this={root} aria-labelledby="register-review-heading" data-widget="change-set-review">
  <WidgetHeader id="register-review-heading" title={t('register-review')} {tier} />
  {#if declarations > 0}<p class="hint">{t('register-declaration-conflict')}</p>{/if}
  {#if loaded && changes.length === 0}
    <p class="hint">{t('register-review-none')}</p>
  {:else if loaded}
    <ul>
      {#each changes as c (c.id)}
        <li data-change={c.id}>
          <label><input type="checkbox" checked={chosen.has(c.id)} disabled={blocked.has(c.id)} onchange={(e) => toggle(c.id, e.currentTarget.checked)} />
            {c.name} · {stateWords(c)}</label>
          {#if replaces.has(c.id)}<p class="hint">{t('register-replaces-unreadable')}</p>{/if}
          {#each waiting.filter((w) => w.under === c.id) as item (item.id)}
            {#each item.conflict.fields as field (field)}
              {@const label = field === 'deleted' ? t('register-conflict-deleted') : item.link === null ? fieldLabel(item, field) : t('register-conflict-link', { kind: item.link, field })}
              <div class="choice" role="group" aria-label={label}>
                <span class="field">{label}</span>
                {#if field !== 'deleted'}
                  <span>{t('register-conflict-mine', { value: shown(item, item.mine[field]) })}</span>
                  <span>{t('register-conflict-theirs', { value: shown(item, theirs(item, field)) })}</span>
                {/if}
                <button type="button" aria-pressed={made(item, field) === 'keep_mine'} onclick={() => void choose(item, field, { choice: 'keep_mine' })}>{t('register-keep-mine')}</button>
                <button type="button" aria-pressed={made(item, field) === 'take_theirs'} onclick={() => void choose(item, field, { choice: 'take_theirs' })}>{t(field === 'deleted' && item.conflict.theirs === null ? 'register-take-deletion' : 'register-take-theirs')}</button>
                {#if typed(item, field)}
                  <button type="button" aria-pressed={made(item, field) === 'edit'} onclick={() => { editing = keyOf(item, field); edited = String(item.mine[field] ?? ''); }}>{t('register-edit')}</button>
                  {#if editing === keyOf(item, field)}
                    <input type="text" aria-label={label} bind:value={edited} onkeydown={(e) => { if (e.key === 'Enter') void choose(item, field, { choice: 'edit', value: edited }); }} />
                    <button type="button" onclick={() => void choose(item, field, { choice: 'edit', value: edited })}>{t('register-conflict-use')}</button>
                  {/if}
                {/if}
              </div>
            {/each}
          {/each}
        </li>
      {/each}
    </ul>
    {#if connected}
    {#if inParts}<p class="hint">{t('register-publish-part', { part: PART, total: waitingToGo })}</p>{/if}
    <label class="message">{t('register-review-message')} <input type="text" maxlength="500" bind:value={message} /></label>
    {#if unsettled.length === 0 || refused?.behind}<button type="button" data-default="true" disabled={busy || chosen.size === 0 || message.trim() === ''} onclick={() => void publish()}>{t('register-publish-count', { count: inParts ? PART : chosen.size })}</button>{/if}
    {/if}
  {/if}
  {#if refused !== null && (unsettled.length > 0 || refused.problems.length > 0)}
    <div class="refused" role="alert">
      {#if unsettled.length > 0}
        <p>{t('register-refused', { count: unsettled.length })}</p>
        <ul>{#each unsettled as id (id)}<li>{#if refused.behind}{called(id)}{:else}<button type="button" class="link" onclick={() => toChoices(id)}>{called(id)}</button>{/if}</li>{/each}</ul>
        {#if refused.behind}<button type="button" onclick={() => onpull?.()}>{t('register-pull')}</button>{/if}
      {/if}
      {#if refused.problems.length > 0}
        <p>{t('register-refused-problems')}</p>
        <ul>{#each refused.problems as one (one.id)}<li><button type="button" class="link" onclick={() => void openItem(one.id)}>{one.name}</button> {codeWords(one.code)}</li>{/each}</ul>
      {/if}
    </div>
  {/if}
  <ErrorLine {error} />
  {#if error?.items && error.items.length > 0}
    <ul class="named">{#each error.items as one (one.id)}<li>{names.get(one.id) ?? one.id}</li>{/each}</ul>
  {/if}
</section>

<style>
  ul {
    list-style: none;
    padding: 0;
  }
  .choice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-sm);
    margin: var(--space-06) 0 var(--space-06) var(--space-24);
  }
  .field {
    font-weight: 600;
  }
  .hint {
    color: var(--color-text-muted);
  }
</style>
