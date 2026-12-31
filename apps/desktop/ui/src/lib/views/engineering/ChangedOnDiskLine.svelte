<script lang="ts">
  // SM-FBR-2: drawn above an editor's text when its file changed on disk while it holds unsaved edits.
  // **Reload** takes the file from disk after a confirmation (the edits are lost); **Keep mine** hides the
  // line, and a later save is checked against the file as it was read.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-2
  import { t } from '../../i18n/fluent';
  import ConfirmDialog from '../ConfirmDialog.svelte';

  interface Props {
    onreload: () => void;
    onkeep: () => void;
  }
  let { onreload, onkeep }: Props = $props();
  let confirming = $state(false);
</script>

<p class="changed-on-disk" role="status" data-testid="editor-changed-on-disk">
  <span>{t('editor-changed-on-disk')}</span>
  <button type="button" class="small" data-testid="editor-reload" onclick={() => (confirming = true)}>{t('editor-reload')}</button>
  <button type="button" class="small" data-testid="editor-keep-mine" onclick={onkeep}>{t('engineering-keep-yours')}</button>
</p>
{#if confirming}
  <ConfirmDialog
    title={t('editor-reload-confirm')}
    body=""
    verb={t('editor-reload')}
    destructive
    onconfirm={() => {
      confirming = false;
      onreload();
    }}
    oncancel={() => (confirming = false)}
  />
{/if}

<style>
  .changed-on-disk {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-06);
    margin: 0;
    font-size: 13px;
  }
  .changed-on-disk > span {
    flex: 1 1 auto;
  }
</style>
