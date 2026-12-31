<script lang="ts">
  // Agent access to the architecture register (SM-RG-4): one choice of four levels for one agent in one
  // workspace, sent at once with `register.set_access` ("No access" removes it).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-4
  // spec: ordin-desktop/components/ScreensModule#SM-RG-53
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { AccessLevel } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { kebab, outcome } from './register-model';
  import { registerChanges } from './registers.svelte';

  let { handle, workspaceId, agentInstanceId }: { handle: BackendHandle; workspaceId: string; agentInstanceId: string } = $props();
  const LEVELS: readonly ('none' | AccessLevel)[] = ['none', 'read', 'read_and_edit', 'read_edit_and_ask_to_publish'];
  /** Null until the agent's level is read: nothing is chosen, and nothing can be. */
  let level = $state<'none' | AccessLevel | null>(null);
  let error = $state<ServiceError | null>(null);

  // spec: ordin-desktop/components/ServiceApi#SVC-RG-2
  $effect(() => {
    const [asked, workspace_id, agent_instance_id] = [handle, workspaceId, agentInstanceId];
    let current = true;
    level = null;
    void asked.call('register.access', { workspace_id, agent_instance_id }).then((answer) => {
      if (!current) return;
      const got = outcome(answer);
      error = got.error;
      if (got.error === null) level = got.value?.level ?? 'none';
    });
    return () => {
      current = false;
    };
  });

  /** The register the level is for; none before the workspace has one. */
  let used = $state<string | null>(null);
  $effect(() => {
    registerChanges();
    const [asked, workspace_id] = [handle, workspaceId];
    let current = true;
    void asked.call('register.workspace', { workspace_id }).then((answer) => {
      if (current) used = outcome(answer).value?.main?.name ?? null;
    });
    return () => {
      current = false;
    };
  });

  async function choose(next: 'none' | AccessLevel): Promise<void> {
    const got = outcome(await handle.call('register.set_access', { workspace_id: workspaceId, agent_instance_id: agentInstanceId, level: next === 'none' ? null : next }));
    error = got.error;
    if (got.error === null) level = next;
  }
</script>

<fieldset class="register-access">
  <legend>{t('register-access')}</legend>
  {#each LEVELS as l (l)}
    <label><input type="radio" name="register-access-{agentInstanceId}" checked={level === l} disabled={level === null} onchange={() => void choose(l)} /> {t(`register-access-${kebab(l)}`)}</label>
  {/each}
  {#if used !== null}<p class="hint">{t('register-access-for', { register: used })}</p>{/if}
  <ErrorLine {error} />
</fieldset>
