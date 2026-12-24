<script lang="ts">
  // Declare an extra field… (SM-RG-1's ⋯ menu): the core type, the field's key and label, its kind and,
  // for a choice, its values. One main action, Declare.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-1
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { CoreType, ExtraFieldKind } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { CORE_TYPES, kebab, outcome } from './register-model';

  let { handle, onclose }: { handle: BackendHandle; onclose: () => void } = $props();
  const KINDS: readonly ExtraFieldKind[] = ['string', 'enum', 'number', 'date', 'boolean'];
  let core_type = $state<CoreType>('application');
  let key = $state('');
  let label = $state('');
  let kind = $state<ExtraFieldKind>('string');
  let values = $state('');
  let error = $state<ServiceError | null>(null);

  async function declare(): Promise<void> {
    const enum_values = kind === 'enum' ? values.split('\n').map((v) => v.trim()).filter((v) => v !== '') : [];
    const got = outcome(await handle.call('register.declare_field', { core_type, key: key.trim(), label: label.trim(), kind, enum_values }));
    error = got.error;
    if (got.error === null) onclose();
  }
</script>

<div class="dialog" role="dialog" aria-labelledby="register-declare-title">
  <h3 id="register-declare-title">{t('register-declare-title')}</h3>
  <label>{t('register-declare-type')} <select bind:value={core_type}>{#each CORE_TYPES as c (c)}<option value={c}>{t(`register-type-${kebab(c)}`)}</option>{/each}</select></label>
  <label>{t('register-declare-key')} <input type="text" maxlength="40" bind:value={key} /></label>
  <label>{t('register-declare-label')} <input type="text" maxlength="80" bind:value={label} /></label>
  <label>{t('register-declare-kind')} <select bind:value={kind}>{#each KINDS as k (k)}<option value={k}>{t(`register-kind-${kebab(k)}`)}</option>{/each}</select></label>
  {#if kind === 'enum'}<label>{t('register-declare-values')} <textarea rows="4" bind:value={values}></textarea></label>{/if}
  <ErrorLine {error} />
  <div class="actions">
    <button type="button" data-default="true" disabled={key.trim() === '' || label.trim() === ''} onclick={() => void declare()}>{t('register-declare-save')}</button>
    <button type="button" onclick={onclose}>{t('register-declare-cancel')}</button>
  </div>
</div>

<style>
  .dialog {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    max-width: 32rem;
  }
  .actions {
    display: flex;
    gap: var(--space-sm);
  }
</style>
