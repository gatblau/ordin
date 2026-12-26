<script lang="ts">
  // Records why an application does not meet a role, and until when that is accepted (SM-RG-18). One that is
  // already recorded for the same cell, ended or not, is changed rather than recorded twice.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-18
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { PatternException, PlanningOut } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';

  let { handle, following, role, application, roleName, was = null, onclose, onsaved }: { handle: BackendHandle; following: string; role: string; application: string; roleName: string; was?: PlanningOut | null; onclose: () => void; onsaved: () => void } = $props();
  // svelte-ignore state_referenced_locally
  const start = (was?.record ?? {}) as Partial<PatternException>;
  let reason = $state(start.reason ?? '');
  let ends = $state(start.ends_on ?? '');
  const save = async (): Promise<ServiceError | null> => (await savePlanning(handle, { kind: 'pattern_exception', following, role, reason: reason.trim(), ends_on: ends }, was)).error;
</script>

<PlanningForm title={t('register-exception-title', { role: roleName, application })} ready={reason.trim() !== '' && ends !== ''} {save} {onclose} {onsaved}>
  <label class="field wide">{t('register-exception-reason')} <textarea rows="3" maxlength="2000" required data-field="reason" bind:value={reason}></textarea></label>
  <label class="field">{t('register-exception-ends')} <input type="date" required data-field="ends_on" bind:value={ends} /></label>
</PlanningForm>
