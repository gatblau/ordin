<script lang="ts">
  // The shared items that could not be read (SM-RG-67): each by its name, or its file when none is known, with
  // why. Nothing is repaired here: changing the item and publishing it puts a good one in its place.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-67
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { LeftOutItem } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { codeWords, outcome, type RegisterHandle } from './register-model';

  let { handle, onclose }: { handle: RegisterHandle; onclose: () => void } = $props();
  let items = $state.raw<LeftOutItem[] | null>(null);
  let error = $state<ServiceError | null>(null);
  let heading = $state<HTMLElement | null>(null);
  async function load(): Promise<void> {
    const got = outcome(await handle.call('register.left_out', {}));
    items = got.value;
    error = got.error;
  }
  onMount(() => {
    heading?.focus();
    void load();
  });
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && !e.defaultPrevented) onclose(); }} />

<section class="unread" aria-labelledby="register-unread-heading" data-testid="unread-items">
  <button type="button" class="link back" onclick={onclose}>{t('register-unread-back')}</button>
  <h3 id="register-unread-heading" bind:this={heading} tabindex="-1">{t('register-unread-title')}</h3>
  <ErrorLine {error} onretry={() => void load()} />
  {#if items !== null}
    <div class="scroll">
      <table>
        <thead><tr><th scope="col">{t('register-col-name')}</th><th scope="col">{t('register-unread-why')}</th></tr></thead>
        <tbody>{#each items as one (one.path)}<tr><th scope="row">{one.name ?? one.path}</th><td>{codeWords(one.code)}</td></tr>{/each}</tbody>
      </table>
    </div>
  {/if}
  <p class="hint">{t('register-unread-hint')}</p>
</section>

<style>
  .unread {
    display: flex;
    flex-direction: column;
    align-items: start;
    gap: var(--space-sm);
  }
  h3,
  p {
    margin: 0;
  }
  h3:focus {
    outline: none;
  }
  .scroll {
    overflow-x: auto;
    max-inline-size: 100%;
  }
  table {
    border-collapse: collapse;
    font-size: 14px;
  }
  th,
  td {
    text-align: start;
    vertical-align: top;
    overflow-wrap: anywhere;
    padding: var(--space-06) var(--space-sm);
    border-block-end: 1px solid var(--color-line);
  }
</style>
