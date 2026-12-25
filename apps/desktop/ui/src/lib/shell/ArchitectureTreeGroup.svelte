<script lang="ts">
  // **Architecture** under a workspace (SM-RG-11): its row opens the element list, and its arrow shows one
  // row per planning view, each opening as its own screen. The register is the same in every workspace, so
  // the group reads nothing and has no count and no menu; the screens hold the actions.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-11
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { BackendState } from '../store/backend-state.svelte';
  import { REGISTER_SCREEN, REGISTER_VIEWS, type RegisterView } from '../views/register/register-model';
  import { getApp } from './context';
  import { openScreen } from './open-item';
  import { makeKey } from './screens';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    initiallyOpen?: boolean;
  }
  let { backend, workspaceId, initiallyOpen = false }: Props = $props();

  const app = getApp();
  // svelte-ignore state_referenced_locally
  let open = $state(initiallyOpen);
  const toggle = (): void => {
    open = !open;
  };
  function openElements(): void {
    open = true;
    openScreen(app, backend.id, workspaceId, REGISTER_SCREEN);
  }
  const openView = (view: RegisterView, label: string): void => openScreen(app, backend.id, workspaceId, makeKey(REGISTER_SCREEN, view), { title: t(label) });

  function onkeydown(event: KeyboardEvent): void {
    if (event.target !== event.currentTarget) return;
    if ((event.key === 'ArrowRight' && !open) || (event.key === 'ArrowLeft' && open)) {
      event.preventDefault();
      event.stopPropagation();
      toggle();
    }
  }
</script>

<div role="treeitem" aria-selected="false" aria-expanded={open} tabindex="-1" class="tree-leaf" data-testid="architecture-tree" {onkeydown}>
  <div class="tree-line">
    <button type="button" class="tree-toggle" class:open tabindex="-1" aria-label={open ? t('tree-architecture-hide') : t('tree-architecture-show')} title={open ? t('tree-architecture-hide') : t('tree-architecture-show')} onclick={toggle}>
      <Icon name="chev" size="twist" />
    </button>
    <button type="button" class="tree-row leaf" onclick={openElements}><span class="icon-tile"><Icon name="sheet" /></span>{t('tree-architecture')}</button>
  </div>
  {#if open}
    <div role="group" class="tree-group">
      {#each REGISTER_VIEWS as v (v.view)}
        <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf">
          <button type="button" class="tree-row leaf view" onclick={() => openView(v.view, v.label)}><span class="icon-tile"><Icon name="chart" /></span>{t(v.label)}</button>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  /* The arrow sits in the space the row's padding leaves before its icon (tokens.css `.tree-row`). */
  .tree-toggle {
    position: absolute;
    inset-inline-start: 16px;
    z-index: 1;
    inline-size: 18px;
    block-size: 18px;
    min-height: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: none;
    color: var(--color-text-muted);
    border-radius: var(--radius-sm);
    padding: 0;
  }
  .tree-toggle:hover {
    background: var(--color-line);
  }
  .tree-group {
    display: flex;
    flex-direction: column;
  }
  .view {
    padding-inline-start: calc(2px + 28px + 23px);
  }
</style>
