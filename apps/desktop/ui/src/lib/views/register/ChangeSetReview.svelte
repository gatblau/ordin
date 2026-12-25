<script lang="ts">
  // Change set review (SM-RG-2, SM-RG-3): the local changes before a publish, every one selected, with a
  // message field and **Publish N changes**. A refusal lists the items someone else changed, with **Pull
  // from the team server**. An item that needs a choice offers Keep mine, Take theirs and Edit per field;
  // its choices are sent together once every field has one.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-3
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Choice, ConflictOut, ElementDetail, ElementOut, ElementPage, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { everything, kebab, outcome, valueWords } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    onpublished?: () => void;
    onresolved?: () => void;
    onpull?: () => void;
  }
  let { handle, tier, onpublished, onresolved, onpull }: Props = $props();

  /** An item, or a link of it, with the other side of its conflict. */
  interface Waiting {
    id: string;
    /** The element it is listed under. */
    under: string;
    /** The kind of a link; `null` for the element itself. */
    link: string | null;
    mine: Record<string, unknown>;
    conflict: ConflictOut;
  }

  let loaded = $state(false);
  let changes = $state.raw<ElementOut[]>([]);
  let waiting = $state.raw<Waiting[]>([]);
  /** Conflicts no element here carries: a field two people declared differently. */
  let declarations = $state(0);
  let chosen = $state.raw(new Set<string>());
  let message = $state('');
  let error = $state<ServiceError | null>(null);
  let refused = $state<string[] | null>(null);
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

  async function load(): Promise<void> {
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
    const status = outcome(await handle.call('register.status', {}));
    declarations = Math.max(0, (status.value?.conflicts ?? 0) - found.length);
    const blocked = new Set(found.map((w) => w.under));
    waiting = found;
    choices = new Map();
    changes = listed;
    chosen = new Set(listed.map((c) => c.element.id).filter((id) => !blocked.has(id)));
    loaded = true;
  }
  $effect(() => {
    void load();
  });

  const blocked = $derived(new Set(waiting.map((w) => w.under)));
  const names = $derived(new Map(changes.map((c) => [c.element.id, c.element.name])));

  function toggle(id: string, on: boolean): void {
    const next = new Set(chosen);
    if (on) next.add(id);
    else next.delete(id);
    chosen = next;
  }

  /** The chosen elements and their changed links; a link to a new element that stays behind stays too. */
  async function narrowed(): Promise<string[]> {
    const left = new Set(changes.filter((c) => c.meta?.state === 'new' && !chosen.has(c.element.id)).map((c) => c.element.id));
    const ids: string[] = [];
    for (const c of changes) {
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

  async function publish(): Promise<void> {
    busy = true;
    refused = null;
    const whole = chosen.size === changes.length;
    const input = whole ? { message: message.trim() } : { items: await narrowed(), message: message.trim() };
    const got = outcome(await handle.call('register.publish', input));
    busy = false;
    error = got.error;
    if (got.value?.outcome === 'refused') refused = got.value.conflicts;
    else if (got.value !== null) onpublished?.();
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
    const got = outcome(await handle.call('register.resolve', { id: item.id, choices: made }));
    if (got.error !== null) {
      error = got.error;
      return;
    }
    await load();
    onresolved?.();
  }
  const theirs = (item: Waiting, field: string): unknown => (item.conflict.theirs as Record<string, unknown> | null)?.[field];
  // Only text can be typed here; a list or a set of dates is changed on the item itself, after a choice.
  const typed = (item: Waiting, field: string): boolean => field !== 'deleted' && typeof (item.mine[field] ?? theirs(item, field)) === 'string';
  const made = (item: Waiting, field: string): Choice['choice'] | undefined => choices.get(keyOf(item, field))?.choice;
  const stateWords = (c: ElementOut): string =>
    c.meta?.state === 'clean' ? t('register-state-links') : t(`register-state-${kebab(c.meta?.state ?? 'new')}`);
</script>

<section class="change-set" aria-labelledby="register-review-heading" data-widget="change-set-review">
  <WidgetHeader id="register-review-heading" title={t('register-review')} {tier} />
  {#if declarations > 0}<p class="hint">{t('register-declaration-conflict')}</p>{/if}
  {#if loaded && changes.length === 0}
    <p class="hint">{t('register-review-none')}</p>
  {:else if loaded}
    <ul>
      {#each changes as c (c.element.id)}
        <li>
          <label><input type="checkbox" checked={chosen.has(c.element.id)} disabled={blocked.has(c.element.id)} onchange={(e) => toggle(c.element.id, e.currentTarget.checked)} />
            {c.element.name} · {stateWords(c)}</label>
          {#each waiting.filter((w) => w.under === c.element.id) as item (item.id)}
            {#each item.conflict.fields as field (field)}
              {@const label = field === 'deleted' ? t('register-conflict-deleted') : item.link === null ? field : t('register-conflict-link', { kind: item.link, field })}
              <div class="choice" role="group" aria-label={label}>
                <span class="field">{label}</span>
                {#if field !== 'deleted'}
                  <span>{t('register-conflict-mine', { value: valueWords(item.mine[field]) })}</span>
                  <span>{t('register-conflict-theirs', { value: valueWords(theirs(item, field)) })}</span>
                {/if}
                <button type="button" aria-pressed={made(item, field) === 'keep_mine'} onclick={() => void choose(item, field, { choice: 'keep_mine' })}>{t('register-keep-mine')}</button>
                <button type="button" aria-pressed={made(item, field) === 'take_theirs'} onclick={() => void choose(item, field, { choice: 'take_theirs' })}>{t('register-take-theirs')}</button>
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
    <label class="message">{t('register-review-message')} <input type="text" maxlength="500" bind:value={message} /></label>
    <button type="button" data-default="true" disabled={busy || chosen.size === 0 || message.trim() === ''} onclick={() => void publish()}>{t('register-publish-count', { count: chosen.size })}</button>
  {/if}
  {#if refused !== null}
    <div class="refused" role="alert">
      <p>{t('register-refused', { count: refused.length })}</p>
      <ul>{#each refused as id (id)}<li>{names.get(id) ?? id}</li>{/each}</ul>
      <button type="button" onclick={() => onpull?.()}>{t('register-pull')}</button>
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
