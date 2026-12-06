<script lang="ts">
  // The task screen's message box for one coding run (SM-CG-7.1): **Send** sends `runs.steer`, so the text
  // reaches that run only, never the workspace's conversation. An empty box sends nothing and keeps focus;
  // a refusal draws its sentence under the box and keeps the text. What the person sent is drawn above the
  // box, on this screen.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CG-7
  import type { BackendState } from '../store/backend-state.svelte';
  import { t } from '../i18n/fluent';
  import type { ServiceError } from '../service-api/types.gen';
  import ErrorLine from './ErrorLine.svelte';

  let { backend, workspaceId, runId }: { backend: BackendState; workspaceId: string; runId: string } = $props();

  let text = $state('');
  let sending = $state(false);
  let error = $state<ServiceError | null>(null);
  let sent = $state<string[]>([]);
  let box = $state<HTMLTextAreaElement | null>(null);

  async function send(): Promise<void> {
    if (sending) return;
    if (text.trim() === '') {
      box?.focus();
      return;
    }
    sending = true;
    error = null;
    const message = text;
    const out = await backend.handle.call('runs.steer', { workspace_id: workspaceId, run_id: runId, text: message });
    sending = false;
    if (out.kind !== 'ok') {
      error = out.error;
      return;
    }
    sent = [...sent, message];
    text = '';
  }
</script>

<div class="run-steer">
  {#if sent.length > 0}
    <ul class="sent" aria-label={t('run-steer')}>
      {#each sent as message, i (i)}
        <li>{message}</li>
      {/each}
    </ul>
  {/if}
  <label for="run-steer-text">{t('run-steer')}</label>
  <textarea id="run-steer-text" bind:this={box} bind:value={text} rows="2"></textarea>
  <button type="button" disabled={sending} onclick={() => void send()}>{t('run-steer-send')}</button>
  <ErrorLine {error} />
</div>

<style>
  .run-steer {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-04);
  }
  textarea {
    inline-size: 100%;
    resize: vertical;
  }
  .sent {
    margin: 0;
    padding-inline-start: var(--space-sm);
    white-space: pre-wrap;
  }
</style>
