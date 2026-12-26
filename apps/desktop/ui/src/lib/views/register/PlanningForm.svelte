<script lang="ts">
  // The frame of every target and pattern form (SM-RG-16): **Save** and **Cancel** at the top left
  // (UX-A59), the title, a refusal in its own words with the typed text kept, then the fields.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  import { onMount, type Snippet } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  // spec: ordin-desktop/components/ScreensModule#SM-IB-1
  import SaveButtons from '../SaveButtons.svelte';

  interface Props {
    title: string;
    /** Whether what is typed can be saved. */
    ready: boolean;
    /** The button's words when it does something else than save. */
    verb?: string;
    /** Saves; the refusal, `null` when it was saved, or `stay` when the person closed the file chooser. */
    save: () => Promise<ServiceError | null | 'stay'>;
    onclose: () => void;
    onsaved: () => void;
    children: Snippet;
  }
  let { title, ready, verb, save, onclose, onsaved, children }: Props = $props();
  let error = $state<ServiceError | null>(null);
  let saving = $state(false);
  let form = $state<HTMLFormElement | null>(null);
  const id = `register-planning-${Math.random().toString(36).slice(2)}`;

  onMount(() => queueMicrotask(() => form?.querySelector<HTMLElement>('.fields :is(input, select, textarea):not(:disabled)')?.focus()));
  async function submit(): Promise<void> {
    if (saving || !ready) return;
    saving = true;
    const got = await save();
    saving = false;
    error = got === 'stay' ? null : got;
    if (got === null) onsaved();
  }
</script>

<form class="planning-form" data-testid="planning-form" aria-labelledby={id} bind:this={form} onsubmit={(e) => { e.preventDefault(); if (verb !== undefined) void submit(); }}>
  <div class="bar">
    {#if verb === undefined}
      <SaveButtons verb={t('register-form-save')} blocked={!ready} {saving} onsave={submit} oncancel={onclose} />
    {:else}
      <button type="submit" data-default="true" disabled={!ready || saving}>{verb}</button>
      <button type="button" onclick={onclose}>{t('register-form-cancel')}</button>
    {/if}
    <h3 {id}>{title}</h3>
  </div>
  <ErrorLine {error} />
  <div class="fields">{@render children()}</div>
</form>

<style>
  .planning-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
    background: var(--color-surface);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-lg);
    padding: var(--space-md);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    align-items: center;
  }
  .bar h3 {
    margin: 0 0 0 var(--space-sm);
  }
  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 14rem), 1fr));
    gap: var(--space-14) var(--space-md);
    align-items: start;
  }
  .fields :global(label.field) {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
    color: var(--color-text-muted);
    min-inline-size: 0;
  }
  .fields :global(label.field > *) {
    font-size: 14px;
    color: var(--color-text);
    inline-size: 100%;
    box-sizing: border-box;
  }
  .fields :global(label.field > select),
  .fields :global(label.field > input) {
    block-size: 36px;
  }
  .fields :global(label.field > select) {
    appearance: none;
    padding-inline: var(--space-sm) 1.75rem;
    background:
      linear-gradient(45deg, transparent 50%, currentColor 50%) right 0.85rem center / 5px 5px no-repeat,
      linear-gradient(-45deg, transparent 50%, currentColor 50%) right 0.55rem center / 5px 5px no-repeat,
      var(--color-background);
  }
  .fields :global(.wide) {
    grid-column: 1 / -1;
  }
  .fields :global(.hint) {
    margin: 0;
    color: var(--color-text-muted);
    font-size: 14px;
  }
</style>
