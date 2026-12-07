<script lang="ts">
  // SM-CG-7.1: under a coding run's progress, the run's changes waiting, whether its tests pass, and
  // Review changes, which opens Changes waiting scrolled to the run's change set. The run's coding task
  // comes from RunView.coding_task_id (SessionSupervisor.md SUP-CODE-9) and projects.coding_task
  // (ServiceApi.md SVC-CG-5); its pending entries from projects.review. A run with no coding task, or one
  // whose task cannot be read, draws nothing.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CG-7
  import { answers } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import type { CodingTask } from '../service-api/types.gen';
  import { openScreen } from '../shell/open-item';
  import { makeKey } from '../shell/screens';
  import type { BackendState } from '../store/backend-state.svelte';
  import { focusChangesOnTask } from './engineering/changes-focus';
  import { ENGINEERING_SCREENS } from './engineering/register';
  import { appOrNull } from './fixed/util';

  let { backend, workspaceId, codingTaskId }: { backend: BackendState; workspaceId: string; codingTaskId: string } = $props();
  const app = appOrNull();

  let task = $state<CodingTask | null>(null);
  let waiting = $state(0);

  async function load(): Promise<void> {
    if (!answers(backend, 'projects.coding_task')) return;
    const out = await backend.handle.call('projects.coding_task', { task_id: codingTaskId });
    if (out.kind !== 'ok') return;
    task = out.result;
    if (!answers(backend, 'projects.review')) return;
    const review = await backend.handle.call('projects.review', { project_id: out.result.project_id });
    if (review.kind !== 'ok') return;
    const mine = review.result.find((r) => r.task.id === codingTaskId);
    // SM-FBR-3: the files on the run's branch, while it waits for review.
    waiting = mine !== undefined && (mine.task.state === 'ready_for_review' || mine.task.state === 'merging') ? mine.files.length : 0;
  }

  $effect(() => {
    void codingTaskId;
    void load();
  });

  function reviewChanges(): void {
    if (task === null || app === null) return;
    focusChangesOnTask(task.project_id, task.id);
    openScreen(app, backend.id, workspaceId, makeKey(ENGINEERING_SCREENS.changesWaiting, task.project_id));
  }
</script>

{#if task !== null}
  <div class="run-code-changes" data-testid="run-code-changes">
    {#if waiting > 0}
      <p>{t('code-row-waiting', { count: waiting })}</p>
    {/if}
    {#if task.test_outcome}
      <p>{t(task.test_outcome === 'passed' ? 'engineering-tests-passed' : 'engineering-tests-failed')}</p>
    {/if}
    <button type="button" class="small" onclick={reviewChanges}>{t('code-open-changes')}</button>
  </div>
{/if}

<style>
  .run-code-changes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-sm);
  }
  .run-code-changes p {
    margin: 0;
  }
</style>
