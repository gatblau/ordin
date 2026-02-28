<script lang="ts">
  // **New page…** (ScreensModule.md SM-FO-9): a title, and the folder below `knowledge/` it goes in (the top
  // for the Knowledge row), changed with the folder picker rooted at the own folder's `knowledge/`, 4 levels
  // deep. One main action, **Create page**, sends `knowledge.write`; the page then opens ready to edit. A
  // refusal is drawn here and the dialog stays open.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FO-9
  import { onMount } from 'svelte';

  import { t } from '../i18n/fluent';
  import type { ServiceError } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { appOrNull } from '../views/fixed/util';
  import FolderPicker from './FolderPicker.svelte';
  import { bare, joined, type FolderTarget } from './folders.svelte';
  import { focusableIn, trapIndex } from './focus';
  import { editOnOpen, KNOWLEDGE_FOLDER_LEVELS } from './knowledge-tree';
  import { openScreen } from './open-item';
  import { KNOWLEDGE_FOLDER } from './own-folder';
  import { makeKey, SCREEN_IDS } from './screens';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    /** The workspace's own folder, where `knowledge/` is. */
    ownPlaceId: string;
    /** The folder below `knowledge/` the page goes in to start with; "" for the top. */
    folder?: string;
    onclose: () => void;
  }
  let { backend, workspaceId, ownPlaceId, folder: given = '', onclose }: Props = $props();

  const app = appOrNull();
  let title = $state('');
  // svelte-ignore state_referenced_locally
  let folder = $state(bare(given));
  let error = $state<ServiceError | null>(null);
  let sending = $state(false);
  let picking = $state(false);
  let root = $state<HTMLElement | null>(null);
  let field = $state<HTMLInputElement | null>(null);
  const headingId = `new-page-${Math.random().toString(36).slice(2, 10)}`;

  onMount(() => {
    const opener = document.activeElement;
    field?.focus();
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  });

  const knowledgeRoot = (): FolderTarget => ({ placeId: ownPlaceId, folder: KNOWLEDGE_FOLDER, name: t('tree-knowledge') });

  async function chosen(target: FolderTarget): Promise<ServiceError | null> {
    const path = bare(target.folder);
    folder = path === KNOWLEDGE_FOLDER ? '' : path.slice(KNOWLEDGE_FOLDER.length + 1);
    picking = false;
    return null;
  }

  async function create(): Promise<void> {
    const name = title.trim();
    if (name === '' || sending) return;
    sending = true;
    try {
      const out = await backend.handle.call('knowledge.write', { workspace_id: workspaceId, title: name, body_markdown: `# ${name}\n`, ...(folder === '' ? {} : { folder }) });
      if (out.kind === 'error') {
        error = out.error;
        return;
      }
      editOnOpen.add(out.result.page_id);
      onclose();
      if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.knowledge, out.result.page_id), { title: name });
    } finally {
      sending = false;
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (picking) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      onclose();
    } else if (event.key === 'Tab' && root !== null) {
      const items = focusableIn(root);
      const next = trapIndex(items.indexOf(document.activeElement as HTMLElement), items.length, event.shiftKey);
      if (next >= 0) {
        event.preventDefault();
        items[next]?.focus();
      }
    }
  }
</script>

<div class="dialog-backdrop">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div bind:this={root} class="dialog" role="dialog" aria-modal="true" aria-labelledby={headingId} tabindex="-1" {onkeydown}>
    <h2 id={headingId}>{t('knowledge-new-title')}</h2>
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void create();
      }}
    >
      <label class="field-label" for={`${headingId}-title`}>{t('knowledge-title')}</label>
      <input id={`${headingId}-title`} bind:this={field} bind:value={title} type="text" autocomplete="off" />
      <p class="field-label">{t('knowledge-folder')}</p>
      <p class="folder-line">
        <span data-testid="new-page-folder">{folder === '' ? t('knowledge-folder-top') : folder}</span>
        <button type="button" class="small" onclick={() => (picking = true)}>{t('knowledge-folder-change')}</button>
      </p>
      <ErrorLine {error} />
      <div class="dialog-buttons">
        <button type="submit" class="go" data-default="true" disabled={title.trim() === '' || sending}>{t('knowledge-create')}</button>
        <button type="button" onclick={onclose}>{t('confirm-cancel')}</button>
      </div>
    </form>
  </div>
</div>
{#if picking}
  <FolderPicker
    {backend}
    {workspaceId}
    roots={[knowledgeRoot()]}
    start={{ placeId: ownPlaceId, folder: joined(KNOWLEDGE_FOLDER, folder) }}
    verb={t('folder-choose')}
    maxDepth={KNOWLEDGE_FOLDER_LEVELS}
    onchoose={chosen}
    oncancel={() => (picking = false)}
  />
{/if}

<style>
  .field-label {
    display: block;
    margin: 0 0 4px;
  }
  input {
    width: 100%;
    box-sizing: border-box;
    margin-bottom: 12px;
  }
  .folder-line {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0 0 12px;
  }
</style>
