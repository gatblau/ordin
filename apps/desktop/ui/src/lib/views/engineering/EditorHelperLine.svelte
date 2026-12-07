<script lang="ts">
  // The editor's line for a language helper that did not start (SM-ED-6; UX-A105): drawn under the
  // toolbar in place of the generic refusal. A cause in the project reads its own sentence with Check
  // again; a helper not on this computer reads its sentence with Install, and Settings › Code's state
  // lines and buttons (SM-LHS-2 to SM-LHS-4) while it is checked and installed.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-ED-6
  import { formatNumber } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import ErrorLine from '../ErrorLine.svelte';
  import { serverInUse } from '../Settings/code-model.svelte';
  import type { EditorHelper } from './editor-helper.svelte';

  let { helper }: { helper: EditorHelper } = $props();

  const name = $derived(helper.plugin === null ? '' : serverInUse(helper.plugin));
  const row = $derived(helper.health);
  const seconds = (ms: number): string => formatNumber(ms / 1000, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const problemKey = (problem: string): string => `settings-code-helper-problem-${problem.replaceAll('_', '-')}`;
  const details = $derived(helper.code.details[helper.language] ?? false);
</script>

{#if helper.fix !== null}
  {@const fix = helper.fix}
  <div class="helper-line" data-testid="editor-helper" data-language={helper.language}>
    {#if !fix.install}
      <span class="sentence">{t(`error-${fix.id ?? ''}`)}</span>
      <button type="button" class="small" onclick={() => void helper.checkAgain()}>{t('settings-code-helper-check-again')}</button>
    {:else if row === 'checking'}
      <span class="sentence">{t('settings-code-helper-checking')}</span>
    {:else if row === undefined || row.state === 'not_installed'}
      <span class="sentence">{fix.id !== null ? t(`error-${fix.id}`) : t('settings-code-helper-not-installed', { name })}</span>
      <button type="button" class="small primary" onclick={() => void helper.install()}>{t('settings-code-helper-install')}</button>
    {:else if row.state === 'cannot_install'}
      <span class="sentence">{t(`settings-code-helper-cannot-install-${helper.language}`, { name })}</span>
      {#if row.toolchain_page}
        <button type="button" class="small" onclick={() => void helper.openToolchainPage(row.toolchain_page ?? '')}>{t(`settings-code-helper-get-${helper.language}`)}</button>
      {/if}
      <button type="button" class="small" onclick={() => void helper.checkAgain()}>{t('settings-code-helper-check-again')}</button>
    {:else if row.state === 'not_working'}
      <span class="sentence">{t(problemKey(row.problem ?? 'no_answer'), { name })}</span>
      <button type="button" class="small" onclick={() => void helper.checkAgain()}>{t('settings-code-helper-check-again')}</button>
      {#if row.problem !== 'path_invalid'}
        <button type="button" class="small" onclick={() => void helper.install()}>{t('settings-code-helper-reinstall')}</button>
      {/if}
    {:else if row.state === 'installing'}
      <span class="sentence">{t('settings-code-helper-installing', { name })}</span>
      {@const lines = row.install_lines ?? []}
      {#if lines.length > 0}<span class="muted">{lines[lines.length - 1]}</span>{/if}
    {:else if row.state === 'ready'}
      <span class="sentence">{t('settings-code-helper-ready', { name, version: row.version ?? '', seconds: seconds(row.answer_ms ?? 0) })}</span>
    {/if}
    <!-- SM-LHS-4: an install that did not work, with its lines behind Show details. -->
    {#if row !== undefined && row !== 'checking' && row.install_failed === true}
      <span class="sentence">{t('settings-code-helper-install-failed', { name })}</span>
      <button type="button" class="link small" aria-expanded={details} onclick={() => helper.code.toggleDetails(helper.language)}>
        {t(details ? 'settings-code-helper-hide-details' : 'settings-code-helper-show-details')}
      </button>
      {#if details}<pre class="details">{(row.install_lines ?? []).join('\n')}</pre>{/if}
    {/if}
  </div>
{/if}
<ErrorLine error={helper.code.pathErrors[helper.language] ?? helper.code.error} />

<style>
  .helper-line {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-06);
    align-items: center;
    font-size: 13px;
  }
  .muted {
    color: var(--color-text-muted);
  }
  .details {
    flex-basis: 100%;
    margin: 0;
    font-size: 12px;
    white-space: pre-wrap;
  }
</style>
