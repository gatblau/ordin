<script lang="ts">
  // The Commit pane's place in the side rail (SM-CP-1): below the tree, after a separator that is dragged
  // (or moved with the arrow keys) to split the rail's height; the height is kept per workspace in
  // `ordin.view.commit_pane_height`.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CP-1
  import { t } from '../i18n/fluent';
  import { COMMIT_PANE } from '../store/view-prefs';
  import CommitPane from '../views/engineering/CommitPane.svelte';
  import { closeCommitPane, commitPane } from '../views/engineering/commit-pane.svelte';
  import { getApp } from './context';

  const app = getApp();
  const STEP = 16;
  const target = $derived(commitPane.target);
  const backend = $derived(target === null ? undefined : app.stores.get(target.backend));
  let height = $state<number>(COMMIT_PANE.default);
  $effect(() => {
    if (target !== null) height = app.prefs.commitPaneHeight(target.workspaceId);
  });

  function setHeight(px: number): void {
    if (target === null) return;
    height = app.prefs.setCommitPaneHeight(target.workspaceId, px);
  }
  function key(event: KeyboardEvent): void {
    let next: number;
    // The pane grows upwards.
    if (event.key === 'ArrowUp') next = height + STEP;
    else if (event.key === 'ArrowDown') next = height - STEP;
    else if (event.key === 'Home') next = COMMIT_PANE.max;
    else if (event.key === 'End') next = COMMIT_PANE.min;
    else if (event.key === 'Enter') next = COMMIT_PANE.default;
    else return;
    event.preventDefault();
    setHeight(next);
  }
  function drag(event: PointerEvent): void {
    const startY = event.clientY;
    const start = height;
    const move = (e: PointerEvent): void => setHeight(start - (e.clientY - startY));
    const up = (): void => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  }
</script>

{#if target !== null && backend !== undefined}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a window splitter is focusable by WAI-ARIA) -->
  <div
    class="commit-separator"
    role="separator"
    aria-orientation="horizontal"
    aria-valuemin={COMMIT_PANE.min}
    aria-valuemax={COMMIT_PANE.max}
    aria-valuenow={height}
    aria-label={t('commit-pane-resize')}
    tabindex="0"
    onkeydown={key}
    onpointerdown={drag}
  ></div>
  <div class="commit-host" style:block-size={`${height}px`}>
    {#key `${target.backend}:${target.projectId}`}
      <CommitPane {backend} workspaceId={target.workspaceId} projectId={target.projectId} onclose={closeCommitPane} />
    {/key}
  </div>
{/if}

<style>
  .commit-separator {
    flex: none;
    block-size: 6px;
    margin-block: var(--space-04);
    border-block-start: 1px solid var(--color-line);
    cursor: row-resize;
    touch-action: none;
  }
  .commit-separator:hover,
  .commit-separator:focus-visible {
    border-block-start: 2px solid var(--color-accent, var(--color-line-strong));
  }
  .commit-host {
    flex: none;
    min-height: 0;
    overflow: auto;
  }
</style>
