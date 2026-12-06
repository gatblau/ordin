<script lang="ts">
  // **New coding task…** (SM-RST-5, UX-A109): "What should it do?", the hint, and two icon buttons, **Start**
  // and **Cancel**. **Start** asks Ordin in words (`askOrdin`, as SM-CG-6), so Ordin starts the run exactly as
  // when asked in the conversation; the workspace's conversation tab comes to the front. A refusal is drawn
  // here and the dialog stays open. Escape cancels, Tab stays inside, and focus returns to the opener.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RST-5
  import { onMount } from 'svelte';

  import { askOrdin } from '../blocks/ask';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { ServiceError } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { appOrNull } from '../views/fixed/util';
  import { focusableIn, trapIndex } from './focus';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    onclose: () => void;
  }
  let { backend, workspaceId, onclose }: Props = $props();

  const app = appOrNull();
  let text = $state('');
  let error = $state<ServiceError | null>(null);
  let sending = $state(false);
  let root = $state<HTMLElement | null>(null);
  let field = $state<HTMLTextAreaElement | null>(null);
  const headingId = `new-coding-task-${Math.random().toString(36).slice(2, 10)}`;
  const blank = $derived(text.trim() === '');

  onMount(() => {
    const opener = document.activeElement;
    field?.focus();
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  });

  async function start(): Promise<void> {
    const request = text.trim();
    if (request === '' || sending) return;
    sending = true;
    try {
      const out = await askOrdin(backend, workspaceId, request);
      if (out.kind === 'error') {
        error = out.error;
        return;
      }
      if (app !== null) {
        app.shell.openWorkspaceTab(backend.id, workspaceId);
        if (app.shell.narrow) app.shell.conversationOverlayOpen = true;
      }
      onclose();
    } finally {
      sending = false;
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      onclose();
    } else if (event.key === 'Tab' && root !== null) {
      const items = focusableIn(root);
      const next = trapIndex(items.indexOf(document.activeElement as HTMLElement), items.length, event.shiftKey);
      if (next >= 0) {
        event.preventDefault();
        items[next]?.focus();
      }
    }
  }
</script>

<div class="dialog-backdrop">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div bind:this={root} class="dialog" role="dialog" aria-modal="true" aria-labelledby={headingId} tabindex="-1" {onkeydown}>
    <h2 id={headingId}>{t('code-task-title')}</h2>
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void start();
      }}
    >
      <label class="field-label" for={`${headingId}-what`}>{t('code-task-what')}</label>
      <textarea id={`${headingId}-what`} bind:this={field} bind:value={text} rows="4"></textarea>
      <p class="hint">{t('code-task-hint')}</p>
      <ErrorLine {error} />
      <div class="dialog-buttons">
        <button type="submit" class="icon-btn go" data-default="true" aria-label={t('code-task-start')} title={t('code-task-start')} disabled={blank || sending}><Icon name="play" size="small" /></button>
        <button type="button" class="icon-btn" aria-label={t('confirm-cancel')} title={t('confirm-cancel')} onclick={onclose}><Icon name="remove" size="small" /></button>
      </div>
    </form>
  </div>
</div>

<style>
  .field-label {
    display: block;
    margin: 0 0 4px;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    resize: vertical;
  }
  .hint {
    margin: 4px 0 12px;
    color: var(--color-text-muted);
    font-size: 12px;
  }
  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    inline-size: 1.75rem;
    block-size: 1.75rem;
    min-height: 0;
    padding: 0;
  }
</style>
