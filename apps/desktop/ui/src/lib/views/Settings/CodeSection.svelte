<script lang="ts">
  // Settings › Code: **Open code in** (one switch per IDE, with the line saying what ticking does) and
  // **Code checking by language** (one row per language plugin, each control named with its language; a
  // line when there is none; **Restart** says it restarted). The language server's own settings are not
  // drawn (G-CU-7). (amended January 2026 (user decision))
  //
  // Each language's server is the person's own (ADR-131): once looked for, the row names the version
  // found, or carries the sentence naming its install command (ProjectService.md PRJ-LSF-5;
  // SetupAssistant.md SET-LSF-7). Java is not offered and never listed (PRJ-LSF-1).
  // The found and missing lines and the program-file chooser are ScreensModule.md SM-LH-1 to SM-LH-4;
  // person-facing words say "language helper".
  //
  // spec: ordin-desktop/components/ProjectService#PRJ-LSF-5
  // spec: ordin-desktop/components/ScreensModule#SM-NS-1
  // spec: ordin-desktop/components/ScreensModule#SM-LH-1
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { CodeModel, languageName, serverInUse } from './code-model.svelte';

  interface Props {
    backend: BackendState;
    model?: CodeModel;
  }
  let { backend, model: given }: Props = $props();
  // svelte-ignore state_referenced_locally
  const model = given ?? new CodeModel(backend.handle);

  onMount(() => void model.load());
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
  {#if model.plugins.filter((p) => p.language !== 'java').length === 0}
    <p>{t('settings-code-no-languages')}</p>
  {/if}
  <ul class="list-rows languages">
    {#each model.plugins.filter((p) => p.language !== 'java') as plugin (plugin.id)}
      <li class="list-row" data-language={plugin.language}>
        <span class="grow">
          <b class="language">{languageName(plugin.language)}</b>
          <small>
            <!-- SM-LH-6: no tag naming where the tested version came from. -->
            <span class="server">{serverInUse(plugin)}</span>{#if plugin.pinned_version} · {t('settings-code-pinned', { version: plugin.pinned_version })}{/if}
          </small>
          <!-- SM-LH-1, SM-LH-2; SM-LH-4: neither line before the helper was looked for. -->
          {#if plugin.server_found}
            <small class="found">{t('settings-code-helper-found', { name: serverInUse(plugin), version: plugin.server_found.version })}</small>
          {:else if plugin.server_missing}
            <small class="missing-name">{t('settings-code-helper-missing', { name: serverInUse(plugin) })}</small>
            <small class="missing">{t(`error-${plugin.server_missing}`)}</small>
          {/if}
          {#if plugin.server_path}
            <small class="set-path">{t('settings-code-helper-set-path', { path: plugin.server_path })}</small>
          {/if}
          <ErrorLine error={model.pathErrors[plugin.language] ?? null} />
        </span>
        <span class="row-actions">
          <label class="switch-line">
            <input type="checkbox" role="switch" checked={plugin.enabled} aria-label={t('settings-code-on-for', { language: languageName(plugin.language) })} onchange={(e) => void model.configure(plugin, { enabled: e.currentTarget.checked })} />
            {t('settings-code-on')}
          </label>
          {#if plugin.approved_servers.length > 1}
            <select value={serverInUse(plugin)} aria-label={t('settings-code-server-for', { language: languageName(plugin.language) })} onchange={(e) => void model.configure(plugin, { chosen_server: e.currentTarget.value })}>
              {#each plugin.approved_servers as server (server)}<option value={server}>{server}</option>{/each}
            </select>
          {/if}
          <!-- SM-LH-3 -->
          <button type="button" class="small" onclick={() => void model.choosePath(plugin)}>{t('settings-code-helper-choose')}</button>
          {#if plugin.server_path}
            <button type="button" class="small" onclick={() => void model.setPath(plugin, null)}>{t('settings-code-helper-clear')}</button>
          {/if}
          {#if plugin.enabled}
            <button type="button" class="small" onclick={() => void model.restart(plugin, t('settings-code-restarted', { language: languageName(plugin.language) }), t('settings-code-restart-none', { language: languageName(plugin.language) }))}>{t('settings-code-restart')}</button>
          {/if}
        </span>
      </li>
    {/each}
  </ul>
  <p class="done-line" role="status" aria-live="polite">{model.done}</p>
  <ErrorLine error={model.error} onretry={() => void model.load()} />
</section>

<style>
  .missing,
  .set-path {
    color: var(--color-text-muted);
  }
  .code {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
</style>
