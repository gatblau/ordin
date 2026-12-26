<script lang="ts">
  // Adds an extra field for one kind of element, or changes its label and adds choices to it (SM-RG-27). The
  // name in the register is filled from the label, and is settled once the field is saved.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { CoreType, ExtraFieldDecl, ExtraFieldKind } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import PlanningForm from './PlanningForm.svelte';
  import { CORE_TYPES, kebab, keyFrom, outcome } from './register-model';

  let { handle, was = null, onclose, onsaved }: { handle: BackendHandle; was?: ExtraFieldDecl | null; onclose: () => void; onsaved: () => void } = $props();
  const KINDS: readonly ExtraFieldKind[] = ['string', 'enum', 'number', 'date', 'boolean'];
  // svelte-ignore state_referenced_locally
  const text = $state({ core_type: was?.core_type ?? ('application' as CoreType), label: was?.label ?? '', key: was?.key ?? '', kind: was?.kind ?? ('string' as ExtraFieldKind), values: '' });
  let typedKey = $state(false);
  const held = $derived(was?.enum_values ?? []);
  const added = $derived(text.values.split('\n').map((v) => v.trim()).filter((v) => v !== ''));
  const ready = $derived(text.label.trim() !== '' && text.key !== '' && (text.kind !== 'enum' || held.length + added.length > 0));
  const save = async (): Promise<ServiceError | null> =>
    outcome(await handle.call('register.declare_field', { core_type: text.core_type, key: text.key, label: text.label.trim(), kind: text.kind, enum_values: text.kind === 'enum' ? [...new Set([...held, ...added])] : [] })).error;
</script>

<PlanningForm title={was === null ? t('register-field-add-title') : t('register-edit-title', { name: was.label })} {ready} {save} {onclose} {onsaved}>
  <label class="field">{t('register-declare-label')} <input type="text" maxlength="80" required data-field="label" value={text.label} oninput={(e) => { text.label = e.currentTarget.value; if (was === null && !typedKey) text.key = keyFrom(text.label); }} /></label>
  <label class="field">{t('register-declare-type')}
    <select data-field="core_type" disabled={was !== null} value={text.core_type} onchange={(e) => (text.core_type = e.currentTarget.value as CoreType)}>{#each CORE_TYPES as c (c)}<option value={c}>{t(`register-type-${kebab(c)}`)}</option>{/each}</select>
  </label>
  <label class="field">{t('register-declare-kind')}
    <select data-field="kind" disabled={was !== null} value={text.kind} onchange={(e) => (text.kind = e.currentTarget.value as ExtraFieldKind)}>{#each KINDS as k (k)}<option value={k}>{t(`register-kind-${kebab(k)}`)}</option>{/each}</select>
  </label>
  <label class="field">{t('register-declare-key')} <input type="text" maxlength="40" required disabled={was !== null} data-field="key" value={text.key} oninput={(e) => { typedKey = true; text.key = e.currentTarget.value.trim(); }} /></label>
  {#if text.kind === 'enum'}
    {#if held.length > 0}<p class="hint wide">{t('register-field-values-held', { values: held.join(', ') })}</p>{/if}
    <label class="field wide">{t(held.length > 0 ? 'register-field-values-more' : 'register-declare-values')} <textarea rows="4" data-field="values" bind:value={text.values}></textarea></label>
  {/if}
</PlanningForm>
