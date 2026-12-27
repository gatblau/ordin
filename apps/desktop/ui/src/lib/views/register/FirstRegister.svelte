<script lang="ts">
  // The first time (SM-RG-32): a workspace with no main register asks which one it uses, in place of the
  // view. Nothing is stored until the person answers.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-32
  import { onMount, tick } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { BackendHandle } from '../../backend/backend';
  import type { RegisterSummary } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { outcome } from './register-model';
  import { REGISTER_NAME_MAX, workspaceWords } from './registers.svelte';

  interface Props {
    handle: BackendHandle;
    workspaceId: string;
    workspaces: readonly { id: string; name: string }[];
    registers: RegisterSummary[];
    /** The registers the workspace already shows, which stay shown. */
    shown: string[];
    onchosen: () => void;
  }
  let { handle, workspaceId, workspaces, registers, shown, onchosen }: Props = $props();
  const NEW = 'new';
  // svelte-ignore state_referenced_locally
  let chosen = $state(registers.length === 0 ? NEW : registers.length === 1 ? (registers[0]?.id ?? '') : '');
  // svelte-ignore state_referenced_locally
  let name = $state((workspaces.find((w) => w.id === workspaceId)?.name ?? '').slice(0, REGISTER_NAME_MAX));
  let error = $state<ServiceError | null>(null);
  let busy = $state(false);
  let form = $state<HTMLFormElement | null>(null);
  const ready = $derived(chosen === NEW ? name.trim() !== '' : chosen !== '');

  onMount(async () => {
    await tick();
    (form?.querySelector<HTMLElement>('input:checked') ?? form?.querySelector<HTMLElement>('input'))?.focus();
  });
  async function use(): Promise<void> {
    if (busy || !ready) return;
    busy = true;
    const got = chosen === NEW
      ? outcome(await handle.call('register.create', { name: name.trim(), main_of: workspaceId }))
      : outcome(await handle.call('register.set_workspace', { workspace_id: workspaceId, main: chosen, shown }));
    busy = false;
    error = got.error;
    if (got.error === null) onchosen();
  }
</script>

<form class="first-register" data-testid="first-register" aria-labelledby="register-first-heading" bind:this={form} onsubmit={(e) => { e.preventDefault(); void use(); }}>
  <h3 id="register-first-heading">{t('register-first-question')}</h3>
  <p>{t('register-first-hint')}</p>
  <ErrorLine {error} />
  <fieldset aria-labelledby="register-first-heading">
    {#each registers as r (r.id)}
      <label><input type="radio" name="register" value={r.id} bind:group={chosen} />
        <span>{r.name}<small>{t('register-elements', { count: r.elements })}{#if r.main_of.length > 0}{' · '}{t('register-used-in', { workspaces: workspaceWords(r.main_of, workspaces) })}{/if}</small></span></label>
    {/each}
    <label><input type="radio" name="register" value={NEW} bind:group={chosen} /> <span>{t('register-first-new')}</span></label>
    {#if chosen === NEW}<label class="name">{t('register-col-name')} <input type="text" maxlength={REGISTER_NAME_MAX} required data-field="name" bind:value={name} /></label>{/if}
  </fieldset>
  <div><button type="submit" data-default="true" disabled={!ready || busy}>{t('register-first-use')}</button></div>
</form>

<style>
  .first-register,
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .first-register h3,
  .first-register p {
    margin: 0;
  }
  fieldset {
    margin: 0;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
  }
  label {
    display: flex;
    gap: var(--space-sm);
    align-items: baseline;
  }
  .name {
    margin-inline-start: var(--space-24);
  }
  small {
    display: block;
    color: var(--color-text-muted);
  }
</style>
