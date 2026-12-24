<script lang="ts">
  // Change set review (SM-RG-2, SM-RG-3): the local changes before a publish, every one selected, with a
  // message field and **Publish N changes**. A refusal lists the items someone else changed, with **Pull
  // from the team server**. An item that needs a choice offers Keep mine, Take theirs and Edit per field.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-3
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Choice, ElementOut, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { everything, kebab, outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    /** The fields of each item that needs a choice, by item id. */
    // SPEC-GAP-UI-1: `register.get` does not return the other side of a conflict, so the screen cannot
    // list the differing fields itself; the caller names them.
    conflicts?: Readonly<Record<string, readonly string[]>>;
    onpublished?: () => void;
    onpull?: () => void;
  }
  let { handle, tier, conflicts = {}, onpublished, onpull }: Props = $props();

  let changes = $state<ElementOut[]>([]);
  let chosen = $state(new Set<string>());
  let message = $state('');
  let error = $state<ServiceError | null>(null);
  let refused = $state<string[] | null>(null);
  let busy = $state(false);
  /** The field being edited, as `<item id>|<field>`, and its text. */
  let editing = $state<string | null>(null);
  let edited = $state('');

  async function load(): Promise<void> {
    const got = outcome(await handle.call('register.search', { ...everything('local'), states: ['new', 'edited', 'deleted', 'conflicting'] }));
    changes = got.value?.items ?? [];
    chosen = new Set(changes.filter((c) => c.meta?.state !== 'conflicting').map((c) => c.element.id));
    error = got.error;
  }
  $effect(() => {
    void load();
  });

  function toggle(id: string, on: boolean): void {
    const next = new Set(chosen);
    if (on) next.add(id);
    else next.delete(id);
    chosen = next;
  }

  async function publish(): Promise<void> {
    busy = true;
    const got = outcome(await handle.call('register.publish', { items: [...chosen], message: message.trim() }));
    busy = false;
    error = got.error;
    if (got.value?.outcome === 'refused') refused = got.value.conflicts;
    else if (got.value !== null) onpublished?.();
  }

  async function resolve(id: string, field: string, choice: Choice): Promise<void> {
    const got = outcome(await handle.call('register.resolve', { id, choices: [{ field, choice }] }));
    error = got.error;
    if (got.value !== null) await load();
  }
  const names = $derived(new Map(changes.map((c) => [c.element.id, c.element.name])));
</script>

<section class="change-set" aria-labelledby="register-review-heading" data-widget="change-set-review">
  <WidgetHeader id="register-review-heading" title={t('register-review')} {tier} />
  {#if changes.length === 0}
    <p class="hint">{t('register-review-none')}</p>
  {:else}
    <ul>
      {#each changes as c (c.element.id)}
        <li>
          <label><input type="checkbox" checked={chosen.has(c.element.id)} disabled={c.meta?.state === 'conflicting'} onchange={(e) => toggle(c.element.id, e.currentTarget.checked)} />
            {c.element.name} · {t(`register-state-${kebab(c.meta?.state ?? 'new')}`)}</label>
          {#if c.meta?.state === 'conflicting'}
            {#each conflicts[c.element.id] ?? [] as field (field)}
              <div class="choice" role="group" aria-label={field}>
                <span>{field}</span>
                <button type="button" onclick={() => void resolve(c.element.id, field, { choice: 'keep_mine' })}>{t('register-keep-mine')}</button>
                <button type="button" onclick={() => void resolve(c.element.id, field, { choice: 'take_theirs' })}>{t('register-take-theirs')}</button>
                <button type="button" onclick={() => { editing = `${c.element.id}|${field}`; edited = ''; }}>{t('register-edit')}</button>
                {#if editing === `${c.element.id}|${field}`}
                  <input type="text" aria-label={field} bind:value={edited} onkeydown={(e) => { if (e.key === 'Enter') { editing = null; void resolve(c.element.id, field, { choice: 'edit', value: edited }); } }} />
                {/if}
              </div>
            {/each}
          {/if}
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
</section>

<style>
  ul {
    list-style: none;
    padding: 0;
  }
  .choice {
    display: flex;
    gap: var(--space-sm);
    margin-left: var(--space-lg);
  }
  .hint {
    color: var(--color-text-muted);
  }
</style>
