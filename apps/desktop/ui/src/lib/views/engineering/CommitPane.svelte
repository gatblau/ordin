<script lang="ts">
  // The Commit pane in the side rail, below the tree (SM-CP-1): the repository's changed files grouped
  // under their folders with tick boxes (SM-CP-2), a file's name opening its diff (SM-CP-3), the message
  // (SM-CP-4), Commit and Commit and push (SM-CP-5), their refusals (SM-CP-6), read again on each change of
  // the Git state (SM-CP-7).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CP-1
  // spec: ordin-desktop/components/ScreensModule#SM-CP-2
  // spec: ordin-desktop/components/ScreensModule#SM-CP-3
  // spec: ordin-desktop/components/ScreensModule#SM-CP-4
  // spec: ordin-desktop/components/ScreensModule#SM-CP-5
  // spec: ordin-desktop/components/ScreensModule#SM-CP-6
  // spec: ordin-desktop/components/ScreensModule#SM-CP-7
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import { codeFileIcon, codeFileTint } from '../../icons/kinds';
  import { GIT_COLOUR, GIT_LETTER, gitState, paneGitMark } from '../../shell/code-tree.svelte';
  import { getApp } from '../../shell/context';
  import { openScreen } from '../../shell/open-item';
  import { makeKey } from '../../shell/screens';
  import type { Project } from '../../service-api/types.gen';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { focusChangesOn } from './changes-focus';
  import { CommitPaneModel } from './commit-pane.svelte';
  import { ensureProject, rememberProject } from './projects';
  import { ENGINEERING_SCREENS } from './screen-ids';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    projectId: string;
    onclose: () => void;
  }
  let { backend, workspaceId, projectId, onclose }: Props = $props();

  const app = getApp();
  // The pane is drawn again (keyed by project) when it is opened for another repository.
  // svelte-ignore state_referenced_locally
  const model = new CommitPaneModel(backend.handle, projectId);
  let project = $state.raw<Project | null>(null);

  onMount(() => {
    void model.load();
    void ensureProject(backend.handle, projectId).then((read) => {
      if (read.ok) project = read.project;
    });
  });
  // SM-CP-7: read again on gitStateChanged() (a save, a commit here or elsewhere).
  let seenGit = gitState.revision;
  $effect(() => {
    const now = gitState.revision;
    if (now === seenGit) return;
    seenGit = now;
    void model.load();
  });

  // SM-FBR-1: a change on disk in the repository's place (a coding run writing) reads the list and the
  // project again, so the heading names the branch now checked out (SM-FBR-8).
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-1
  let seenPlace: number | null = null;
  $effect(() => {
    const placeId = project?.place_id;
    if (placeId === undefined) return;
    const rev = backend.placeChanges.get(placeId)?.rev ?? 0;
    const first = seenPlace === null;
    if (rev === seenPlace) return;
    seenPlace = rev;
    if (first) return;
    void model.load();
    void backend.handle.call('projects.get', { project_id: projectId }).then((out) => {
      if (out.kind !== 'ok') return;
      rememberProject(backend.handle.id, out.result);
      project = out.result;
    });
  });

  const total = $derived(model.files.length);
  const nameOf = (path: string): string => path.slice(path.lastIndexOf('/') + 1);

  function openDiff(path: string): void {
    openScreen(app, backend.id, workspaceId, makeKey(ENGINEERING_SCREENS.fileDiff, `${projectId}:${path}`));
  }
  function reviewFirst(path: string): void {
    focusChangesOn(projectId, path);
    openScreen(app, backend.id, workspaceId, makeKey(ENGINEERING_SCREENS.changesWaiting, projectId));
  }
</script>

<svelte:window onfocus={() => void model.load()} />

<section class="commit-pane" aria-labelledby="commit-pane-heading" data-testid="commit-pane">
  <div class="commit-head">
    <!-- SM-FBR-8: the heading names the branch the commit goes on. -->
    <!-- spec: ordin-desktop/components/ScreensModule#SM-FBR-8
    -->
    <h2 id="commit-pane-heading" data-testid="commit-pane-heading">{project?.current_branch ? t('commit-pane-title-branch', { branch: project.current_branch }) : t('commit-pane-title')}</h2>
    <button type="button" class="icon-btn" aria-label={t('commit-pane-close')} title={t('commit-pane-close')} onclick={onclose}><Icon name="remove" size="close" /></button>
  </div>
  {#if project !== null}
    <p class="commit-repo">{project.display_name}{#if project.current_branch}<span class="branch">{project.current_branch}</span>{/if}</p>
  {/if}
  <ErrorLine error={model.error} onretry={() => void model.load()} />
  {#if model.loaded && model.error === null}
    {#if total === 0}
      <p class="commit-nothing" data-testid="commit-pane-nothing">{t('commit-pane-nothing')}</p>
    {:else}
      <p class="commit-count" data-testid="commit-pane-count">{t('commit-pane-count', { chosen: model.chosen.length, total })}</p>
      <ul class="commit-files">
        {#each model.folders as group (group.folder)}
          <li class="commit-folder">
            {#if group.folder !== ''}
              <label class="commit-row folder-row">
                <input type="checkbox" checked={model.folderTicked(group.folder)} indeterminate={model.folderPartly(group.folder)} onchange={() => model.toggleFolder(group.folder)} />
                <span class="icon-tile"><Icon name="folder" /></span><span class="commit-name">{group.folder}</span>
              </label>
            {/if}
            <ul>
              {#each group.files as file (file.path)}
                {@const mark = paneGitMark(file.status)}
                {@const icon = codeFileIcon(nameOf(file.path))}
                {@const waiting = model.pending.get(file.path) ?? 0}
                <li class="commit-row" class:nested={group.folder !== ''} data-commit-file={file.path}>
                  <input type="checkbox" aria-label={file.path} checked={model.ticked.has(file.path)} disabled={waiting > 0} onchange={() => model.toggle(file.path)} />
                  <!-- spec: ordin-desktop/components/ScreensModule#SM-CP-3
                  -->
                  <button type="button" class="commit-file" onclick={() => openDiff(file.path)}>
                    <span class="icon-tile" data-tint={codeFileTint(icon)}><Icon name={icon} /></span><span class={['commit-name', mark !== null && GIT_COLOUR[mark], mark === 'deleted' && 'struck']}>{nameOf(file.path)}</span>
                  </button>
                  {#if mark !== null}<span class={['git-mark', GIT_COLOUR[mark]]} role="img" aria-label={t(`code-row-git-${mark}`)} title={t(`code-row-git-${mark}`)}>{GIT_LETTER[mark]}</span>{/if}
                  {#if waiting > 0}
                    <span class="count" aria-label={t('code-row-waiting', { count: waiting })}>{waiting}</span>
                    <p class="review-first">{t('commit-pane-review-first')} <button type="button" class="small" onclick={() => reviewFirst(file.path)}>{t('code-open-changes')}</button></p>
                  {/if}
                </li>
              {/each}
            </ul>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  <form
    class="commit-form"
    onsubmit={(e) => {
      e.preventDefault();
      void model.commit(false);
    }}
  >
    <label>
      {t('commit-pane-message')}
      <textarea rows="3" bind:value={model.message}></textarea>
    </label>
    <div class="commit-buttons">
      <button type="submit" class="primary" data-testid="commit-pane-commit" disabled={!model.canCommit}>{t('commit-pane-commit')}</button>
      <button type="button" data-testid="commit-pane-commit-push" disabled={!model.canCommit} onclick={() => void model.commit(true)}>{t('commit-pane-commit-push')}</button>
    </div>
    {#if model.busy}<p class="commit-busy">{t('commit-pane-committing')}</p>{/if}
    <ErrorLine error={model.commitError} />
  </form>
  <p class="commit-status" role="status" aria-live="polite" data-testid="commit-pane-status">{model.status}</p>
</section>

<style>
  .commit-pane {
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
    font-size: 13px;
  }
  .commit-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .commit-head > h2 {
    font-size: 13px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--color-text-muted);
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
  .commit-repo {
    margin: 0;
    font-weight: 700;
  }
  .branch {
    margin-inline-start: var(--space-06, 6px);
    color: var(--color-text-muted);
    font-weight: 400;
    font-size: 12px;
  }
  .commit-count,
  .commit-nothing,
  .commit-busy,
  .commit-status {
    margin: 0;
    color: var(--color-text-muted);
  }
  .commit-files,
  .commit-files ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .commit-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-04);
  }
  .commit-row.nested {
    padding-inline-start: 22px;
  }
  .commit-file {
    display: inline-flex;
    align-items: center;
    gap: var(--space-04);
    flex: 1;
    min-width: 0;
    min-height: 0;
    padding: 2px 4px;
    border: 0;
    background: none;
    text-align: start;
  }
  .commit-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .struck {
    text-decoration: line-through;
  }
  .git-changed {
    color: var(--color-git-changed);
  }
  .git-new {
    color: var(--color-git-new);
  }
  .git-conflict {
    color: var(--color-git-conflict);
  }
  .git-mark {
    flex-shrink: 0;
    font-size: 12px;
    font-weight: 600;
  }
  .review-first {
    flex-basis: 100%;
    margin: 0;
    padding-inline-start: 22px;
    color: var(--color-text-muted);
  }
  .commit-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .commit-form label {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .commit-form textarea {
    font: 13px var(--font-mono);
    resize: vertical;
  }
  .commit-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-06);
  }
</style>
