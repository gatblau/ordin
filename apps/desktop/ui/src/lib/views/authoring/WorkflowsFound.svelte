<script lang="ts">
  // Workflows in linked repositories (SM-WF-12; screen `workflows-found:<workspace id>`): every workflow file in
  // the workspace's linked repositories, with **Add…**, or **Open** for a file the workspace already follows.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-WF-12
  import { onMount } from 'svelte';

  import type { CommandOutcome, ResultOf } from '../../backend/backend';
  import { formatDate } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import type { RepositoryWorkflowFile, ServiceError, WorkflowSummary } from '../../service-api/types.gen';
  import { openScreen } from '../../shell/open-item';
  import { makeKey, type ScreenProps } from '../../shell/screens';
  import ErrorLine from '../ErrorLine.svelte';
  import { appOrNull } from '../fixed/util';
  import { keepImportNotices } from './workflow.svelte';

  let { backend, workspaceId, instance }: ScreenProps = $props();
  // svelte-ignore state_referenced_locally
  const ws = instance ?? workspaceId ?? '';
  const app = appOrNull();

  let files = $state.raw<RepositoryWorkflowFile[] | null>(null);
  let followed = $state.raw<WorkflowSummary[]>([]);
  let error = $state.raw<ServiceError | null>(null);
  let addError = $state.raw<ServiceError | null>(null);

  async function load(): Promise<void> {
    const out = await backend.handle.call('workflows.list_in_repositories', { workspace_id: ws });
    if (out.kind === 'error') return void (error = out.error);
    error = null;
    files = out.result;
    const all: WorkflowSummary[] = [];
    let cursor: string | null = null;
    do {
      const page: CommandOutcome<ResultOf<'workflows.list'>> = await backend.handle.call('workflows.list', { workspace_id: ws, cursor });
      if (page.kind === 'error') break;
      all.push(...page.result.items);
      cursor = page.result.next_cursor ?? null;
    } while (cursor !== null);
    followed = all;
  }
  onMount(() => void load());

  /** The workflow of this workspace shared from the same folder under the same file name, if any. */
  const followerOf = (file: RepositoryWorkflowFile): WorkflowSummary | undefined =>
    followed.find(
      (w) =>
        w.shared &&
        w.shared.file_name === file.file_name &&
        w.shared.host === file.folder.host &&
        w.shared.repository === file.folder.repository &&
        w.shared.folder === file.folder.folder,
    );

  function openWorkflow(id: string, title: string): void {
    if (app !== null) openScreen(app, backend.id, ws, makeKey('workflow', id), { title });
  }

  async function add(file: RepositoryWorkflowFile): Promise<void> {
    const out = await backend.handle.call('workflows.add_from_repository', {
      workspace_id: ws,
      host: file.folder.host,
      repository: file.folder.repository,
      folder: file.folder.folder,
      file_name: file.file_name,
    });
    if (out.kind === 'error') return void (addError = out.error);
    addError = null;
    keepImportNotices(out.result.workflow_id, out.result.check.notices);
    openWorkflow(out.result.workflow_id, file.file_name);
  }
</script>

<section class="found" aria-labelledby="found-heading">
  <h2 id="found-heading" tabindex="-1" data-region-focus>{t('workflow-found-title')}</h2>
  <ErrorLine {error} onretry={() => void load()} />
  <ErrorLine error={addError} />
  {#if files !== null}
    {#if files.length === 0}
      <p class="secondary">{t('workflow-found-none')}</p>
    {:else}
      <ul class="list-rows">
        {#each files as file (`${file.folder.host}/${file.folder.repository}/${file.folder.folder}/${file.file_name}`)}
          {@const mine = followerOf(file)}
          <li class="list-row">
            <span class="grow">
              <b>{file.file_name}</b>
              <span class="secondary small">
                {file.company
                  ? t('workflow-found-company')
                  : t('workflow-found-where', { origin: t(`signin-kind-${file.folder.host}`), repository: file.folder.repository, folder: file.folder.folder })}
              </span>
              <span class="secondary small">{t('workflow-found-changed', { by: file.last_changed_by, date: formatDate(file.last_changed_at) })}</span>
            </span>
            {#if mine !== undefined}
              <button type="button" class="small" onclick={() => openWorkflow(mine.workflow_id, mine.name)}>{t('card-open')}</button>
            {:else}
              <button type="button" class="small" onclick={() => void add(file)}>{t('workflow-found-add')}</button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

<style>
  .grow {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .secondary {
    color: var(--color-text-muted);
  }
  .small {
    font-size: 13px;
  }
</style>
