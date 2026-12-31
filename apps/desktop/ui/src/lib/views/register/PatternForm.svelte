<script lang="ts">
  // Adds or changes one reference pattern (SM-RG-16, SM-RG-18).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  // spec: ordin-desktop/components/ScreensModule#SM-RG-18
  import { t } from '../../i18n/fluent';
  import type { Pattern, PlanningOut } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import type { RegisterHandle } from './register-model';

  let { handle, register, was = null, onclose, onsaved }: { handle: RegisterHandle; register: string; was?: PlanningOut | null; onclose: () => void; onsaved: (id: string) => void } = $props();
  // svelte-ignore state_referenced_locally
  const start = (was?.record ?? {}) as Partial<Pattern>;
  const text = $state({ name: start.name ?? '', description: start.description ?? '', owner_note: start.owner_note ?? '', review_on: start.review_on ?? '', status: start.status ?? 'active' });
  let saved = '';
  async function save(): Promise<ServiceError | null> {
    const or = (value: string): string | null => (value.trim() === '' ? null : value.trim());
    const got = await savePlanning(handle, { kind: 'pattern', name: text.name.trim(), description: text.description.trim(), status: text.status, owner_note: or(text.owner_note), review_on: or(text.review_on) }, was);
    saved = got.value?.record.id ?? '';
    return got.error;
  }
</script>

<PlanningForm title={was === null ? t('register-pattern-add-title', { register }) : t('register-edit-title', { name: start.name ?? '' })} ready={text.name.trim() !== ''} {save} {onclose} onsaved={() => onsaved(saved)}>
  <label class="field">{t('register-col-name')} <input type="text" maxlength="200" required data-field="name" bind:value={text.name} /></label>
  <label class="field wide">{t('register-field-description')} <textarea rows="3" maxlength="20000" data-field="description" bind:value={text.description}></textarea></label>
  <label class="field">{t('register-field-owner-note')} <input type="text" maxlength="500" data-field="owner_note" bind:value={text.owner_note} /></label>
  <label class="field">{t('register-planning-review-on')} <input type="date" data-field="review_on" bind:value={text.review_on} /></label>
  <label class="field">{t('register-field-status')}
    <select data-field="status" value={text.status} onchange={(e) => (text.status = e.currentTarget.value as 'active' | 'archived')}><option value="active">{t('register-status-active')}</option><option value="archived">{t('register-status-archived')}</option></select>
  </label>
</PlanningForm>
