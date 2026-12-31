<script lang="ts">
  // The first time (SM-RG-32): a workspace with no register asks which one it uses, in place of the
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
  import RegisterChoice from './RegisterChoice.svelte';
  import { NEW_REGISTER, REGISTER_NAME_MAX, sharedHere, TEAM_REGISTER } from './registers.svelte';

  interface Props {
    handle: BackendHandle;
    workspaceId: string;
    workspaces: readonly { id: string; name: string }[];
    registers: RegisterSummary[];
    onchosen: () => void;
  }
  let { handle, workspaceId, workspaces, registers, onchosen }: Props = $props();
  // svelte-ignore state_referenced_locally
  let chosen = $state(registers.length === 0 ? NEW_REGISTER : registers.length === 1 ? (registers[0]?.id ?? '') : '');
  // svelte-ignore state_referenced_locally
  const first = chosen;
  // svelte-ignore state_referenced_locally
  let name = $state((workspaces.find((w) => w.id === workspaceId)?.name ?? '').slice(0, REGISTER_NAME_MAX));
  let error = $state<ServiceError | null>(null);
  let busy = $state(false);
  let form = $state<HTMLFormElement | null>(null);
  const ready = $derived(chosen === NEW_REGISTER ? name.trim() !== '' : chosen !== '');

  let shared = $state<string | null>(null);
  onMount(async () => {
    void sharedHere(handle, workspaceId, registers).then((name) => {
      shared = name;
      // The team's own comes first, unless the person has chosen already.
      // spec: ordin-desktop/components/ScreensModule#SM-RG-71
      if (name !== null && chosen === first) chosen = TEAM_REGISTER;
    });
    await tick();
    (form?.querySelector<HTMLElement>('input:checked') ?? form?.querySelector<HTMLElement>('input'))?.focus();
  });
  async function use(): Promise<void> {
    if (busy || !ready) return;
    busy = true;
    const got = chosen === NEW_REGISTER
      ? outcome(await handle.call('register.create', { name: name.trim(), main_of: workspaceId }))
      : chosen === TEAM_REGISTER
        ? outcome(await handle.call('team_knowledge.accept_register', { ws: workspaceId }))
        : outcome(await handle.call('register.set_workspace', { workspace_id: workspaceId, main: chosen }));
    busy = false;
    error = got.error;
    if (got.error === null) onchosen();
  }
</script>

<form class="first-register" data-testid="first-register" aria-labelledby="register-first-heading" bind:this={form} onsubmit={(e) => { e.preventDefault(); void use(); }}>
  <h3 id="register-first-heading">{t('register-first-question')}</h3>
  <p>{t('register-first-hint')}</p>
  <ErrorLine {error} />
  <RegisterChoice {registers} {workspaces} {shared} bind:chosen bind:name labelledby="register-first-heading" />
  <div><button type="submit" data-default="true" disabled={!ready || busy}>{t('register-first-use')}</button></div>
</form>

<style>
  .first-register {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .first-register h3,
  .first-register p {
    margin: 0;
  }
</style>
