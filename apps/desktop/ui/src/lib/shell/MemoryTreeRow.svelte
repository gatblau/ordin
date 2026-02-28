<script lang="ts">
  // The Memory row under a workspace (SM-MRC-1, amended February 2026; user decision): its main action opens
  // What Ordin remembers, and its ⋯ menu (or a right-click on the row) holds **Clear memory…**, which opens
  // the same Forget everything dialog as the Memory screen's menu (SM-FE-1 to SM-FE-3) for this workspace:
  // the count, the workspace's name typed to confirm, then `memory.forget_everything`. Offered where the
  // Memory screen offers it: a local backend that answers `memory.forget_everything`.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-MRC-1
  import { answers } from '../backend/groups';
  import type { ServiceError } from '../backend/backend';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { BackendState } from '../store/backend-state.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import ForgetEverythingDialog from '../views/fixed/ForgetEverythingDialog.svelte';
  import { ForgetEverything } from '../views/fixed/forget-everything.svelte';
  import { appOrNull } from '../views/fixed/util';
  import { openScreen } from './open-item';
  import { SCREEN_IDS } from './screens';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    /** The menu is open when drawn (a preview or a test). */
    initialMenu?: boolean;
  }
  let { backend, workspaceId, initialMenu = false }: Props = $props();

  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  let menuOpen = $state(initialMenu);
  let forgetting = $state<ForgetEverything | null>(null);
  let error = $state<ServiceError | null>(null);
  const clearOffered = $derived(backend.handle.kind === 'local' && answers(backend, 'memory.forget_everything'));
  const workspaceName = $derived(backend.workspaces.find((w) => w.id === workspaceId)?.name ?? '');

  function openMemory(): void {
    if (app !== null) openScreen(app, backend.id, workspaceId, SCREEN_IDS.memory);
  }

  /** **Clear memory…**: the count first; a failure is drawn under the row. */
  async function askClear(): Promise<void> {
    menuOpen = false;
    error = null;
    const model = new ForgetEverything(backend.handle, { workspace: workspaceId }, workspaceName);
    const failed = await model.open();
    if (failed !== null) error = failed;
    else forgetting = model;
  }

  function forgotten(facts: number): void {
    forgetting = null;
    app?.shell.announce(t('forget-everything-done', { facts }));
    // SM-FE-3: an open Memory screen reads this workspace's memory again.
    backend.memoryForgotten += 1;
  }

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }
</script>

<div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf">
  <div class="tree-line">
    <button
      type="button"
      class="tree-row leaf"
      onclick={openMemory}
      oncontextmenu={(e) => {
        if (!clearOffered) return;
        e.preventDefault();
        menuOpen = true;
      }}><span class="icon-tile" data-tint="memory"><Icon name="memory" /></span>{t('tree-memory')}</button
    >
    {#if clearOffered}
      <span class="tree-actions" class:shown={menuOpen}>
        <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuOpen} aria-label={t('more-actions-for', { name: t('tree-memory') })} title={t('more-actions-tip')} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" /></button>
      </span>
      {#if menuOpen}
        <div
          role="menu"
          tabindex="-1"
          class="tree-menu-list"
          aria-label={t('tree-node-menu', { name: t('tree-memory') })}
          use:focusFirst
          onkeydown={(e) => {
            if (e.key !== 'Escape') return;
            e.preventDefault();
            menuOpen = false;
          }}
        >
          <button type="button" role="menuitem" class="danger" onclick={() => void askClear()}><Icon name="bin" />{t('tree-memory-clear')}</button>
        </div>
      {/if}
    {/if}
  </div>
  <ErrorLine {error} />
</div>
{#if forgetting !== null}
  <ForgetEverythingDialog model={forgetting} name={workspaceName} onforgotten={forgotten} oncancel={() => (forgetting = null)} />
{/if}
