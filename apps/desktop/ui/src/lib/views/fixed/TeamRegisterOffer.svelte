<script lang="ts">
  // The architecture register the team of a workspace uses, offered once (SM-RG-68): **Use it** makes it this
  // workspace's register and opens it, **Not now** takes the line away. The workspace works either way.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { ServiceError } from '../../service-api/types.gen';
  import { openScreen } from '../../shell/open-item';
  import { functionsOf } from '../../shell/workspace-functions.svelte';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { outcome, REGISTER_SCREEN } from '../register/register-model';
  import { registersChanged } from '../register/registers.svelte';
  import { appOrNull } from './util';

  let { backend, workspaceId, name, onanswered, onsignin }: { backend: BackendState; workspaceId: string; name: string; onanswered: () => void; onsignin?: () => void } = $props();
  const app = appOrNull();
  /** The register the workspace uses now. */
  let now = $state<string | null>(null);
  let error = $state<ServiceError | null>(null);
  let busy = $state(false);
  let again: () => Promise<void> = use;
  onMount(async () => {
    now = outcome(await backend.handle.call('register.workspace', { workspace_id: workspaceId })).value?.main?.name ?? null;
  });

  async function answer(command: 'team_knowledge.accept_register' | 'team_knowledge.decline_register'): Promise<boolean> {
    if (busy) return false;
    busy = true;
    const got = outcome(await backend.handle.call(command, { ws: workspaceId }));
    busy = false;
    error = got.error;
    return got.error === null;
  }
  async function use(): Promise<void> {
    again = use;
    if (!(await answer('team_knowledge.accept_register'))) return;
    registersChanged();
    await functionsOf(backend, workspaceId)?.load();
    onanswered();
    if (app !== null) openScreen(app, backend.id, workspaceId, REGISTER_SCREEN);
  }
  async function notNow(): Promise<void> {
    again = notNow;
    if (await answer('team_knowledge.decline_register')) onanswered();
  }
</script>

<div class="folder-offer" data-testid="register-offer">
  <p>{t('team-ws-register-offer', { name })}{#if now !== null}{' '}{t('team-ws-register-instead', { now, name })}{/if}</p>
  <button type="button" disabled={busy} onclick={() => void use()}>{t('team-ws-register-use')}</button>
  <button type="button" disabled={busy} onclick={() => void notNow()}>{t('team-ws-register-not-now')}</button>
  <p role="status">{busy && again === use ? t('register-share-working') : ''}</p>
  <ErrorLine {error} onretry={() => void again()} {onsignin} />
</div>
