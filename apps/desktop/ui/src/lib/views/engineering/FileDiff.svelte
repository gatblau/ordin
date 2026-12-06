<script lang="ts">
  // A file's diff (SM-CP-3), opened by choosing its name in the Commit pane: `projects.diff` drawn as a
  // unified diff, added and removed lines coloured as Changes waiting draws a hunk, and Open in editor.
  // The instance is `<project id>:<path>`.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CP-3
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import { getApp } from '../../shell/context';
  import { openScreen } from '../../shell/open-item';
  import type { ScreenProps } from '../../shell/screens';
  import { makeKey } from '../../shell/screens';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { ENGINEERING_SCREENS } from './screen-ids';

  let { backend, workspaceId, instance }: ScreenProps = $props();

  const app = getApp();
  const at = $derived((instance ?? '').indexOf(':'));
  const projectId = $derived(at < 0 ? (instance ?? '') : (instance ?? '').slice(0, at));
  const path = $derived(at < 0 ? '' : (instance ?? '').slice(at + 1));
  const name = $derived(path.slice(path.lastIndexOf('/') + 1));
  let diff = $state<string | null>(null);
  let error = $state.raw<ServiceError | null>(null);

  async function load(): Promise<void> {
    // SM-CP-3: the diff of one file, `projects.diff { project_id, path }`.
    const out = await backend.handle.call('projects.diff', { project_id: projectId, path });
    if (out.kind === 'error') {
      error = out.error;
      return;
    }
    error = null;
    diff = out.result;
  }
  onMount(() => void load());

  function openInEditor(): void {
    openScreen(app, backend.id, workspaceId, makeKey(ENGINEERING_SCREENS.codeEditor, `${projectId}:${path}`));
  }
</script>

<section class="file-diff" aria-labelledby="file-diff-heading">
  <div class="diff-head">
    <h2 id="file-diff-heading" tabindex="-1" data-region-focus>{name}</h2>
    <button type="button" class="icon-btn" data-testid="file-diff-open-editor" aria-label={t('code-open-in-editor')} title={t('code-open-in-editor')} onclick={openInEditor}><Icon name="edit" /></button>
  </div>
  <p class="diff-path">{path}</p>
  <ErrorLine {error} onretry={() => void load()} />
  {#if diff !== null}
    <pre class="entry-hunk" data-testid="file-diff-text">{#each diff.split('\n') as line, i (i)}{#if i > 0}{'\n'}{/if}<span class:added={line.startsWith('+') && !line.startsWith('+++')} class:removed={line.startsWith('-') && !line.startsWith('---')}>{line}</span>{/each}</pre>
  {/if}
</section>

<style>
  .file-diff {
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .diff-head {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  .diff-head > h2 {
    flex: 1;
    font-size: 15px;
  }
  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    inline-size: 1.75rem;
    block-size: 1.75rem;
    min-height: 0;
    padding: 0;
  }
  .diff-path {
    margin: 0;
    font-size: 13px;
    color: var(--color-text-muted);
  }
  /* As Changes waiting draws a hunk (ChangesWaiting.svelte `.entry-hunk`). */
  .entry-hunk {
    margin: 0;
    overflow: auto;
    white-space: pre-wrap;
    font: 13px/1.5 var(--font-mono);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
    background: var(--color-surface);
  }
  .entry-hunk > span {
    display: inline-block;
    box-sizing: border-box;
    min-inline-size: 100%;
    padding: 0 var(--space-sm);
  }
  .entry-hunk > .added {
    background: var(--color-diff-added);
  }
  .entry-hunk > .removed {
    background: var(--color-diff-removed);
    text-decoration: line-through;
  }
</style>
