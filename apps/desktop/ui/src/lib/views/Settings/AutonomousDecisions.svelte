<script lang="ts">
  // Settings › Autonomous decisions: one switch and one line under it saying what Ordin never decides.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AU-1
  // spec: ordin-desktop/components/ScreensModule#SM-AU-11
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { AutonomySettingsModel } from './autonomy-settings-model.svelte';

  interface Props {
    backend: BackendState;
    model?: AutonomySettingsModel;
  }
  let { backend, model: given }: Props = $props();
  // svelte-ignore state_referenced_locally
  const model = given ?? new AutonomySettingsModel(backend.handle);

  onMount(() => void model.load());
</script>

<section class="autonomy settings-section" aria-labelledby="settings-autonomy-heading">
  <h3 id="settings-autonomy-heading">{t('settings-autonomy')}</h3>
  {#if model.enabled !== null}
    <label class="switch-row">
      <input
        type="checkbox"
        role="switch"
        checked={model.enabled}
        aria-checked={model.enabled}
        disabled={!model.mayChange}
        aria-describedby="settings-autonomy-never"
        onchange={(e) => void model.set(e.currentTarget.checked)}
      />
      {t('settings-autonomy-switch')}
    </label>
    <p id="settings-autonomy-never" class="hint">{t('settings-autonomy-never')}</p>
  {/if}
  <ErrorLine error={model.error} onretry={() => void model.load()} />
</section>

<style>
  .switch-row {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
  }
  .hint {
    color: var(--color-text-muted);
    margin: var(--space-sm) 0 0;
  }
</style>
