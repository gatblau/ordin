<script lang="ts">
  // Agent runs at the top of the conversation (SM-WL-3): one line per row of the open workspace's Running now
  // (SM-RN-1, `home.view` with the workspace filter), each with its state and **Open**. It reads Home's rows and
  // never marks Home opened. HomeRow carries no count of changes waiting yet (G-WL-3), so the line shows the
  // state only.
  //
  // In a workspace that links code (SM-RST-1 to SM-RST-4, UX-A109) the strip is drawn in every layout, with a
  // head — "Agent work", **New coding task…** and, outside the agent layout, **Show/Hide the agent work** — and
  // "No coding tasks running." when there is nothing. Every button is an icon button. Elsewhere SM-WL-3 stands:
  // only in the agent layout, and nothing drawn with no rows.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-WL-3
  // spec: ordin-desktop/components/ScreensModule#SM-RST-1
  // spec: ordin-desktop/components/ScreensModule#SM-RST-2
  // spec: ordin-desktop/components/ScreensModule#SM-RST-3
  // spec: ordin-desktop/components/ScreensModule#SM-RST-4
  //
  // A coding run that waits for the run ahead in its repository is drawn with "Starts when … finishes" in
  // place of its state (SM-FBR-5); it is read from the repositories' tasks, as it has no session yet.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-5
  import { onMount } from 'svelte';

  import { answers } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { HomeRow } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import { HOME_REFRESH_EVENTS, HomeModel, rowKey, runStateLabelId } from '../views/home-model.svelte';
  import type { AppContext } from './context';
  import NewCodingTaskDialog from './NewCodingTaskDialog.svelte';
  import { openTarget } from './open-item';
  import { WaitingRunsModel } from './waiting-runs.svelte';

  interface Props {
    app: AppContext;
    backend: BackendState;
    workspaceId: string;
    /** The workspace's name, for the list's accessible name. */
    workspaceName?: string;
    /** The workspace links a code repository (SM-RST-1). */
    hasCode?: boolean;
    /** The agent layout is on and the side panel is a strip (SM-WL-3): the lines are always shown. */
    agentLayout?: boolean;
  }
  let { app, backend, workspaceId, workspaceName = '', hasCode = false, agentLayout = true }: Props = $props();
  // svelte-ignore state_referenced_locally
  const model = new HomeModel(backend.handle, {
    openRow: (row: HomeRow) => openTarget(app, backend.id, row.workspace_id ?? null, row.opens),
    openHandover: () => undefined,
  });
  // svelte-ignore state_referenced_locally
  model.filter = workspaceId;
  // svelte-ignore state_referenced_locally
  const waitingModel = new WaitingRunsModel(backend.handle, workspaceId);
  const offersWaiting = $derived(hasCode && answers(backend, 'projects.review'));
  const rows = $derived(model.view?.running ?? []);
  const waiting = $derived(offersWaiting ? waitingModel.lines : []);
  const count = $derived(rows.length + waiting.length);
  // SM-RST-2: folded to start with outside the agent layout; kept for the strip's life, never stored.
  let unfolded = $state(false);
  const shown = $derived(agentLayout || unfolded);
  let starting = $state(false);
  const canStart = $derived(answers(backend, 'ordin.send_message'));
  const listName = $derived(workspaceName === '' ? t('agent-runs-heading') : t('agent-runs-list', { name: workspaceName }));

  onMount(() => {
    void model.load();
    if (offersWaiting) void waitingModel.load();
    return backend.subscribe((env) => {
      // A waiting task is made by Ordin's delegation, which ends Ordin's turn; it starts with a run.
      if (env.kind === 'ordin_turn_changed' && offersWaiting) void waitingModel.load();
      if (!HOME_REFRESH_EVENTS.has(env.kind)) return;
      void model.load();
      if (offersWaiting) void waitingModel.load();
    });
  });
</script>

{#snippet lines()}
  <ul class="agent-runs" aria-label={listName}>
    {#each rows as row (rowKey(row))}
      {@const label = runStateLabelId(backend, row)}
      <li class="agent-run">
        <span class="line">{row.line}</span>
        {#if label !== null}<span class="state state-label">{t(label)}</span>{/if}
        <button type="button" class="icon-btn" aria-label={t('agent-runs-open')} title={t('agent-runs-open')} onclick={() => void model.open(row)}><Icon name="open" size="small" /></button>
      </li>
    {/each}
    {#each waiting as run (run.id)}
      <li class="agent-run" data-testid="agent-run-waiting">
        <span class="line">{run.line}</span>
        <span class="state state-label">{t('agent-runs-waiting', { run: run.ahead })}</span>
      </li>
    {/each}
  </ul>
{/snippet}

{#if hasCode}
  <section class="run-strip" aria-label={t('agent-runs-title')} data-testid="run-strip">
    <div class="strip-head">
      <span class="title">{t('agent-runs-title')}</span>
      {#if !shown && count > 0}<span class="count">{count}</span>{/if}
      <span class="spacer"></span>
      {#if canStart}<button type="button" class="icon-btn" data-testid="new-coding-task" aria-label={t('code-task-new')} title={t('code-task-new')} onclick={() => (starting = true)}><Icon name="plus" size="small" /></button>{/if}
      {#if !agentLayout}
        {@const verb = unfolded ? t('agent-runs-hide') : t('agent-runs-show')}
        <button type="button" class="icon-btn" data-testid="agent-runs-toggle" aria-expanded={unfolded} aria-label={verb} title={verb} onclick={() => (unfolded = !unfolded)}><Icon name={unfolded ? 'fold' : 'unfold'} size="small" /></button>
      {/if}
    </div>
    {#if shown}
      {#if count > 0}{@render lines()}{:else}<p class="none">{t('agent-runs-none-code')}</p>{/if}
    {/if}
  </section>
{:else if agentLayout && rows.length > 0}
  {@render lines()}
{/if}

{#if starting}
  <NewCodingTaskDialog {backend} {workspaceId} onclose={() => (starting = false)} />
{/if}

<style>
  .run-strip {
    border-bottom: 1px solid var(--color-line);
  }
  .strip-head {
    display: flex;
    align-items: center;
    gap: var(--space-04);
    padding: var(--space-04) var(--space-06);
  }
  .title {
    font-weight: 600;
  }
  .spacer {
    flex: 1;
  }
  .none {
    margin: 0;
    padding: 0 var(--space-06) var(--space-04);
    color: var(--color-text-muted);
  }
  .agent-runs {
    list-style: none;
    margin: 0;
    padding: var(--space-04) var(--space-06);
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
    border-bottom: 1px solid var(--color-line);
  }
  .run-strip .agent-runs {
    border-bottom: 0;
    padding-top: 0;
  }
  .agent-run {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  .line {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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
</style>
