<script lang="ts">
  // Several of a list, each with a tick: the objectives of a target, the initiatives of a line, the approved
  // elements of a role. A long list gets a filter; what is ticked stays in view whatever is typed.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  import { t } from '../../i18n/fluent';

  interface Option { id: string; name: string; hint?: string }
  let { label, options, value = $bindable([]), max, disabled = false, field, none = t('register-pick-none'), note = null }: {
    label: string; options: Option[]; value: string[]; max: number; disabled?: boolean; field: string;
    /** What an empty list says. */
    none?: string;
    /** A line under the list. */
    note?: string | null;
  } = $props();
  let filter = $state('');
  const FILTER_FROM = 10;
  const shown = $derived(options.filter((o) => value.includes(o.id) || o.name.toLowerCase().includes(filter.trim().toLowerCase())));
</script>

<fieldset class="pick wide" data-field={field} {disabled}>
  <legend>{label}</legend>
  {#if options.length > FILTER_FROM}<input type="text" aria-label={t('register-filter')} placeholder={t('register-filter')} bind:value={filter} />{/if}
  {#if options.length === 0}<p class="hint">{none}</p>{/if}
  <div class="options">
    {#each shown as o (o.id)}
      <label><input type="checkbox" value={o.id} checked={value.includes(o.id)} disabled={!value.includes(o.id) && value.length >= max} onchange={(e) => (value = e.currentTarget.checked ? [...value, o.id] : value.filter((v) => v !== o.id))} />
        <span>{o.name}{#if o.hint}<span class="note"> · {o.hint}</span>{/if}</span></label>
    {/each}
  </div>
  {#if note !== null}<p class="hint">{note}</p>{/if}
</fieldset>

<style>
  .pick {
    border: 0;
    padding: 0;
    margin: 0;
    min-inline-size: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  legend {
    font-size: 13px;
    color: var(--color-text-muted);
    padding: 0;
  }
  .options {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 16rem), 1fr));
    gap: var(--space-04) var(--space-md);
    max-block-size: 16rem;
    overflow: auto;
  }
  .options label {
    display: flex;
    gap: var(--space-06);
    align-items: baseline;
    font-size: 14px;
  }
  .note {
    color: var(--color-text-muted);
  }
</style>
