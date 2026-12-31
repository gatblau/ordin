<script lang="ts">
  // Settings › LeanIX (SM-LX-5, SM-LX-4): one main action at a time — **Connect LeanIX** when not connected,
  // **Sign in again** once the sign-in has ended — and, when connected, the workspace name, **Disconnect…**
  // in the panel's ⋯ menu and **Recent changes**. There is no token field anywhere.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-LX-4
  // spec: ordin-desktop/components/ScreensModule#SM-LX-5
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { LeanixChangeOut } from '../../service-api/types.gen';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { appOrNull } from '../fixed/util';
  import { LeanixModel, RETRYABLE } from './leanix-model.svelte';

  interface Props {
    backend: BackendState;
    workspaceId?: string | null;
    model?: LeanixModel;
  }
  let { backend, workspaceId = null, model: given }: Props = $props();
  const app = appOrNull();

  function workspace(): string | null {
    if (workspaceId !== null) return workspaceId;
    if (app !== null && app.shell.openBackend === backend.id && app.shell.openWorkspace !== null) return app.shell.openWorkspace;
    return backend.workspaces[0]?.id ?? null;
  }

  // svelte-ignore state_referenced_locally
  const model = given ?? new LeanixModel(backend.handle, workspace);
  let menuOpen = $state(false);

  onMount(() => {
    if (given === undefined) void model.load();
  });

  /** "Change Customer Analytics · Applied". */
  function rowText(c: LeanixChangeOut): string {
    const what = t(`settings-leanix-change-kind-${c.kind.replaceAll('_', '-')}`, { name: c.target_name });
    return t('settings-leanix-change-row', { what, state: t(`settings-leanix-change-state-${c.state.replaceAll('_', '-')}`) });
  }

  /** A refusal's reason as a sentence; a bare code is never shown (11 §6). */
  function reasonText(c: LeanixChangeOut): string {
    const reason = c.reason ?? '';
    return reason === '' || /^[A-Z0-9_]+$/.test(reason) ? t('settings-leanix-change-refused') : reason;
  }

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }
</script>

<section class="leanix settings-section" aria-labelledby="settings-leanix-heading">
  <div class="tree-line heading">
    <h3 id="settings-leanix-heading">{t('settings-section-leanix')}</h3>
    {#if model.state === 'connected' || model.state === 'needs_sign_in'}
      <span class="tree-actions shown">
        <button type="button" class="tree-action" aria-haspopup="menu" aria-expanded={menuOpen} aria-label={t('more-actions-for', { name: t('settings-section-leanix') })} title={t('more-actions-tip')} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" /></button>
      </span>
      {#if menuOpen}
        <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: t('settings-section-leanix') })} use:focusFirst onkeydown={(e) => { if (e.key === 'Escape') { e.preventDefault(); menuOpen = false; } }}>
          <button type="button" role="menuitem" class="danger" onclick={() => { menuOpen = false; model.confirmDisconnect = true; }}><Icon name="remove" />{t('settings-leanix-disconnect')}</button>
        </div>
      {/if}
    {/if}
  </div>

  {#if model.state === 'not_connected'}
    <form
      class="field-stack"
      onsubmit={(e) => {
        e.preventDefault();
        void model.connect();
      }}
    >
      <label>
        {t('settings-leanix-address')}
        <input
          type="text"
          bind:value={model.address}
          placeholder={t('settings-leanix-address-placeholder')}
          autocomplete="off"
          aria-invalid={model.fieldError !== null ? 'true' : undefined}
          aria-describedby="settings-leanix-address-hint"
        />
      </label>
      {#if model.fieldError !== null}<p class="invalid" role="alert">{model.fieldError.message}</p>{/if}
      <p id="settings-leanix-address-hint" class="hint">{t('settings-leanix-address-hint')}</p>
      <p class="hint first-connect">{t('settings-leanix-first-connect')}</p>
      <p>{t('settings-leanix-intro')}</p>
      <div class="row-actions">
        <button type="submit" data-default="true" disabled={!model.canConnect}>{model.waiting ? t('settings-leanix-waiting') : t('settings-leanix-connect')}</button>
      </div>
      {#if model.waiting}<p role="status" aria-live="polite">{t('settings-leanix-waiting-line')}</p>{/if}
    </form>
  {:else if model.state === 'needs_sign_in'}
    <p>{t('settings-leanix-sign-in-ended')}</p>
    <p class="hint">{model.status?.workspace?.workspace ?? ''}</p>
    <div class="row-actions">
      <button type="button" data-default="true" disabled={model.waiting} onclick={() => void model.signInAgain()}>{model.waiting ? t('settings-leanix-waiting') : t('settings-leanix-sign-in-again')}</button>
    </div>
    {#if model.waiting}<p role="status" aria-live="polite">{t('settings-leanix-waiting-line')}</p>{/if}
  {:else if model.state === 'connected'}
    <p>{t('settings-leanix-connected', { workspace: model.status?.workspace?.workspace ?? '' })}</p>
    <p class="hint">{model.status?.workspace?.host ?? ''}</p>
    <h4>{t('settings-leanix-recent-changes')}</h4>
    {#if model.changes.length === 0}
      <p class="hint">{t('settings-leanix-no-changes')}</p>
    {:else}
      <ul class="changes">
        {#each model.changes as c (c.change_id)}
          <li class="setting-row">
            <span class="grow">
              {rowText(c)}
              {#if RETRYABLE.has(c.state)}<span class="hint reason">{reasonText(c)}</span>{/if}
              {#if c.state === 'unknown_outcome'}<span class="hint reason">{t('settings-leanix-change-unknown')}</span>{/if}
            </span>
            {#if RETRYABLE.has(c.state)}
              <button type="button" class="small" onclick={() => void model.tryAgain(c.change_id)}>{t('settings-leanix-try-again')}</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <ErrorLine error={model.changesError} onretry={() => void model.loadChanges()} />
  {/if}
  <ErrorLine error={model.error} onretry={() => void model.load()} />
</section>

{#if model.confirmDisconnect}
  <ConfirmDialog
    title={t('settings-leanix-disconnect-title')}
    body={t('settings-leanix-disconnect-body')}
    verb={t('settings-leanix-disconnect-verb')}
    initialFocus="cancel"
    onconfirm={() => void model.disconnect()}
    oncancel={() => (model.confirmDisconnect = false)}
  />
{/if}

<style>
  .leanix {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .leanix p,
  .leanix h4 {
    margin: 0;
  }
  .leanix > h4 {
    font-size: 13px;
    font-weight: 600;
  }
  .heading h3 {
    flex: 1;
  }
  .changes {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .reason {
    display: block;
  }
</style>
