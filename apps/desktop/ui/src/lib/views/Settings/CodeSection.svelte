<script lang="ts">
  // Settings › Code: **Open code in** (one switch per IDE, with the line saying what ticking does) and
  // **Code checking by language**: one row per offered language with its on switch and its helper's
  // state, checked when the section opens (ScreensModule.md SM-LHS-1 to SM-LHS-7; UX-A100; ADR-134).
  // A missing helper is installed from the row with the person's own toolchain; a missing toolchain
  // links to its download page. Choosing a helper's own file sits under **More**. Java is not offered
  // and never listed (PRJ-LSF-1). Person-facing words say "language helper".
  //
  // spec: ordin-desktop/components/ScreensModule#SM-NS-1
  // spec: ordin-desktop/components/ScreensModule#SM-LHS-1
  // spec: ordin-desktop/components/ScreensModule#SM-LHS-2
  import { onMount } from 'svelte';

  import { formatNumber } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import type { BackendState } from '../../store/backend-state.svelte';
  import type { LanguagePlugin } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { CodeModel, languageName, serverInUse } from './code-model.svelte';

  interface Props {
    backend: BackendState;
    model?: CodeModel;
  }
  let { backend, model: given }: Props = $props();
  // svelte-ignore state_referenced_locally
  const model = given ?? new CodeModel(backend.handle);

  onMount(() => {
    void model.load().then(() => model.checkAll());
    // SM-LHS-3: the polling stops when Settings closes.
    return () => model.close();
  });

  const seconds = (ms: number): string => formatNumber(ms / 1000, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const problemKey = (problem: string): string => `settings-code-helper-problem-${problem.replaceAll('_', '-')}`;
  const health = (plugin: LanguagePlugin) => model.health[plugin.language];
</script>

<section class="code settings-section" aria-labelledby="settings-code-heading">
  <h3 id="settings-code-heading">{t('settings-section-code')}</h3>
  <h4>{t('settings-code-open-in')}</h4>
  {#if model.ides.length === 0}
    <p>{t('settings-code-no-ide')}</p>
  {:else}
    <p class="intro">{t('settings-code-open-in-line')}</p>
    <ul class="list-rows ides">
      {#each model.ides as ide (ide.id)}
        <li>
          <label class="switch-line">
            <input type="checkbox" role="switch" checked={ide.enabled} onchange={(e) => void model.setIde(ide, e.currentTarget.checked)} />
            {ide.name}
          </label>
        </li>
      {/each}
    </ul>
  {/if}
  <h4>{t('settings-code-languages')}</h4>
  <p class="intro">{t('settings-code-languages-line')}</p>
  {#if model.languages.length === 0}
    <p>{t('settings-code-no-languages')}</p>
  {/if}
  <ul class="list-rows languages">
    {#each model.languages as plugin (plugin.id)}
      {@const name = serverInUse(plugin)}
      {@const row = health(plugin)}
      <li class="list-row" data-language={plugin.language}>
        <span class="grow">
          <b class="language">{languageName(plugin.language)}</b>
          {#if plugin.enabled}
            {#if row === 'checking'}
              <small class="state" data-state="checking">{t('settings-code-helper-checking')}</small>
            {:else if row?.state === 'ready'}
              <small class="state" data-state="ready">{t('settings-code-helper-ready', { name, version: row.version ?? '', seconds: seconds(row.answer_ms ?? 0) })}</small>
            {:else if row?.state === 'not_installed'}
              <small class="state" data-state="not_installed">{t('settings-code-helper-not-installed', { name })}</small>
            {:else if row?.state === 'cannot_install'}
              <small class="state" data-state="cannot_install">{t(`settings-code-helper-cannot-install-${plugin.language}`, { name })}</small>
            {:else if row?.state === 'not_working'}
              <small class="state" data-state="not_working">{t(problemKey(row.problem ?? 'no_answer'), { name })}</small>
            {:else if row?.state === 'installing'}
              <small class="state" data-state="installing">{t('settings-code-helper-installing', { name })}</small>
              {@const lines = row.install_lines ?? []}
              {#if lines.length > 0}
                <small class="muted latest">{lines[lines.length - 1]}</small>
              {/if}
            {/if}
            <!-- SM-LHS-4: an install that did not work, with its lines behind Show details. -->
            {#if row && row !== 'checking' && row.install_failed === true}
              <small class="install-failed">{t('settings-code-helper-install-failed', { name })}</small>
              <button type="button" class="link small" aria-expanded={model.details[plugin.language] ?? false} onclick={() => model.toggleDetails(plugin.language)}>
                {t(model.details[plugin.language] ? 'settings-code-helper-hide-details' : 'settings-code-helper-show-details')}
              </button>
              {#if model.details[plugin.language]}
                <pre class="details">{(row.install_lines ?? []).join('\n')}</pre>
              {/if}
            {/if}
          {/if}
          <!-- SM-LHS-6: choosing the helper's own file, under More. -->
          {#if model.more[plugin.language]}
            {#if plugin.server_path}
              <small class="set-path muted">{t('settings-code-helper-set-path', { path: plugin.server_path })}</small>
            {/if}
            <span class="more-actions">
              <button type="button" class="small" onclick={() => void model.choosePath(plugin)}>{t('settings-code-helper-choose', { name })}</button>
              {#if plugin.server_path}
                <button type="button" class="small" onclick={() => void model.setPath(plugin, null)}>{t('settings-code-helper-clear')}</button>
              {/if}
            </span>
          {/if}
          <ErrorLine error={model.pathErrors[plugin.language] ?? null} />
        </span>
        <span class="row-actions">
          <label class="switch-line">
            <input type="checkbox" role="switch" checked={plugin.enabled} aria-label={t('settings-code-on-for', { language: languageName(plugin.language) })} onchange={(e) => void model.configure(plugin, { enabled: e.currentTarget.checked })} />
            {t('settings-code-on')}
          </label>
          {#if plugin.approved_servers.length > 1}
            <select value={name} aria-label={t('settings-code-server-for', { language: languageName(plugin.language) })} onchange={(e) => void model.configure(plugin, { chosen_server: e.currentTarget.value })}>
              {#each plugin.approved_servers as server (server)}<option value={server}>{server}</option>{/each}
            </select>
          {/if}
          {#if plugin.enabled && row && row !== 'checking'}
            {#if row.state === 'not_installed'}
              <button type="button" class="small primary" onclick={() => void model.install(plugin)}>{t('settings-code-helper-install')}</button>
            {:else if row.state === 'cannot_install'}
              {#if row.toolchain_page}
                <button type="button" class="small" onclick={() => void model.openToolchainPage(row.toolchain_page ?? '')}>{t(`settings-code-helper-get-${plugin.language}`)}</button>
              {/if}
              <button type="button" class="small" onclick={() => void model.check(plugin)}>{t('settings-code-helper-check-again')}</button>
            {:else if row.state === 'not_working'}
              <button type="button" class="small" onclick={() => void model.check(plugin)}>{t('settings-code-helper-check-again')}</button>
              {#if row.problem !== 'path_invalid'}
                <button type="button" class="small" onclick={() => void model.install(plugin)}>{t('settings-code-helper-reinstall')}</button>
              {/if}
            {:else if row.state === 'ready'}
              <button type="button" class="small" onclick={() => void model.check(plugin)}>{t('settings-code-helper-check-again')}</button>
            {/if}
          {/if}
          <button type="button" class="link small" aria-expanded={model.more[plugin.language] ?? false} onclick={() => model.toggleMore(plugin.language)}>
            {t(model.more[plugin.language] ? 'settings-code-helper-less' : 'settings-code-helper-more')}
          </button>
        </span>
      </li>
    {/each}
  </ul>
  <p class="done-line" role="status" aria-live="polite">{model.done}</p>
  <ErrorLine error={model.error} onretry={() => void model.load()} />
</section>

<style>
  .muted,
  .set-path {
    color: var(--color-text-muted);
  }
  .state,
  .latest,
  .install-failed,
  .set-path {
    display: block;
  }
  .details {
    font-family: var(--font-mono, monospace);
    font-size: 0.85em;
    white-space: pre-wrap;
    margin: var(--space-xs, 4px) 0 0;
  }
  .more-actions {
    display: flex;
    gap: var(--space-xs, 4px);
    margin-top: var(--space-xs, 4px);
  }
  .code {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
</style>
