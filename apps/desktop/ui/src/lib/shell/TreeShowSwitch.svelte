<script lang="ts">
  // Show: Documents · Code (SM-CG-5.1, UX-A19): two toggle buttons above a workspace's tree groups, drawn only
  // while the workspace links a code repository. One always stays on; the choice is kept per workspace in
  // `ordin.view.tree.show`. Hiding a group hides its rows only.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CG-5
  import { t } from '../i18n/fluent';
  import type { TreeShow } from '../store/view-prefs';
  import type { BackendState } from '../store/backend-state.svelte';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    show: TreeShow;
    onchange: (show: TreeShow) => void;
  }
  let { backend, workspaceId, show, onchange }: Props = $props();

  let linksCode = $state(false);
  const revision = $derived(backend.workspaceRevision(workspaceId));

  $effect(() => {
    void revision;
    void backend.handle.call('workspaces.links', { workspace_id: workspaceId }).then((out) => {
      linksCode = out.kind === 'ok' && out.result.some((l) => l.kind === 'git_repository_folder');
      // With no code repository the switch is not drawn and both groups are shown.
      if (out.kind === 'ok' && !linksCode && !show.documents) onchange({ documents: true, code: true });
    });
  });

  // Pressing the only one pressed changes nothing (Error Table: "Pressing the only pressed button").
  function press(which: keyof TreeShow): void {
    const next = { ...show, [which]: !show[which] };
    if (!next.documents && !next.code) return;
    onchange(next);
  }
</script>

{#if linksCode}
  <div class="show-switch" role="group" aria-label={t('rail-show-documents-code')} data-testid="rail-show-documents-code">
    <button type="button" class="small" aria-pressed={show.documents} onclick={() => press('documents')}>{t('tree-documents')}</button>
    <button type="button" class="small" aria-pressed={show.code} onclick={() => press('code')}>{t('tree-code')}</button>
  </div>
{/if}

<style>
  .show-switch {
    display: flex;
    gap: var(--space-04, 4px);
    padding-block: var(--space-04, 4px);
    padding-inline-start: calc(2px + 28px);
  }
</style>
