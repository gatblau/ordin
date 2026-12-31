<script lang="ts">
  // Why one item may depart from a must principle, until when, and the initiative that ends it (SM-RG-41).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { PlanningOut, PrincipleException } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import { elementsOf, type RegisterHandle } from './register-model';

  interface Props {
    handle: RegisterHandle;
    principle: { id: string; name: string };
    element: { id: string; name: string };
    was?: PlanningOut | null;
    onclose: () => void;
    onsaved: () => void;
  }
  let { handle, principle, element, was = null, onclose, onsaved }: Props = $props();
  // svelte-ignore state_referenced_locally
  const start = (was?.record ?? {}) as Partial<PrincipleException>;
  let reason = $state(start.reason ?? '');
  let ends = $state(start.ends_on ?? '');
  let initiative = $state(start.initiative ?? '');
  let initiatives = $state.raw<{ id: string; name: string }[]>([]);
  let loaded = $state(false);
  onMount(async () => {
    initiatives = (await elementsOf(handle, 'local', ['initiative'])).items;
    loaded = true;
  });
  const save = async (): Promise<ServiceError | null> =>
    (await savePlanning(handle, { kind: 'principle_exception', principle: principle.id, element: element.id, reason: reason.trim(), ends_on: ends, initiative: initiative === '' ? null : initiative }, was)).error;
</script>

<PlanningForm title={t('register-principle-exception-title', { element: element.name, principle: principle.name })} ready={reason.trim() !== '' && ends !== ''} {save} {onclose} {onsaved}>
  <label class="field wide">{t('register-exception-reason')} <textarea rows="3" maxlength="2000" required data-field="reason" bind:value={reason}></textarea></label>
  <label class="field">{t('register-principle-exception-ends')} <input type="date" required data-field="ends_on" bind:value={ends} /></label>
  <label class="field">{t('register-principle-exception-initiative')}
    <select data-field="initiative" value={initiative} onchange={(e) => (initiative = e.currentTarget.value)}><option value="">{t('register-form-none')}</option>{#if initiative !== '' && !initiatives.some((i) => i.id === initiative)}<option value={initiative}>{loaded ? t('register-reason-gone') : '…'}</option>{/if}{#each initiatives as i (i.id)}<option value={i.id}>{i.name}</option>{/each}</select>
  </label>
</PlanningForm>
