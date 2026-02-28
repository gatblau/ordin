<script lang="ts">
  // The line under a folder row (SM-FO-5, SM-FO-7): a done line, the Move to Bin line with **Undo**, or a
  // refusal with its en-GB sentence.
  import { t } from '../i18n/fluent';
  import ErrorLine from '../views/ErrorLine.svelte';
  import type { FolderActions } from './folder-actions.svelte';

  interface Props {
    actions: FolderActions;
    placeId: string;
    folder: string;
    style?: string;
  }
  let { actions, placeId, folder, style = '' }: Props = $props();
  const line = $derived(actions.lineAt(placeId, folder));
</script>

{#if line !== null}
  <ErrorLine error={line.error} />
  {#if line.text !== null}
    <p class="tree-empty folder-line" role="status" {style}>
      {line.text}
      {#if actions.hasUndoAt(placeId, folder)}<button type="button" class="link" onclick={() => void actions.undoBin()}>{t('folder-undo')}</button>{/if}
    </p>
  {/if}
{/if}

<style>
  .folder-line {
    margin: 0;
    color: var(--color-text-muted);
    font-size: 12px;
  }
</style>
