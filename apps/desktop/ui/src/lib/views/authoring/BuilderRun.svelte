<script lang="ts">
  // A builder run (SM-AB-5; instance = the run id) and an improve run's proposal (SM-AB-6). One main
  // action: **Add to my agents** for a passed build or fix (SM-AB-11), **Apply the ticked changes** while
  // a proposal has entries to apply, else **Read the report**; the rest is in the ⋯ menu, where every
  // run has **Show in folder** (SM-AB-14).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AB-5
  // spec: ordin-desktop/components/ScreensModule#SM-AB-6
  // spec: ordin-desktop/components/ScreensModule#SM-AB-11
  // spec: ordin-desktop/components/ScreensModule#SM-AB-14
  // spec: ordin-desktop/components/ScreensModule#SM-AB-16
  import { onMount } from 'svelte';

  import MarkdownView from '../../blocks/MarkdownView.svelte';
  import { t } from '../../i18n/fluent';
  import type { ScreenProps } from '../../shell/screens';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import Icon from '../../icons/Icon.svelte';
  import { getApp } from '../../shell/context';
  import { openScreen } from '../../shell/open-item';
  import { makeKey, SCREEN_IDS } from '../../shell/screens';
  import { showInFolderText } from '../../shell/move.svelte';
  import { BuilderRunModel, mainAction, shortRunId, statusMessage, stopMessage, waived } from './builder-run.svelte';

  let { backend, workspaceId, instance }: ScreenProps = $props();
  const app = getApp();
  const c = new BuilderRunModel(backend.handle, instance ?? '');
  let menuFor = $state<string | null>(null);
  let runMenu = $state(false);

  /** **Open** after an add: the agent's page in the workspace, else its library entry to finish there. */
  function openAdded(): void {
    const added = c.added;
    if (added === null || app === null) return;
    const key = added.instance !== null ? makeKey(SCREEN_IDS.agents, added.instance) : makeKey(SCREEN_IDS.library, added.identifier);
    openScreen(app, backend.id, workspaceId, key, added.name === '' ? undefined : { title: added.name });
  }

  onMount(() => {
    void c.load();
    void c.readNewer(workspaceId);
  });

  const view = $derived(c.view);
  const failing = $derived(view === null ? [] : view.open_failures.filter((v) => !waived(view, v)));
  const main = $derived(view === null ? 'report' : mainAction(view, c.newer));
</script>

<section class="builder-run" aria-labelledby="builder-run-heading">
  <h2 id="builder-run-heading" tabindex="-1" data-region-focus>{t('builder-run-title')}</h2>
  <ErrorLine error={c.error} onretry={() => void c.load()} />
  {#if view !== null}
    <p class="status">{t(statusMessage(view.status))} · {t('builder-run-round', { round: view.round, cap: view.round_cap })}</p>
    {#if view.stop_reason != null}<p class="stop">{t(stopMessage(view.stop_reason))}</p>{/if}
    {#if c.newer !== null}<p class="newer" role="status">{t('builder-run-newer', { run: shortRunId(c.newer.id) })}</p>{/if}

    <h3>{t('builder-run-verdicts')}</h3>
    <ul class="verdicts">
      {#each view.verdicts as v (`${v.part}/${v.criterion}`)}
        <li><span class="part">{v.part}</span> <span class="criterion">{v.criterion}</span> <span class:fail={!v.pass}>{t(v.pass ? 'builder-verdict-pass' : 'builder-verdict-fail')}</span></li>
      {/each}
    </ul>

    {#if failing.length > 0}
      <h3>{t('builder-run-failing')}</h3>
      <ul class="failing">
        {#each failing as v (`${v.part}/${v.criterion}`)}
          {@const key = `${v.part}/${v.criterion}`}
          <li>
            <span class="part">{v.part}</span> <span class="criterion">{v.criterion}</span>
            {#if v.feedback !== ''}<span class="feedback">{v.feedback}</span>{/if}
            <button type="button" class="tree-action" aria-haspopup="menu" aria-label={t('more-actions-for', { name: v.criterion })} title={t('more-actions-tip')} aria-expanded={menuFor === key} onclick={() => (menuFor = menuFor === key ? null : key)}><Icon name="more" /></button>
            {#if menuFor === key}
              <div class="menu" role="menu">
                <button type="button" role="menuitem" onclick={() => { menuFor = null; c.askWaive(v); }}>{t('builder-waive')}</button>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if view.waivers.length > 0}
      <ul class="waived">
        {#each view.waivers as w (`${w.part}/${w.criterion}`)}<li>{w.part} {w.criterion} · {t('builder-run-waived')}</li>{/each}
      </ul>
    {/if}

    {#if view.proposals.length > 0}
      <h3>{t('builder-proposals')}</h3>
      <ul class="proposals">
        {#each view.proposals as p (p.entry)}
          <li>
            {#if p.part != null && p.accepted_at == null}
              <label><input type="checkbox" checked={c.ticked.has(p.entry)} onchange={() => c.toggle(p.entry)} /> {p.feedback}</label>
            {:else if p.accepted_at != null}
              <span>{p.feedback} · {t('builder-proposal-applied')}</span>
            {:else}
              <span>{p.feedback} · {t('builder-proposal-cannot', { reason: p.reason ?? '' })}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}

    <div class="actions">
      {#if main === 'apply'}
        <button type="button" data-default="true" disabled={c.busy || c.ticked.size === 0} onclick={() => void c.applyTicked()}>{t('builder-apply-ticked')}</button>
      {:else if main === 'add'}
        <button type="button" data-default="true" disabled={c.adding} onclick={() => void c.addToMyAgents(workspaceId)}>{t('builder-add-to-my-agents')}</button>
      {:else}
        <button type="button" data-default="true" onclick={() => (c.showReport = !c.showReport)}>{t('builder-run-read-report')}</button>
      {/if}
      <button type="button" class="tree-action run-more" aria-haspopup="menu" aria-label={t('more-actions-for', { name: t('builder-run-title') })} title={t('more-actions-tip')} aria-expanded={runMenu} onclick={() => (runMenu = !runMenu)}><Icon name="more" /></button>
      {#if runMenu}
        <div class="menu" role="menu">
          {#if main !== 'report'}
            <button type="button" role="menuitem" onclick={() => { runMenu = false; c.showReport = !c.showReport; }}>{t('builder-run-read-report')}</button>
          {/if}
          <button type="button" role="menuitem" class="show-folder" onclick={() => { runMenu = false; void c.showInFolder(workspaceId); }}>{showInFolderText()}</button>
        </div>
      {/if}
    </div>
    {#if c.folderError?.code === 'AUTHR_FIELDS_INVALID'}
      <p class="folder-missing" role="status">{t('builder-run-folder-missing')}</p>
    {:else}
      <ErrorLine error={c.folderError} onretry={() => void c.showInFolder(workspaceId)} />
    {/if}
    {#if main === 'add'}
      <p class="added" role="status" aria-live="polite">
        {#if c.adding}
          {t('builder-adding')}
        {:else if c.added !== null}
          {t(c.added.instance !== null ? 'builder-added' : 'builder-added-finish', { agent: c.added.name })}
          <button type="button" class="small" onclick={openAdded}>{t('card-open')}</button>
        {/if}
      </p>
      <ErrorLine error={c.addError} onretry={() => void c.addToMyAgents(workspaceId)} />
    {/if}
    {#if c.showReport}
      <section class="report" aria-label={t('builder-run-report')}><MarkdownView source={view.report} /></section>
    {/if}
  {/if}
</section>

{#if c.asking !== null}
  <ConfirmDialog
    title={t('builder-waive-title')}
    body={t('builder-waive-body')}
    verb={t('builder-waive')}
    destructive={false}
    onconfirm={() => void c.waive()}
    oncancel={() => c.cancelWaive()}
  />
{/if}

<style>
  .builder-run {
    gap: var(--space-14);
    max-inline-size: 820px;
  }
  .builder-run > h2 {
    font-size: 19px;
  }
  h3 {
    font-size: 14px;
    margin: 0;
  }
  .status,
  .stop,
  .newer {
    margin: 0;
    font-size: 13px;
  }
  .verdicts,
  .failing,
  .waived,
  .proposals {
    margin: 0;
    padding-inline-start: 18px;
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
    font-size: 13px;
  }
  .part {
    font-weight: 600;
  }
  .fail {
    color: var(--color-danger-text, var(--color-text));
  }
  .feedback {
    color: var(--color-text-secondary);
  }
  .menu {
    display: inline-flex;
  }
  .actions {
    display: flex;
    gap: var(--space-sm);
  }
  .added,
  .folder-missing {
    margin: 0;
    font-size: 13px;
    color: var(--color-text-secondary);
  }
</style>
