<script lang="ts">
  // **Use architecture registers** (SM-RG-45): the switch, and the line that says what is so now.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-45
  import { t } from '../../i18n/fluent';
  import type { RegisterSwitch } from '../register/register-switch.svelte';
  import ErrorLine from '../ErrorLine.svelte';

  /** `registers`: how many there are on this computer; `null` until they are read. */
  let { used, registers }: { used: RegisterSwitch; registers: number | null } = $props();
  const line = $derived(used.enabled === true ? 'settings-register-on' : registers === 0 ? 'settings-register-off-none' : 'settings-register-off');

  async function change(box: HTMLInputElement): Promise<void> {
    await used.set(box.checked);
    // A refused change leaves the stored value, so the box is put back to it.
    box.checked = used.enabled === true;
  }
</script>

{#if used.enabled !== null}
  <label class="switch-row">
    <input type="checkbox" role="switch" checked={used.enabled} aria-checked={used.enabled} aria-describedby="settings-register-line" onchange={(e) => void change(e.currentTarget)} />
    {t('settings-register-switch')}
  </label>
  <p id="settings-register-line" class="hint">{t(line)}</p>
{/if}
<ErrorLine error={used.error} onretry={used.enabled === null ? () => void used.load() : undefined} />

<style>
  .switch-row {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
  }
  .hint {
    color: var(--color-text-muted);
    margin: 0;
  }
</style>
