<script lang="ts">
  // **Share with your team…** in a team workspace (SM-RG-73): the place is the workspace's own repository, so
  // nothing is typed. What is there is looked at first; **Share** connects it, and Ordin keeps it in step.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-73
  import { onMount } from 'svelte';

  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { FolderLook } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import PlanningForm from './PlanningForm.svelte';
  import { lookBarred, outcome, type registerAt } from './register-model';
  import type { TeamPlace } from './registers.svelte';

  interface Props {
    backend: BackendHandle;
    /** The register of the workspace. */
    handle: ReturnType<typeof registerAt>;
    workspaceId: string;
    place: TeamPlace;
    /** The other workspaces that use it; null when there are none. */
    alsoIn: string | null;
    onsignin: () => void;
    onclose: () => void;
    onshared: () => void;
  }
  let { backend, handle, workspaceId, place, alsoIn, onsignin, onclose, onshared }: Props = $props();
  let look = $state.raw<FolderLook | null>(null);
  let error = $state.raw<ServiceError | null>(null);
  let busy = $state(false);
  const barred = $derived(look === null ? null : lookBarred(look));

  onMount(() => void lookAt());
  async function lookAt(): Promise<void> {
    busy = true;
    const got = outcome(await backend.call('register.look_at_folder', { address: place.address }));
    busy = false;
    look = got.value;
    error = got.error;
  }
  async function share(): Promise<ServiceError | null> {
    busy = true;
    const got = outcome(await handle.call('register.connect_folder', { address: place.address, offer_in: [workspaceId] }));
    busy = false;
    error = got.error;
    return got.error;
  }
</script>

<PlanningForm title={t('register-team-share-title')} verb={t('register-team-share-verb')} ready={look !== null && barred === null && !busy} shown save={share} {onclose} onsaved={onshared}>
  <p class="wide">{t('register-team-share-what', { place: place.repository })}{#if alsoIn !== null}{' '}{t('register-team-share-also', { workspaces: alsoIn })}{/if}</p>
  <div class="wide" role="status" data-testid="team-look">
    {#if busy}<p>{t('register-share-working')}</p>
    {:else if barred !== null}<p>{barred}</p>
    {:else if look?.holds != null}<p>{t('register-share-holds', { name: look.holds.name, count: look.holds.items })} {t('register-team-share-gets')}</p>{/if}
  </div>
  <div class="wide"><ErrorLine {error} {onsignin} actionLabel={error?.action === 'sign_in_again' ? t('signin-sign-in') : undefined} onretry={() => void (look === null ? lookAt() : share().then((e) => (e === null ? onshared() : undefined)))} /></div>
</PlanningForm>

<style>
  p {
    margin: 0;
  }
</style>
