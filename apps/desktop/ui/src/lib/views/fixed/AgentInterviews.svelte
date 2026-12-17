<script lang="ts">
  // The Agent builder's interviews (SM-AG-9, SM-AG-10), drawn on its page only: one line per interview —
  // title, status in words and date — latest first; choosing a line shows the interview in place, a heading
  // per section and its items; **Save as file** is offered on this computer only.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AG-9
  // spec: ordin-desktop/components/ScreensModule#SM-AG-10
  //
  // Amended 2026-12-17: under each interview, its builder runs newest first ("<date time> · <operation> ·
  // <status>" with **Open**, which opens the run's screen in front), the latest 3 then **Show all**; runs
  // with no interview under "Other runs"; the line's mark is the latest run's outcome.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AB-15
  //
  // Amended 2026-12-17: each run line carries its short id; only the newest passed build or fix of each
  // group reads "Ready to add".
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AB-16
  import type { BackendState } from '../../store/backend-state.svelte';
  import { answers } from '../../backend/groups';
  import { formatDate } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import type { ServiceError } from '../../service-api/types.gen';
  import type { BuilderRunSummary } from '../../service-api/authoring.gen';
  import { openScreen } from '../../shell/open-item';
  import { makeKey } from '../../shell/screens';
  import { BUILDER_RUN_SCREEN, newestAddable, operationMessage, shortRunId, statusMessage } from '../authoring/builder-run.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { AgentInterviews, interviewStatusMessage, latestOutcome, RUNS_SHOWN, sectionMessage } from './agent-interviews.svelte';
  import { appOrNull } from './util';

  let { backend, workspaceId }: { backend: BackendState; workspaceId: string } = $props();
  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  const list = new AgentInterviews(backend.handle, workspaceId, answers(backend, 'authoring.builder_runs'));
  const revision = $derived(backend.workspaceRevision(workspaceId));
  const canSave = $derived(backend.kind === 'local' && answers(backend, 'authoring.save_description'));
  let saveError = $state<ServiceError | null>(null);
  let saving = $state(false);
  /** The interviews (or `other`) whose runs are all shown. */
  let showingAll = $state<string[]>([]);

  function openRun(run: BuilderRunSummary): void {
    if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(BUILDER_RUN_SCREEN, run.id), { title: t('builder-run-title'), inFront: true });
  }

  function outcome(run: BuilderRunSummary): string {
    const o = latestOutcome(run);
    return o.status === null ? t(o.message) : t(o.message, { status: t(o.status) });
  }

  function toggleAll(key: string): void {
    showingAll = showingAll.includes(key) ? showingAll.filter((k) => k !== key) : [...showingAll, key];
  }

  $effect(() => {
    void revision;
    void list.load();
  });

  async function save(id: string): Promise<void> {
    saving = true;
    const outcome = await list.save(id);
    saving = false;
    saveError = outcome.kind === 'error' ? outcome.error : null;
    if (outcome.kind === 'saved') app?.shell.announce(t('agent-page-interview-saved'));
  }
</script>

<h3>{t('agent-page-interviews')}</h3>
<ErrorLine error={list.error} onretry={() => void list.load()} />
{#if list.loaded && list.rows.length === 0 && list.error === null}
  <p class="secondary">{t('agent-page-no-interviews')}</p>
{:else}
  <ul class="plain">
    {#each list.rows as row (row.id)}
      {@const runs = list.runs.get(row.id) ?? []}
      <li>
        <button type="button" class="link" aria-expanded={list.open === row.id} onclick={() => { saveError = null; void list.toggle(row.id); }}>
          {t('agent-page-interview-line', { title: row.title, status: t(interviewStatusMessage(row.status)), date: formatDate(row.updated_at) })}
        </button>
        {#if runs[0] !== undefined}<span class="mark" data-testid="interview-outcome">{outcome(runs[0])}</span>{/if}
        {#if list.open === row.id && list.view !== null}
          <div class="interview" role="region" aria-label={row.title}>
            {#each list.view.sections as section (section.key)}
              {@const items = section.items.filter((i) => i.superseded_by == null)}
              <h4>{t(sectionMessage(section.key))}</h4>
              {#if items.length === 0}
                <p class="secondary">{t('agent-page-interview-section-empty')}</p>
              {:else}
                <ul>
                  {#each items as item (item.evidence)}<li>{item.text}</li>{/each}
                </ul>
              {/if}
            {/each}
            {#if canSave}
              <ErrorLine error={saveError} />
              <button type="button" disabled={saving} onclick={() => void save(row.id)}>{t('agent-page-interview-save')}</button>
            {/if}
          </div>
        {/if}
        {@render runList(row.id, runs)}
      </li>
    {/each}
  </ul>
  {#if list.otherRuns.length > 0}
    <h4>{t('agent-page-other-runs')}</h4>
    {@render runList('other', list.otherRuns)}
  {/if}
{/if}

{#snippet runList(key: string, runs: BuilderRunSummary[])}
  {#if runs.length > 0}
    {@const all = showingAll.includes(key)}
    {@const addable = newestAddable(runs)}
    <ul class="plain runs" aria-label={t('agent-page-runs')} data-testid="builder-runs">
      {#each all ? runs : runs.slice(0, RUNS_SHOWN) as run (run.id)}
        <li data-testid="builder-run">
          <span>{t('agent-page-run-line', { date: formatDate(run.updated_at, { dateStyle: 'medium', timeStyle: 'short' }), id: shortRunId(run.id), operation: t(operationMessage(run.operation)), status: t(statusMessage(run.status)) })}</span>
          {#if addable?.id === run.id}<span class="mark" data-testid="run-ready">{t('agent-page-interview-ready')}</span>{/if}
          <button type="button" class="link" onclick={() => openRun(run)}>{t('agent-page-run-open')}</button>
        </li>
      {/each}
    </ul>
    {#if runs.length > RUNS_SHOWN}
      <button type="button" class="link" aria-expanded={all} onclick={() => toggleAll(key)}>{all ? t('agent-page-runs-show-fewer') : t('agent-page-runs-show-all', { count: runs.length })}</button>
    {/if}
  {/if}
{/snippet}

<style>
  h3 {
    margin: var(--space-sm) 0 0;
    font-size: 15px;
  }
  h4 {
    margin: var(--space-sm) 0 0;
    font-size: 14px;
  }
  .plain {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .link {
    border: 0;
    background: none;
    padding: 0;
    min-height: 0;
    text-align: start;
    color: var(--color-accent-ink, inherit);
  }
  .mark {
    margin-inline-start: var(--space-sm);
    color: var(--color-text-muted);
  }
  .runs {
    padding-inline-start: var(--space-12);
    color: var(--color-text-muted);
  }
  .runs li {
    display: flex;
    gap: var(--space-sm);
    align-items: baseline;
  }
  .secondary {
    color: var(--color-text-muted);
  }
  .interview {
    padding: var(--space-sm) 0 var(--space-sm) var(--space-12);
    white-space: pre-line;
  }
</style>
