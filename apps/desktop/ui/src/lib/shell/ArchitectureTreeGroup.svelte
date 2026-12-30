<script lang="ts">
  // **Architecture** under a workspace (SM-RG-11): its row opens the element list, and its arrow shows one
  // row per planning view, each opening as its own screen. Its ⋯ menu, which a right click opens too, is the
  // one menu of the register (SM-RG-57): what is offered is read when it opens, and done on the element list.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-11
  // spec: ordin-desktop/components/ScreensModule#SM-RG-57
  import { tick } from 'svelte';

  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { ServiceError } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { answersAll } from '../backend/groups';
  import { LEANIX_COMMANDS } from '../views/register/leanix-import.svelte';
  import { askRegister, type RegisterAct, registerEntries, type RegisterEntry, viewOf } from '../views/register/register-menu';
  import { outcome, REGISTER_SCREEN, REGISTER_VIEWS, registerAt, type RegisterView, sharingOf } from '../views/register/register-model';
  import { teamPlaceOf } from '../views/register/registers.svelte';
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
  const openView = (view: RegisterView): void => openScreen(app, backend.id, workspaceId, makeKey(REGISTER_SCREEN, view));

  let host = $state<HTMLElement | null>(null);
  let menuOpen = $state(false);
  /** `null` in a workspace with no register. */
  let entries = $state.raw<RegisterEntry[] | null>([]);
  let error = $state.raw<ServiceError | null>(null);
  let reading = false;
  const items = (): HTMLElement[] => [...(host?.querySelectorAll<HTMLElement>('[role="menu"] button') ?? [])];
  async function read(): Promise<void> {
    const [choice, all, now, team] = await Promise.all([
      backend.handle.call('register.workspace', { workspace_id: workspaceId }),
      backend.handle.call('register.list', {}),
      registerAt(backend.handle, { in: 'main', workspace_id: workspaceId }).call('register.status', {}),
      teamPlaceOf(backend, workspaceId),
    ]);
    const [used, registers, status] = [outcome(choice), outcome(all), outcome(now)];
    const failed = used.error ?? registers.error;
    error = failed === null ? null : { ...failed, action: 'try_again' };
    if (used.value === null || registers.value === null) entries = [];
    else {
      const main = used.value.main ?? null;
      entries = main === null ? null : registerEntries({
        register: main.name, tier: 'local', ...sharingOf(status.value), changes: status.value?.changes ?? 0, others: registers.value.filter((r) => r.id !== main.id).length, team: team !== null && !team.waits, leanix: answersAll(backend, LEANIX_COMMANDS),
      });
    }
  }
  async function openMenu(): Promise<void> {
    if (reading) return;
    reading = true;
    await read();
    reading = false;
    menuOpen = true;
    await tick();
    items()[0]?.focus();
  }
  function closeMenu(): void {
    menuOpen = false;
    host?.querySelector<HTMLElement>('[aria-haspopup]')?.focus();
  }
  function choose(act: RegisterAct | null): void {
    menuOpen = false;
    if (act !== null) askRegister(backend.id, workspaceId, act);
    const view = act === null ? null : viewOf(act);
    if (view === null) openElements();
    else openView(view);
  }
  function inMenu(event: KeyboardEvent): void {
    event.stopPropagation();
    if (event.key === 'Escape') return closeMenu();
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    all[(at + (event.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length]?.focus();
  }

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
  <div class="tree-line" bind:this={host}>
    <button type="button" class="tree-toggle" class:open tabindex="-1" aria-label={open ? t('tree-architecture-hide') : t('tree-architecture-show')} title={open ? t('tree-architecture-hide') : t('tree-architecture-show')} onclick={toggle}>
      <Icon name="chev" size="twist" />
    </button>
    <button type="button" class="tree-row leaf" onclick={openElements} oncontextmenu={(e) => { e.preventDefault(); void openMenu(); }}><span class="icon-tile"><Icon name="sheet" /></span>{t('tree-architecture')}</button>
    <span class="tree-actions" class:shown={menuOpen}>
      <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuOpen} aria-label={t('more-actions-for', { name: t('tree-architecture') })} title={t('more-actions-tip')} onclick={() => (menuOpen ? closeMenu() : void openMenu())}><Icon name="more" /></button>
    </span>
    {#if menuOpen}
      <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: t('tree-architecture') })} onkeydown={inMenu}>
        <ErrorLine {error} onretry={() => void read()} />
        {#if entries === null}<button type="button" role="menuitem" onclick={() => choose(null)}>{t('register-choose-one')}</button>{/if}
        {#each entries ?? [] as e (e.act)}{#if e.starts}<hr />{/if}<button type="button" role="menuitem" class:danger={e.danger} onclick={() => choose(e.act)}>{e.words}</button>{/each}
      </div>
    {/if}
  </div>
  {#if open}
    <div role="group" class="tree-group">
      {#each REGISTER_VIEWS as v (v.view)}
        <div role="treeitem" aria-selected="false" tabindex="-1" class="tree-leaf">
          <button type="button" class="tree-row leaf view" onclick={() => openView(v.view)}><span class="icon-tile"><Icon name="chart" /></span>{t(v.label)}</button>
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
  hr {
    inline-size: 100%;
    margin: var(--space-04) 0;
    border: 0;
    border-block-start: 1px solid var(--color-line);
  }
  .tree-group {
    display: flex;
    flex-direction: column;
  }
  .view {
    padding-inline-start: calc(2px + 28px + 23px);
  }
</style>
