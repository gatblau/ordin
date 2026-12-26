<script lang="ts">
  // **Export…** (SM-RG-28): the name of the file, what it holds, and afterwards how many items went into it.
  // It writes the draft, also when the shared register is shown, and then says so.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Tier } from '../../service-api/register.gen';
  import PlanningForm from './PlanningForm.svelte';
  import { dateWords, todayHere } from './planning-model';
  import { cancelled, fileNameOf, outcome } from './register-model';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    onclose: () => void;
    /** What was written, in words. */
    onsaved: (words: string) => void;
  }
  let { handle, tier, onclose, onsaved }: Props = $props();
  let name = $state(fileNameOf(t('register-export-name', { date: dateWords(todayHere()) })));
  let words = '';
  async function save() {
    const got = outcome(await handle.call('register.export', { file_name: fileNameOf(name) }));
    if (got.value === null) return cancelled(got.error) ? 'stay' : got.error;
    words = t('register-export-done', { count: got.value.items, file: got.value.saved_path });
    return null;
  }
</script>

<PlanningForm title={t('register-export-title')} verb={t('register-export-verb')} ready={fileNameOf(name) !== ''} {save} {onclose} onsaved={() => onsaved(words)}>
  <label class="field">{t('register-export-file')} <input type="text" maxlength="200" bind:value={name} /></label>
  <p class="hint wide">{t('register-export-hint')}{#if tier === 'shared'}{' '}{t('register-export-draft')}{/if}</p>
</PlanningForm>
