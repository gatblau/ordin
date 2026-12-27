<script lang="ts">
  // **Delete…** of a whole register (SM-RG-37): what would go, who uses it, a way to export first, and its
  // name typed to confirm. The register deletes only what it counted, so changed numbers come back here.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-37
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { BackendHandle } from '../../backend/backend';
  import type { RegisterContents, RegisterSummary } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import ExportForm from './ExportForm.svelte';
  import { countWords, outcome, registerAt } from './register-model';
  import { workspaceWords } from './registers.svelte';

  interface Props {
    handle: BackendHandle;
    register: RegisterSummary;
    workspaces: readonly { id: string; name: string }[];
    onclose: () => void;
    ondeleted: () => void;
  }
  let { handle, register, workspaces, onclose, ondeleted }: Props = $props();
  let contents = $state.raw<RegisterContents | null>(null);
  let error = $state<ServiceError | null>(null);
  let stale = $state(false);
  let busy = $state(false);
  let typed = $state('');
  let exporting = $state(false);
  let exported = $state('');
  let heading = $state<HTMLElement | null>(null);

  onMount(() => {
    heading?.focus();
    void load();
  });
  async function load(): Promise<void> {
    const got = outcome(await handle.call('register.contents', { register: register.id }));
    contents = got.value;
    error = got.error;
  }
  async function remove(): Promise<void> {
    if (contents === null || busy) return;
    busy = true;
    const got = outcome(await handle.call('register.delete_register', { register: register.id, expect: contents }));
    busy = false;
    if (got.error === null) return ondeleted();
    if (got.error.code !== 'RGS_VERSION_STALE') {
      error = got.error;
      return;
    }
    typed = '';
    stale = true;
    await load();
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key !== 'Escape' || e.defaultPrevented) return; if (exporting) exporting = false; else onclose(); }} />

<section class="delete-register" aria-labelledby="register-delete-register-heading" data-testid="delete-register">
  <div class="bar">
    <button type="button" class="danger" disabled={contents === null || busy || typed.trim() !== register.name} onclick={() => void remove()}>{t('register-delete-register-verb')}</button>
    <button type="button" onclick={onclose}>{t('register-form-cancel')}</button>
    <h3 id="register-delete-register-heading" bind:this={heading} tabindex="-1">{t('register-delete-register-title', { name: register.name })}</h3>
  </div>
  <ErrorLine {error} onretry={() => void load()} />
  <div role="status">
    {#if stale}<p>{t('register-delete-stale')}</p>{/if}
    {#if contents !== null}
      <p><strong>{countWords(contents)}</strong></p>
      {#if contents.main_of.length > 0}<p>{t('register-used-in', { workspaces: workspaceWords(contents.main_of, workspaces) })}</p>{/if}
      {#if contents.shown_in.length > 0}<p>{t('register-shown-in', { workspaces: workspaceWords(contents.shown_in, workspaces) })}</p>{/if}
      {#if contents.unpublished > 0}<p>{t('register-delete-register-unpublished', { count: contents.unpublished })}</p>{/if}
    {/if}
  </div>
  {#if register.team}<p class="hint">{t('register-delete-register-team')}</p>{/if}
  {#if exporting}<ExportForm handle={registerAt(handle, { in: 'named', register: register.id })} tier="local" onclose={() => (exporting = false)} onsaved={(words) => { exported = words; exporting = false; }} />
  {:else}<p><button type="button" onclick={() => (exporting = true)}>{t('register-delete-export')}</button> <span role="status">{exported}</span></p>{/if}
  <label>{t('register-delete-register-type', { name: register.name })} <input type="text" autocomplete="off" data-field="typed" bind:value={typed} /></label>
</section>

<style>
  .delete-register {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  .delete-register p {
    margin: 0;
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
  .bar h3:focus {
    outline: none;
  }
  .hint {
    color: var(--color-text-muted);
  }
</style>
