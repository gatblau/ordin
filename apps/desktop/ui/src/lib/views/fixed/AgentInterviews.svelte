<script lang="ts">
  // The Agent builder's interviews (SM-AG-9, SM-AG-10), drawn on its page only: one line per interview —
  // title, status in words and date — latest first; choosing a line shows the interview in place, a heading
  // per section and its items; **Save as file** is offered on this computer only.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AG-9
  // spec: ordin-desktop/components/ScreensModule#SM-AG-10
  import type { BackendState } from '../../store/backend-state.svelte';
  import { answers } from '../../backend/groups';
  import { formatDate } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { AgentInterviews, interviewStatusMessage, sectionMessage } from './agent-interviews.svelte';
  import { appOrNull } from './util';

  let { backend, workspaceId }: { backend: BackendState; workspaceId: string } = $props();
  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  const list = new AgentInterviews(backend.handle, workspaceId, answers(backend, 'authoring.builder_runs'));
  const revision = $derived(backend.workspaceRevision(workspaceId));
  const canSave = $derived(backend.kind === 'local' && answers(backend, 'authoring.save_description'));
  let saveError = $state<ServiceError | null>(null);
  let saving = $state(false);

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
      <li>
        <button type="button" class="link" aria-expanded={list.open === row.id} onclick={() => { saveError = null; void list.toggle(row.id); }}>
          {t('agent-page-interview-line', { title: row.title, status: t(interviewStatusMessage(row.status)), date: formatDate(row.updated_at) })}
        </button>
        {#if list.unfinished.has(row.id)}<span class="mark">{t('agent-page-interview-unfinished')}</span>{/if}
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
      </li>
    {/each}
  </ul>
{/if}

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
  .secondary {
    color: var(--color-text-muted);
  }
  .interview {
    padding: var(--space-sm) 0 var(--space-sm) var(--space-12);
    white-space: pre-line;
  }
</style>
