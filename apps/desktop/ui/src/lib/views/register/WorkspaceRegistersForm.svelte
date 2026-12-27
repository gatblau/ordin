<script lang="ts">
  // **Registers in this workspace…** (SM-RG-33): the main register, and at most four others to read.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-33
  import { SvelteSet } from 'svelte/reactivity';

  import { t } from '../../i18n/fluent';
  import type { BackendHandle } from '../../backend/backend';
  import type { RegisterSummary, WorkspaceRegisters } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import PlanningForm from './PlanningForm.svelte';
  import { outcome } from './register-model';
  import { REGISTER_NAME_MAX, REGISTERS_SHOWN_MAX } from './registers.svelte';

  interface Props {
    handle: BackendHandle;
    workspaceId: string;
    registers: RegisterSummary[];
    used: WorkspaceRegisters;
    onclose: () => void;
    onsaved: () => void;
  }
  let { handle, workspaceId, registers, used, onclose, onsaved }: Props = $props();
  const NEW = 'new';
  // svelte-ignore state_referenced_locally
  const before = used.main?.id ?? '';
  let main = $state(before);
  let name = $state('');
  /** A register this form has made: a save that failed after it goes on with that one. */
  let made = $state.raw<{ id: string; name: string } | null>(null);
  // svelte-ignore state_referenced_locally
  const ticked = new SvelteSet<string>(used.shown.map((r) => r.id));
  const all = $derived<{ id: string; name: string }[]>(made === null || registers.some((r) => r.id === made?.id) ? registers : [...registers, made]);
  const others = $derived(all.filter((r) => r.id !== main));
  const shown = $derived(others.filter((r) => ticked.has(r.id)).map((r) => r.id));
  const full = $derived(shown.length >= REGISTERS_SHOWN_MAX);
  const goesTo = $derived(main === NEW ? name.trim() || t('register-first-new') : (all.find((r) => r.id === main)?.name ?? ''));

  async function save(): Promise<ServiceError | null> {
    if (main === NEW) {
      const got = outcome(await handle.call('register.create', { name: name.trim() }));
      if (got.value === null) return got.error;
      made = got.value;
      main = got.value.id;
    }
    return outcome(await handle.call('register.set_workspace', { workspace_id: workspaceId, main, shown })).error;
  }
</script>

<PlanningForm title={t('register-registers-title')} ready={main === NEW ? name.trim() !== '' : main !== ''} {save} {onclose} {onsaved}>
  <label class="field">{t('register-registers-main')}
    <select data-field="main" value={main} onchange={(e) => (main = e.currentTarget.value)}>{#each all as r (r.id)}<option value={r.id}>{r.name}</option>{/each}<option value={NEW}>{t('register-first-new')}</option></select>
  </label>
  {#if main === NEW}<label class="field">{t('register-col-name')} <input type="text" maxlength={REGISTER_NAME_MAX} required data-field="name" bind:value={name} /></label>{/if}
  {#if main !== before}<p class="hint wide" role="status">{t('register-registers-moves', { name: goesTo })}</p>{/if}
  <fieldset class="wide">
    <legend>{t('register-registers-shown')}</legend>
    {#each others as r (r.id)}
      <label><input type="checkbox" name="shown" value={r.id} checked={ticked.has(r.id)} disabled={full && !ticked.has(r.id)} onchange={(e) => void (e.currentTarget.checked ? ticked.add(r.id) : ticked.delete(r.id))} /> {r.name}</label>
    {:else}<p class="hint">{t('register-registers-none')}</p>{/each}
    {#if full && others.length > shown.length}<p class="hint" role="status">{t('register-registers-most')}</p>{/if}
    {#if others.length > 0}<p class="hint">{t('register-registers-agents')}</p>{/if}
  </fieldset>
</PlanningForm>

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
    margin: 0;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
  }
</style>
