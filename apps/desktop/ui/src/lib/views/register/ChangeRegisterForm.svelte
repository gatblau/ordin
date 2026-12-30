<script lang="ts">
  // **Change register…** (SM-RG-51): the one register the workspace uses, chosen from the person's or made new.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-51
  import { onMount } from 'svelte';

  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { RegisterName } from '../../service-api/register.gen';
  import type { RegisterSummary, ServiceError } from '../../service-api/types.gen';
  import PlanningForm from './PlanningForm.svelte';
  import { outcome } from './register-model';
  import RegisterChoice from './RegisterChoice.svelte';
  import { NEW_REGISTER, sharedHere, TEAM_REGISTER } from './registers.svelte';

  interface Props {
    handle: BackendHandle;
    workspaceId: string;
    workspaces: readonly { id: string; name: string }[];
    registers: RegisterSummary[];
    /** The register the workspace uses now. */
    used: RegisterName;
    onclose: () => void;
    onsaved: () => void;
  }
  let { handle, workspaceId, workspaces, registers, used, onclose, onsaved }: Props = $props();
  // svelte-ignore state_referenced_locally
  let chosen = $state(used.id);
  let name = $state('');
  const heading = `register-change-${Math.random().toString(36).slice(2)}`;
  let shared = $state<string | null>(null);
  onMount(async () => (shared = await sharedHere(handle, workspaceId, registers)));
  const goesTo = $derived(chosen === TEAM_REGISTER ? (shared ?? '') : chosen === NEW_REGISTER ? name.trim() || t('register-first-new') : (registers.find((r) => r.id === chosen)?.name ?? ''));

  async function save(): Promise<ServiceError | null> {
    if (chosen === NEW_REGISTER) return outcome(await handle.call('register.create', { name: name.trim(), main_of: workspaceId })).error;
    if (chosen === TEAM_REGISTER) return outcome(await handle.call('team_knowledge.accept_register', { ws: workspaceId })).error;
    return outcome(await handle.call('register.set_workspace', { workspace_id: workspaceId, main: chosen })).error;
  }
</script>

<PlanningForm title={t('register-registers-title')} ready={chosen !== NEW_REGISTER || name.trim() !== ''} {save} {onclose} {onsaved}>
  <p id={heading} class="wide question">{t('register-first-question')}</p>
  <RegisterChoice {registers} {workspaces} {shared} bind:chosen bind:name labelledby={heading} />
  <p class="hint wide" role="status">{#if chosen !== used.id}{t('register-registers-moves', { name: goesTo })}{/if}</p>
</PlanningForm>

<style>
  .question {
    margin: 0;
  }
</style>
