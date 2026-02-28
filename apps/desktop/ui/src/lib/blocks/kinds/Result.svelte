<script lang="ts">
  // spec: ordin-desktop/components/ScreensModule#SM-WF-17
  // spec: ordin-desktop/components/ScreensModule#SM-WF-20
  // `result`: what a task produced with where it is; an offer that waits for an answer; or a list to tick,
  // which is a linked folder's Ready to publish list when it names the folder (SM-WR-13).
  import { answersAll } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import type { ContentRef, RunChange, RunChanges, RunUndone, ServiceError } from '../../service-api/types.gen';
  import ConfirmDialog from '../../views/ConfirmDialog.svelte';
  import ErrorLine from '../../views/ErrorLine.svelte';
  import AskButton from '../AskButton.svelte';
  import { isWaitingForServer } from '../ask';
  import ContentRefLine from '../ContentRefLine.svelte';
  import LinkedChecklist from '../LinkedChecklist.svelte';
  import MarkdownView from '../MarkdownView.svelte';
  import { refKey } from '../refs';
  import type { KindProps } from '../types';
  import { openScreen } from '../../shell/open-item';
  import { makeKey } from '../../shell/screens';
  import { appOrNull } from '../../views/fixed/util';

  let { backend, workspaceId, blockId, block }: KindProps<'result'> = $props();
  // The app context is read while the block is set up; Svelte's getContext answers nothing in a handler.
  const app = appOrNull();

  let busy = $state(false);
  let error = $state<ServiceError | null>(null);
  let ticked = $state<Record<string, boolean>>({});
  const waiting = $derived(backend.conversation.get(workspaceId)?.find((i) => i.block_id === blockId)?.waiting ?? true);
  const disabled = $derived(busy || !waiting || isWaitingForServer(backend) || !backend.groups.has('ordin'));

  async function answer(accept: boolean): Promise<void> {
    if (disabled) return;
    busy = true;
    const out = await backend.handle.call('ordin.answer_block', { block_id: blockId, workspace_id: workspaceId, answer: { kind: 'offer', accept } });
    busy = false;
    if (out.kind === 'ok' && out.result.accepted) {
      error = null;
      backend.markAnswered(workspaceId, blockId);
    } else if (out.kind === 'error') {
      error = out.error;
    }
  }

  // SM-UR-1 to SM-UR-5: what the run changed, and **Undo these changes…**.
  // spec: ordin-desktop/components/ScreensModule#SM-UR-1
  const runId = $derived(block.of === 'produced' ? block.run_id : null);
  const canUndo = $derived(runId !== null && answersAll(backend, ['files.run_changes', 'runs.undo_changes']));
  let changes = $state<RunChanges | null>(null);
  let confirming = $state(false);
  let agentName = $state<string | null>(null);
  let undone = $state<RunUndone | null>(null);

  /** The catalogue id of a code's sentence (EH-SEN-1). */
  const sentenceOf = (code: string): string => t(`error-${code.toLowerCase().replaceAll('_', '-')}`);
  const fileName = (path: string): string => path.split('/').filter((p) => p !== '').pop() ?? path;

  async function readChanges(id: string): Promise<void> {
    const out = await backend.handle.call('files.run_changes', { run_id: id, limit: 200 });
    // A refused read is not shown: the card is drawn as before.
    changes = out.kind === 'ok' ? out.result : null;
  }
  $effect(() => {
    if (runId !== null && canUndo) void readChanges(runId);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-UR-2
  function changeOf(reference: ContentRef): RunChange | undefined {
    if (reference.kind !== 'place_file' || changes === null) return undefined;
    return changes.changes.find((c) => c.place_id === reference.place_id && c.path === reference.relative_path);
  }
  const KIND_WORD = { changed: 'run-change-changed', created: 'run-change-created', deleted: 'run-change-deleted' } as const;

  // spec: ordin-desktop/components/ScreensModule#SM-UR-3
  const actionable = $derived(changes === null ? [] : changes.changes.filter((c) => !c.undone && c.not_undoable == null));
  const kept = $derived(changes === null ? 0 : changes.changes.filter((c) => !c.undone && c.not_undoable != null).length);
  const allUndone = $derived(changes !== null && changes.changes.length > 0 && changes.changes.every((c) => c.undone));

  // spec: ordin-desktop/components/ScreensModule#SM-UR-4
  async function askToUndo(): Promise<void> {
    confirming = true;
    if (runId === null || agentName !== null) return;
    const run = await backend.handle.call('runs.get', { run_id: runId });
    if (run.kind === 'ok' && run.result.run.agent.kind === 'agent_instance' && answersAll(backend, ['agents.get'])) {
      const a = await backend.handle.call('agents.get', { agent_instance_id: run.result.run.agent.agent_instance_id });
      if (a.kind === 'ok') agentName = a.result.instance.display_name;
    }
  }

  // spec: ordin-desktop/components/ScreensModule#SM-UR-5
  async function undo(): Promise<void> {
    confirming = false;
    if (runId === null || busy) return;
    busy = true;
    const out = await backend.handle.call('runs.undo_changes', { workspace_id: workspaceId, run_id: runId });
    busy = false;
    if (out.kind === 'ok') {
      error = null;
      undone = out.result;
      await readChanges(runId);
    } else {
      error = out.error;
    }
  }
</script>

<div class="block-result">
  {#if block.of === 'produced'}
    <!-- SM-RES-1: what the agent said at the end is its own Markdown; it is drawn formatted, like Ordin's messages. -->
    <div class="summary"><MarkdownView source={block.summary} /></div>
    <ul>
      {#each block.items as reference (refKey(reference))}
        {@const change = changeOf(reference)}
        <li>
          <ContentRefLine {backend} {workspaceId} {reference} />
          {#if change !== undefined}
            <span class="run-change">{t(KIND_WORD[change.kind])}</span>
            {#if change.not_undoable != null && !change.undone}
              <span class="run-change-why">{t('run-change-not-undoable', { reason: sentenceOf(change.not_undoable) })}</span>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
  {:else if block.of === 'workflow_saved'}
    <!-- SM-WF-17: a workflow Ordin proposed, saved as version 1, named with Open; it waits for nothing. -->
    {@const saved = block}
    <p class="summary">
      {t('block-workflow-saved', { name: saved.name })}
      <button type="button" class="small" onclick={() => app !== null && openScreen(app, backend.id, workspaceId, makeKey('workflow', saved.workflow_id), { title: saved.name })}>{t('card-open')}</button>
    </p>
  {:else if block.of === 'offer'}
    <!-- SM-WF-20: the question names the workflow when the offer carries its name. -->
    <p class="summary">
      {#if block.workflow_name != null}
        {block.offer === 'save_as_workflow' ? t('block-offer-save-question-named', { name: block.workflow_name }) : t('block-offer-update-question-named', { name: block.workflow_name })}
      {:else}
        {block.offer === 'save_as_workflow' ? t('block-offer-save-question') : t('block-offer-update-question')}
      {/if}
    </p>
    <div class="actions">
      <button type="button" {disabled} onclick={() => void answer(true)}>{block.offer === 'save_as_workflow' ? t('block-offer-save') : t('block-offer-update')}</button>
      <button type="button" {disabled} onclick={() => void answer(false)}>{t('block-not-now')}</button>
    </div>
  {:else if block.confluence_link_id}
    <h4>{block.title}</h4>
    <LinkedChecklist {backend} {workspaceId} confluenceLinkId={block.confluence_link_id} />
  {:else}
    <h4>{block.title}</h4>
    <ul>
      {#each block.items as reference (refKey(reference))}
        <li>
          <label>
            <input type="checkbox" checked={ticked[refKey(reference)] === true} onchange={(e) => (ticked[refKey(reference)] = e.currentTarget.checked)} />
            <ContentRefLine {backend} {workspaceId} {reference} />
          </label>
        </li>
      {/each}
    </ul>
  {/if}
  {#if block.of !== 'offer' && block.of !== 'workflow_saved'}
    <AskButton {backend} {workspaceId} labelId="block-ask-about-this" text={t('block-ask-text-this', { title: block.of === 'produced' ? block.summary : block.title })} attachments={block.items} />
  {/if}
  {#if changes !== null}
    {#if changes.too_many}
      <p>{t('run-undo-too-many')}</p>
    {:else if actionable.length > 0}
      <button type="button" disabled={busy} onclick={() => void askToUndo()}>{t('run-undo')}</button>
    {:else if allUndone}
      <p>{t('run-undo-done')}</p>
    {/if}
  {/if}
  <div class="run-undone" aria-live="polite">
    {#if undone !== null}
      <p>{t('run-undone', { count: undone.restored + undone.binned + undone.brought_back })}</p>
      {#if undone.skipped.length > 0}
        <p>{t('run-undone-skipped', { skipped: undone.skipped.length })}</p>
        <ul>
          {#each undone.skipped as skip (`${skip.place_id}:${skip.path}`)}
            <li>{t('run-undone-skipped-file', { file: fileName(skip.path), reason: sentenceOf(skip.code) })}</li>
          {/each}
        </ul>
      {/if}
    {/if}
  </div>
  <ErrorLine {error} />
</div>
{#if confirming}
  <ConfirmDialog
    title={agentName !== null ? t('run-undo-title', { agent: agentName, count: actionable.length }) : t('run-undo-title-unnamed', { count: actionable.length })}
    body={t('run-undo-body')}
    verb={t('run-undo-verb')}
    onconfirm={() => void undo()}
    oncancel={() => (confirming = false)}
  >
    {#if kept > 0}<p>{t('run-undo-body-some-kept', { kept })}</p>{/if}
  </ConfirmDialog>
{/if}

<style>
  .block-result {
    display: flex;
    flex-direction: column;
    gap: 10px;
    align-items: flex-start;
  }
  .block-result > :is(p, h4, ul) {
    margin: 0;
  }
  .block-result > h4 {
    font-size: 15px;
  }
  .summary {
    overflow-wrap: anywhere;
  }
  ul {
    list-style: none;
    padding: 0;
    display: grid;
    gap: var(--space-04);
  }
  .run-change,
  .run-change-why {
    margin-inline-start: var(--space-sm);
    color: var(--color-text-muted);
  }
  .actions {
    display: flex;
    gap: var(--space-sm);
  }
</style>
