<script lang="ts">
  // Adds or changes one target (SM-RG-16, SM-RG-17). An agreed target's date, scope, objectives and place
  // among the stages are fixed, so those fields are shown and cannot be changed (RGS-TP-7).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { PlanningOut, Target } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import PickList from './PickList.svelte';
  import { agreed, isTarget, planningOf, savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import { elementsOf, type RegisterHandle } from './register-model';

  let { handle, register, was = null, names, onclose, onsaved }: { handle: RegisterHandle; register: string; was?: PlanningOut | null; names: ReadonlyMap<string, { name: string }>; onclose: () => void; onsaved: (id: string) => void } = $props();
  // svelte-ignore state_referenced_locally
  const start = (was?.record ?? {}) as Partial<Target>;
  const text = $state({ name: start.name ?? '', date: start.date ?? '', description: start.description ?? '', scope: start.scope ?? '', leads_to: start.leads_to ?? '', owner_note: start.owner_note ?? '', review_on: start.review_on ?? '', status: start.status ?? 'active' });
  let objectives = $state<string[]>([...(start.objectives ?? [])]);
  let choices = $state<{ id: string; name: string }[]>([]);
  let later = $state<{ id: string; name: string }[]>([]);
  let saved = '';
  const fixed = $derived(start.state === 'agreed' && agreed(start as Target));

  onMount(async () => {
    const [found, targets] = await Promise.all([elementsOf(handle, 'local', ['objective']), planningOf(handle, 'local', 'target')]);
    const gone = objectives.filter((o) => !found.items.some((i) => i.id === o)).map((id) => ({ id, name: names.get(id)?.name || t('register-reason-gone') }));
    choices = [...gone, ...found.items.map((i) => ({ id: i.id, name: i.name }))];
    later = targets.items.map((x) => x.record).filter(isTarget).filter((x) => x.id !== start.id && (x.status === 'active' || x.id === start.leads_to)).map((x) => ({ id: x.id, name: x.name })).sort((a, b) => a.name.localeCompare(b.name));
  });
  async function save(): Promise<ServiceError | null> {
    const or = (value: string): string | null => (value.trim() === '' ? null : value.trim());
    const got = await savePlanning(handle, {
      kind: 'target', state: start.state ?? 'draft', name: text.name.trim(), date: text.date, description: text.description.trim(), scope: text.scope.trim(), status: text.status,
      objectives: [...objectives], leads_to: or(text.leads_to), owner_note: or(text.owner_note), review_on: or(text.review_on),
    }, was);
    saved = got.value?.record.id ?? '';
    return got.error;
  }
</script>

<PlanningForm title={was === null ? t('register-target-add-title', { register }) : t('register-edit-title', { name: start.name ?? '' })} ready={text.name.trim() !== '' && text.date !== ''} {save} {onclose} onsaved={() => onsaved(saved)}>
  {#if fixed}<p class="hint wide">{t('register-target-fixed')}</p>{/if}
  <label class="field">{t('register-col-name')} <input type="text" maxlength="200" required data-field="name" bind:value={text.name} /></label>
  <label class="field">{t('register-target-date')} <input type="date" required disabled={fixed} data-field="date" bind:value={text.date} /></label>
  <label class="field wide">{t('register-target-scope')} <textarea rows="2" maxlength="2000" disabled={fixed} data-field="scope" bind:value={text.scope}></textarea></label>
  <label class="field wide">{t('register-field-description')} <textarea rows="3" maxlength="20000" data-field="description" bind:value={text.description}></textarea></label>
  <PickList label={t('register-target-objectives')} options={choices} bind:value={objectives} max={20} disabled={fixed} field="objectives" />
  <label class="field">{t('register-target-leads-to')}
    <select disabled={fixed} data-field="leads_to" value={text.leads_to} onchange={(e) => (text.leads_to = e.currentTarget.value)}><option value="">{t('register-form-none')}</option>{#each later as l (l.id)}<option value={l.id}>{l.name}</option>{/each}</select>
  </label>
  <label class="field">{t('register-field-owner-note')} <input type="text" maxlength="500" data-field="owner_note" bind:value={text.owner_note} /></label>
  <label class="field">{t('register-planning-review-on')} <input type="date" data-field="review_on" bind:value={text.review_on} /></label>
  <label class="field">{t('register-field-status')}
    <select data-field="status" value={text.status} onchange={(e) => (text.status = e.currentTarget.value as 'active' | 'archived')}><option value="active">{t('register-status-active')}</option><option value="archived">{t('register-status-archived')}</option></select>
  </label>
</PlanningForm>
