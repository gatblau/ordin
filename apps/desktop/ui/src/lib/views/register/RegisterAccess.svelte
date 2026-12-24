<script lang="ts">
  // Agent access to the architecture register (SM-RG-4): one choice of four levels for one agent in one
  // workspace, sent at once with `register.set_access` ("No access" removes it).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-4
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { AccessLevel } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { kebab, outcome } from './register-model';

  let { handle, workspaceId, agentInstanceId }: { handle: BackendHandle; workspaceId: string; agentInstanceId: string } = $props();
  const LEVELS: readonly ('none' | AccessLevel)[] = ['none', 'read', 'read_and_edit', 'read_edit_and_ask_to_publish'];
  // SPEC-GAP-UI-2: SVC-RG-1 has no command that reads an agent's level, so the choice starts at none
  // until the person sets it on this screen.
  let level = $state<'none' | AccessLevel>('none');
  let error = $state<ServiceError | null>(null);

  async function choose(next: 'none' | AccessLevel): Promise<void> {
    const got = outcome(await handle.call('register.set_access', { workspace_id: workspaceId, agent_instance_id: agentInstanceId, level: next === 'none' ? null : next }));
    error = got.error;
    if (got.error === null) level = next;
  }
</script>

<fieldset class="register-access">
  <legend>{t('register-access')}</legend>
  {#each LEVELS as l (l)}
    <label><input type="radio" name="register-access-{agentInstanceId}" checked={level === l} onchange={() => void choose(l)} /> {t(`register-access-${kebab(l)}`)}</label>
  {/each}
  <ErrorLine {error} />
</fieldset>
