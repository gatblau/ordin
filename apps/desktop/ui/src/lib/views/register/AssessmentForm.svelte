<script lang="ts">
  // How one item stands against one principle (SM-RG-41): the result, and the note that a departure and
  // "not relevant" need. A refusal for want of a note is shown at the note, and what was chosen is kept.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  import { t } from '../../i18n/fluent';
  import type { Assessed, PlanningOut, PrincipleAssessment } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import { kebab, type RegisterHandle } from './register-model';

  interface Props {
    handle: RegisterHandle;
    principle: { id: string; name: string };
    element: { id: string; name: string };
    was?: PlanningOut | null;
    onclose: () => void;
    onsaved: () => void;
  }
  let { handle, principle, element, was = null, onclose, onsaved }: Props = $props();
  const RESULTS: readonly Assessed[] = ['follows', 'departs', 'not_relevant'];
  // svelte-ignore state_referenced_locally
  const start = (was?.record ?? {}) as Partial<PrincipleAssessment>;
  let result = $state<Assessed>(start.result ?? 'follows');
  let note = $state(start.note ?? '');
  let refused = $state<ServiceError | null>(null);
  async function save(): Promise<ServiceError | null> {
    const got = await savePlanning(handle, { kind: 'principle_assessment', principle: principle.id, element: element.id, result, note: note.trim() === '' ? null : note.trim() }, was);
    refused = got.error?.code === 'RGS_ASSESSMENT_NOTE' ? got.error : null;
    return got.error;
  }
</script>

<PlanningForm title={t('register-assess-title', { element: element.name, principle: principle.name })} ready={true} {save} shown={refused !== null} {onclose} {onsaved}>
  <label class="field">{t('register-principle-col-result')}
    <select data-field="result" value={result} onchange={(e) => (result = e.currentTarget.value as Assessed)}>{#each RESULTS as r (r)}<option value={r}>{t(`register-principle-result-${kebab(r)}`)}</option>{/each}</select>
  </label>
  <label class="field wide">{t('register-line-note')} <textarea rows="3" maxlength="2000" data-field="note" aria-invalid={refused !== null ? 'true' : undefined} bind:value={note}></textarea></label>
  {#if refused !== null}<div class="wide"><ErrorLine error={refused} /></div>{/if}
</PlanningForm>
