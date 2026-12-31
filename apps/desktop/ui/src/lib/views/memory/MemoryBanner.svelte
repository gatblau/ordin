<script lang="ts">
  // The memory banner (ScreensModule.md SM-MW-1; ADR-147): above every screen, from the local backend's
  // last `memory_alert`. It names what is growing in plain words; for an agent's session its one main
  // action is **Stop the agent** (`runs.stop`). Ordin itself is never stopped from here. **Hide** puts
  // it away until the next alert. It takes no focus and is announced once.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-MW-1
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { appOrNull } from '../fixed/util';

  const app = appOrNull();
  const alert = $derived(app?.local.memoryAlert ?? null);
  let stopping = $state(false);
  let stopError = $state<ServiceError | null>(null);

  const words = $derived.by(() => {
    if (alert === null) return '';
    const { unit } = alert;
    const args = { total: alert.total_mb, mb: unit.mb, agent: unit.agent ?? '', name: unit.name ?? '' };
    if (alert.level === 'critical_stopped') {
      return t(unit.kind === 'agent_session' ? 'memory-stopped-agent' : 'memory-stopped-helper', args);
    }
    if (unit.kind === 'agent_session') return t('memory-high-agent', args);
    if (unit.kind === 'helper') return t('memory-high-helper', args);
    return t('memory-high-ordin', args);
  });
  const canStop = $derived(alert !== null && alert.level === 'high' && alert.unit.kind === 'agent_session' && !!alert.unit.run_id);

  async function stop(): Promise<void> {
    const runId = alert?.unit.run_id;
    if (!runId || app === null || stopping) return;
    stopping = true;
    stopError = null;
    const out = await app.local.handle.call('runs.stop', { run_id: runId });
    stopping = false;
    if (out.kind === 'ok') app.local.memoryAlert = null;
    else stopError = out.error;
  }

  function hide(): void {
    if (app !== null) app.local.memoryAlert = null;
    stopError = null;
  }
</script>

{#if alert !== null}
  <div class="memory-banner" role="status" data-testid="memory-banner">
    <Icon name="memory" />
    <span class="words">{words}</span>
    {#if canStop}
      <button type="button" class="primary" data-testid="memory-stop" disabled={stopping} onclick={() => void stop()}><Icon name="stop" />{t('memory-stop-agent')}</button>
    {/if}
    <button type="button" data-testid="memory-hide" onclick={hide}>{t('memory-hide')}</button>
    <ErrorLine error={stopError} />
  </div>
{/if}

<style>
  .memory-banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-sm);
    padding: var(--space-04) var(--space-md);
    border-block-end: 1px solid var(--color-line);
    background: var(--color-surface);
  }
  .words {
    flex: 1 1 20rem;
  }
</style>
