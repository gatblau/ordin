<script lang="ts">
  // The dialogs of one tree group's folder actions (`folder-actions.svelte.ts`): the name dialog (SM-FO-3,
  // SM-FO-4), the Move to Bin question (SM-FO-5) and the folder picker of Add files… (SM-FO-6, SM-FO-7).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FO-5
  //
  // SM-LF-7: when links are filed in the folder, the question says how many move and where.
  // spec: ordin-desktop/components/ScreensModule#SM-LF-7
  import { t } from '../i18n/fluent';
  import type { BackendState } from '../store/backend-state.svelte';
  import ConfirmDialog from '../views/ConfirmDialog.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import type { FolderActions } from './folder-actions.svelte';
  import FolderNameDialog from './FolderNameDialog.svelte';
  import FolderPicker from './FolderPicker.svelte';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    actions: FolderActions;
  }
  let { backend, workspaceId, actions }: Props = $props();
</script>

{#if actions.naming !== null}
  {@const naming = actions.naming}
  {#if naming.mode === 'new'}
    <FolderNameDialog title={t('folder-new-title', { folder: naming.target.name })} verb={t('folder-create')} onsubmit={(name) => actions.submitName(name)} oncancel={() => (actions.naming = null)} />
  {:else}
    <FolderNameDialog title={t('folder-rename-title', { name: naming.target.name })} verb={t('folder-rename')} initial={naming.target.name} onsubmit={(name) => actions.submitName(name)} oncancel={() => (actions.naming = null)} />
  {/if}
{/if}
{#if actions.binning !== null}
  {@const links = actions.binLinks}
  <ConfirmDialog title={links === null ? t('folder-bin-confirm', { name: actions.binning.name }) : t('folder-bin-confirm-links', { name: actions.binning.name, links: links.count, parent: links.parent })} verb={t('doc-bin-verb')} onconfirm={() => void actions.confirmBin()} oncancel={() => (actions.binning = null)}>
    <ErrorLine error={actions.binError} />
  </ConfirmDialog>
{/if}
{#if actions.adding !== null}
  {@const adding = actions.adding}
  <FolderPicker {backend} {workspaceId} roots={adding.roots} start={adding.start} verb={t('files-add-here')} onchoose={(target) => actions.addHere(target)} oncancel={() => (actions.adding = null)} />
{/if}
