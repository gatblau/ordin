<script lang="ts">
  // **New register…** and **Rename…** (SM-RG-37): one name.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-37
  import { t } from '../../i18n/fluent';
  import type { BackendHandle } from '../../backend/backend';
    import type { RegisterSummary } from '../../service-api/register.gen';
    import type { ServiceError } from '../../service-api/types.gen';
  import PlanningForm from './PlanningForm.svelte';
  import { outcome } from './register-model';
  import { REGISTER_NAME_MAX } from './registers.svelte';

  let { handle, was, onclose, onsaved }: { handle: BackendHandle; was: RegisterSummary | null; onclose: () => void; onsaved: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let name = $state(was?.name ?? '');
  const save = async (): Promise<ServiceError | null> =>
    outcome(await (was === null ? handle.call('register.create', { name: name.trim() }) : handle.call('register.rename', { register: was.id, name: name.trim() }))).error;
</script>

<PlanningForm title={was === null ? t('register-new-title') : t('register-rename-title', { name: was.name })} ready={name.trim() !== ''} {save} {onclose} {onsaved}>
  <label class="field">{t('register-col-name')} <input type="text" maxlength={REGISTER_NAME_MAX} required data-field="name" bind:value={name} /></label>
</PlanningForm>
