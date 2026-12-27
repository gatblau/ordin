<script lang="ts">
  // **Import…** (SM-RG-28): what the file the person chose would do to the draft, before anything is
  // written: new and changed items by name, and those that are refused with their sentence.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  // spec: ordin-desktop/components/ScreensModule#SM-RG-53
  import { t } from '../../i18n/fluent';
  import type { ImportPreview, ImportRowOut } from '../../service-api/register.gen';
  import PlanningForm from './PlanningForm.svelte';
  import { dateWords } from './planning-model';
  import { outcome, type RegisterHandle } from './register-model';

  interface Props {
    handle: RegisterHandle;
    preview: ImportPreview;
    /** The name of the register it goes into. */
    register: string;
    onclose: () => void;
    onsaved: (words: string) => void;
  }
  let { handle, preview, register, onclose, onsaved }: Props = $props();
  let update = $state(false);
  let words = '';
  const count = $derived(preview.added + (update ? preview.changed : 0));
  const rowsOf = (change: ImportRowOut['change']): ImportRowOut[] => preview.rows.filter((r) => r.change === change);
  const lists = $derived([
    { label: 'register-import-new', rows: rowsOf('added'), total: preview.added },
    { label: 'register-import-changed', rows: rowsOf('changed'), total: preview.changed },
  ].filter((l) => l.total > 0));
  // The refusal is an `RGS_` code, whose sentence is in the catalogue under the same name.
  const sentence = (code: string): string => t(`error-${code.toLowerCase().replaceAll('_', '-')}`);
  async function save() {
    const got = outcome(await handle.call('register.apply_import', { import_id: preview.import_id, update }));
    if (got.value === null) return got.error;
    words = t('register-import-done', { count: got.value.added + got.value.changed });
    return null;
  }
</script>

<PlanningForm title={t('register-import-title')} verb={t('register-import-verb', { count })} ready={count > 0} {save} {onclose} onsaved={() => onsaved(words)}>
  <div class="wide import">
    {#if preview.register_name}<p>{t('register-import-from', { register: preview.register_name })}</p>{/if}
    <p>{t('register-import-into', { register })}</p>
    <p>{t('register-import-made', { date: dateWords(preview.made_at.slice(0, 10)) })}</p>
    <p class="counts">{t('register-import-counts', { added: preview.added, changed: preview.changed, same: preview.same })}</p>
    {#if preview.changed > 0}<label><input type="checkbox" name="update" bind:checked={update} /> {t('register-import-update', { count: preview.changed })}</label>{/if}
    <p class="hint">{t('register-import-keeps')}</p>
    {#each lists as l (l.label)}
      <h4>{t(l.label)}</h4>
      <ul>{#each l.rows as r (r.id)}<li>{r.name}</li>{/each}</ul>
      {#if l.total > l.rows.length}<p class="hint">{t('register-and-more', { count: l.total - l.rows.length })}</p>{/if}
    {/each}
    {#if preview.refused_total > 0}
      <h4>{t('register-import-refused', { count: preview.refused_total })}</h4>
      <ul class="refused">{#each preview.refused as r, n (n)}<li><strong>{r.name}</strong> {sentence(r.reason)}</li>{/each}</ul>
      {#if preview.refused_total > preview.refused.length}<p class="hint">{t('register-and-more', { count: preview.refused_total - preview.refused.length })}</p>{/if}
    {/if}
  </div>
</PlanningForm>

<style>
  .import {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .import p,
  .import h4,
  .import ul {
    margin: 0;
  }
  .import ul {
    max-block-size: 16rem;
    overflow: auto;
  }
  .counts {
    font-weight: 600;
  }
</style>
