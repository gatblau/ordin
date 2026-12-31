<script lang="ts">
  // Changes waiting for a project (engineering mode): each coding run with its request, branch, test
  // outcome and problems line (SM-SF-2), its files each with Undo this change, then Merge into <base>
  // and Discard (ADR-136), and Commit…, which opens the Commit pane (SM-CP-8).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-SF-2
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-3
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-4
  // spec: ordin-desktop/components/ScreensModule#SM-CP-8
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { ScreenProps } from '../../shell/screens';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { ChangesController } from './changes.svelte';
  import { openCommitPane } from './commit-pane.svelte';
  import { TASK_PREFIX, takeChangesFocus } from './changes-focus';
  import OpenInIde from './OpenInIde.svelte';
  import ProblemsLine from './ProblemsLine.svelte';
  import { projectOf } from './projects';
  import { ENGINEERING_SCREENS } from './screen-ids';
  import { openScreen } from '../../shell/open-item';
  import { makeKey } from '../../shell/screens';
  import { appOrNull } from '../fixed/util';
  import type { ReviewTask, WorkflowBranch } from '../../service-api/types.gen';

  let { backend, workspaceId, instance }: ScreenProps = $props();

  const controller = new ChangesController(backend.handle, instance ?? '');
  /** SM-CG-9: the branch whose Remove branch… confirmation is open. */
  let removing = $state.raw<WorkflowBranch | null>(null);
  /** SM-FBR-4: the run whose Discard confirmation is open. */
  let discarding = $state.raw<ReviewTask | null>(null);

  let root = $state<HTMLElement | null>(null);
  const app = appOrNull();

  /** SM-FBR-4: a file a Merge stopped on opens in the code editor, to be resolved there. */
  function openConflict(file: string): void {
    if (app !== null && (instance ?? '') !== '') openScreen(app, backend.id, workspaceId, makeKey(ENGINEERING_SCREENS.codeEditor, `${instance ?? ''}:${file}`));
  }

  onMount(() => {
    // SM-CG-3: opened from a file row's Review changes, the screen scrolls to that file's first entry.
    // spec: ordin-desktop/components/ScreensModule#SM-CG-3
    const file = takeChangesFocus(instance ?? '');
    void controller.load().then(() => {
      if (file === null || root === null) return;
      requestAnimationFrame(() => {
        // SM-CG-7.1: from a run's screen, the run's change set.
        const first = file.startsWith(TASK_PREFIX)
          ? [...(root?.querySelectorAll<HTMLElement>('[data-task-id]') ?? [])].find((el) => el.dataset['taskId'] === file.slice(TASK_PREFIX.length))
          : [...(root?.querySelectorAll<HTMLElement>('[data-entry-file]') ?? [])].find((el) => el.dataset['entryFile'] === file);
        first?.scrollIntoView({ block: 'start' });
      });
    });
  });
</script>

<section class="changes-waiting" aria-labelledby="changes-heading" bind:this={root}>
  <h2 id="changes-heading" tabindex="-1" data-region-focus>{t('engineering-changes-title')}</h2>
  <!-- Open in [IDE] for the repository (UX-A25); the Code group of the side tree is not drawn in this build. -->
  {#if (instance ?? '') !== ''}
    <OpenInIde {backend} projectId={instance ?? ''} name={projectOf(backend.handle.id, instance ?? '')?.display_name ?? t('engineering-changes-title')} />
  {/if}
  <ErrorLine error={controller.error} onretry={() => void controller.load()} />
  <!-- SM-CG-9: a workflow run that committed to its own branch, at the top of Changes waiting. -->
  <!-- spec: ordin-desktop/components/ScreensModule#SM-CG-9
  -->
  {#if controller.branches.length > 0}
    <ul class="branch-lines">
      {#each controller.branches as branch (branch.branch)}
        <li data-testid="changes-branch-line">
          <span>{t('changes-branch-line', { workflow: branch.workflow_name, branch: branch.branch })}</span>
          <button type="button" class="small" disabled={controller.busy} onclick={() => void controller.bringIn(branch)}>{t('changes-bring-in')}</button>
          <button type="button" class="small" disabled={controller.busy || branch.state === 'push_asked'} onclick={() => void controller.pushBranch(branch)}>{t('changes-push-branch')}</button>
          <button type="button" class="small" disabled={controller.busy} onclick={() => (removing = branch)}>{t('changes-remove-branch')}</button>
          {#if controller.branchErrors[branch.branch]}
            <ErrorLine error={controller.branchErrors[branch.branch] ?? null} />
          {:else if branch.last_error}
            <ErrorLine error={{ code: branch.last_error, message: t(`error-${branch.last_error.toLowerCase().replace(/_/g, '-')}`) }} />
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#each controller.reviews as review (review.task.id)}
    {@const conflict = controller.conflicts[review.task.id] ?? (review.task.state === 'merging' ? [] : null)}
    {@const waitFor = controller.runningRequest}
    <article class="task" aria-label={review.task.request} data-task-id={review.task.id}>
      <h3>{review.task.request}</h3>
      <p class="branch">{t('changes-run-branch', { branch: review.task.branch, base: review.task.base_branch })}</p>
      {#if review.task.interrupted}
        <p>{t('changes-run-interrupted')}</p>
      {/if}
      {#if review.task.test_outcome}
        <p>{t(review.task.test_outcome === 'passed' ? 'engineering-tests-passed' : 'engineering-tests-failed')}</p>
      {/if}
      <ProblemsLine {review} />
      {#if conflict !== null}
        <!-- SM-FBR-4: Merge stopped on these files; the person resolves them and commits. -->
        <p class="conflict-line" role="status">{t('changes-merge-conflict')}</p>
        <ul class="entries">
          {#each conflict as file (file)}
            <li data-conflict-file={file}><button type="button" class="small entry-file" onclick={() => openConflict(file)}>{file}</button></li>
          {/each}
        </ul>
      {:else}
        <ul class="entries">
          {#each review.files as file (file.path)}
            <li data-entry-file={file.path}>
              <span class="entry-file">{file.path}</span>
              {#if review.both_changed?.includes(file.path)}
                <span class="both" data-testid="changes-both-changed">{t('code-tree-changed-both')}</span>
              {/if}
              <button type="button" class="small" disabled={controller.busy || waitFor !== null} onclick={() => void controller.undo(review.task.id, file.path)}>
                {t('changes-undo')}
              </button>
              <pre class="entry-hunk">{#each file.diff.split('\n') as line, i (i)}{#if i > 0}{'\n'}{/if}<span class:added={line.startsWith('+')} class:removed={line.startsWith('-')}>{line}</span>{/each}</pre>
            </li>
          {/each}
        </ul>
      {/if}
      <div class="actions">
        {#if conflict === null}
          <button type="button" class="primary" data-testid="changes-merge" disabled={controller.busy || waitFor !== null} onclick={() => void controller.merge(review.task.id)}>
            {t('changes-merge', { base: review.task.base_branch })}
          </button>
        {/if}
        <button type="button" data-testid="changes-discard" disabled={controller.busy || waitFor !== null} onclick={() => (discarding = review)}>{t('changes-discard')}</button>
        {#if waitFor !== null}
          <span class="wait">{t('changes-wait-for-run', { run: waitFor })}</span>
        {/if}
      </div>
    </article>
  {/each}
  {#if controller.own.length > 0}
    <ul class="own-changes">
      {#each controller.own as entry (entry.path)}<li>{entry.path}</li>{/each}
    </ul>
  {/if}
  <!-- SM-CP-8: the commit is made in the Commit pane; Commit… opens it for this repository. -->
  <!-- spec: ordin-desktop/components/ScreensModule#SM-CP-8
  -->
  {#if (instance ?? '') !== '' && workspaceId !== null}
    <div class="commit">
      <button type="button" class="primary" data-testid="changes-commit-open" onclick={() => openCommitPane(backend.id, workspaceId ?? '', instance ?? '')}>{t('commit-open')}</button>
    </div>
  {/if}
  {#if discarding}
    {@const yours = discarding.both_changed ?? []}
    <ConfirmDialog
      title={t('changes-discard-confirm', { branch: discarding.task.branch })}
      body={yours.length > 0 ? t('changes-discard-yours', { files: yours.join(', ') }) : ''}
      verb={t('changes-discard')}
      destructive
      onconfirm={() => {
        const run = discarding;
        discarding = null;
        if (run) void controller.discard(run.task.id);
      }}
      oncancel={() => (discarding = null)}
    />
  {/if}
  {#if removing}
    <ConfirmDialog
      title={t('changes-remove-branch-title', { branch: removing.branch })}
      body={t('changes-remove-branch-body')}
      verb={t('changes-remove-branch-verb')}
      destructive
      onconfirm={() => {
        const branch = removing;
        removing = null;
        if (branch) void controller.removeBranch(branch);
      }}
      oncancel={() => (removing = null)}
    />
  {/if}
</section>

<style>
  /* Changes waiting (scenes `eng`, `engTwo`: the prototype's `review` and `compareHTML`): a task's lines in
     Small text, each change in its own bordered part with Small buttons on its first row, a diff in Code
     text with added and removed lines filled. */
  .changes-waiting h3 {
    font-size: 15px;
  }
  .task {
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
    margin-block-end: var(--space-12);
  }
  .task > p,
  .task :global(.problems-line) {
    font-size: 13px;
  }
  .branch {
    color: var(--color-text-muted);
  }
  .entries {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .entries > li {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: center;
    gap: var(--space-06);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-list);
    padding: var(--space-sm) var(--space-10);
    background: var(--color-surface);
  }
  .entry-file {
    grid-row: 1;
    font-weight: 700;
  }
  .entries > li > button {
    grid-row: 1;
  }
  .entry-hunk {
    grid-column: 1 / -1;
  }
  .both,
  .wait,
  .conflict-line {
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-sm);
  }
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
          .own-changes {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .own-changes > li {
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
    padding: var(--space-06) var(--space-10);
    background: none;
    font-size: 14px;
    font-weight: 700;
  }
    .branch-lines {
    list-style: none;
    margin: 0 0 var(--space-12);
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .branch-lines > li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-06);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-list);
    padding: var(--space-sm) var(--space-10);
    font-size: 13px;
  }
  .branch-lines > li > span {
    flex: 1 1 auto;
  }
  .commit {
    display: flex;
    align-items: flex-start;
  }
</style>
