<script lang="ts">
  // Code settings… for a workspace (SM-CG-8.1): a switch per linked repository that lets workflows commit
  // to their own branch there, off by default; on asks first, off acts at once.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CG-8
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { ScreenProps } from '../../shell/screens';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { CodeSettingsModel } from './code-settings.svelte';

  let { backend, instance }: ScreenProps = $props();
  // svelte-ignore state_referenced_locally
  const model = new CodeSettingsModel(backend.handle, instance ?? '');

  onMount(() => {
    void model.load();
  });
</script>

<section class="code-settings" aria-labelledby="code-settings-heading">
  <h2 id="code-settings-heading" tabindex="-1" data-region-focus>{t('code-settings')}</h2>
  <ErrorLine error={model.error} onretry={() => void model.load()} />
  <ul class="switches">
    {#each model.rows as row (row.setting.place_id)}
      <li>
        <label>
          <input
            type="checkbox"
            role="switch"
            data-testid="code-settings-commit"
            checked={row.setting.workflows_may_commit}
            disabled={model.busy}
            onclick={(e) => {
              e.preventDefault();
              model.toggle(row);
            }}
          />
          {t('code-settings-commit', { repository: row.name })}
        </label>
      </li>
    {/each}
  </ul>
  <p class="status" role="status" aria-live="polite">{model.status === '' ? '' : t('code-settings-commit-off', { repository: model.status })}</p>
  {#if model.asking}
    <ConfirmDialog
      title={t('code-settings-commit-title', { repository: model.asking.name })}
      body={t('code-settings-commit-body')}
      verb={t('code-settings-commit-verb')}
      destructive={false}
      onconfirm={() => void model.confirm()}
      oncancel={() => model.cancel()}
    />
  {/if}
</section>

<style>
  .switches {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .switches label {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
  }
  .status {
    font-size: 13px;
    color: var(--color-text-muted);
  }
</style>
