<script lang="ts">
  // The **Knowledge** row of a workspace (SM-KG-1 to SM-KG-3): what Ordin knows here, unfolding to **Wiki**,
  // the pages, and **Memory**, the facts. Each is there when the backend answers it. The row has no screen of
  // its own, so choosing it folds and unfolds it. While a page of the wiki may be out of date the row says so.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-KG-1
  // spec: ordin-desktop/components/ScreensModule#SM-KG-2
  import { answers } from '../backend/groups';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { BackendState } from '../store/backend-state.svelte';
  import { appOrNull } from '../views/fixed/util';
  import KnowledgeTreeGroup from './KnowledgeTreeGroup.svelte';
  import MemoryTreeRow from './MemoryTreeRow.svelte';

  let { backend, workspaceId }: { backend: BackendState; workspaceId: string } = $props();

  const app = appOrNull();
  // Kept beside the unfolded pages of the wiki, whose own keys are `<key>` and `<key>#<folder>`.
  // svelte-ignore state_referenced_locally
  const key = `${backend.id}:${workspaceId}!`;
  let open = $state(app?.prefs.knowledgeUnfolded().includes(key) ?? false);
  let old = $state(false);
  const wiki = $derived(answers(backend, 'knowledge.list'));
  const memory = $derived(answers(backend, 'memory.get'));
  const revision = $derived(backend.workspaceRevision(workspaceId));

  $effect(() => {
    void revision;
    if (wiki) void look();
  });
  /** A list that cannot be read leaves the row as it was; the wiki itself says why it cannot. */
  async function look(): Promise<void> {
    const out = await backend.handle.call('knowledge.list', { workspace_id: workspaceId, filter: 'state:out-of-date' });
    if (out.kind === 'ok') old = out.result.this_workspace.length > 0;
  }

  function toggle(): void {
    open = !open;
    if (app === null) return;
    const others = app.prefs.knowledgeUnfolded().filter((k) => k !== key);
    app.prefs.setKnowledgeUnfolded(open ? [...others, key] : others);
  }
  function onkeydown(event: KeyboardEvent): void {
    // A key that a row inside has answered is not for this one.
    if (event.defaultPrevented) return;
    if ((event.key === 'ArrowRight' && !open) || (event.key === 'ArrowLeft' && open)) {
      event.preventDefault();
      event.stopPropagation();
      toggle();
    }
  }
  const verb = $derived(open ? t('tree-knowledge-group-hide') : t('tree-knowledge-group-show'));
</script>

{#if wiki || memory}
  <div role="treeitem" aria-selected="false" aria-expanded={open} tabindex="-1" class="tree-leaf" data-testid="knowledge-group" {onkeydown}>
    <div class="tree-line">
      <button type="button" class="tree-toggle" class:open tabindex="-1" aria-label={verb} title={verb} onclick={toggle}><Icon name="chev" size="twist" /></button>
      <button type="button" class="tree-row leaf" onclick={toggle}><span class="icon-tile" data-tint="memory"><Icon name="know" /></span>{t('tree-knowledge')}{#if old}<span class="old" role="img" aria-label={t('tree-knowledge-old')} title={t('tree-knowledge-old')}></span>{/if}</button>
    </div>
    {#if open}
      <div role="group" class="inside">
        {#if wiki}<KnowledgeTreeGroup {backend} {workspaceId} />{/if}
        {#if memory}<MemoryTreeRow {backend} {workspaceId} />{/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  /* The arrow sits in the space the row's padding leaves before its icon (tokens.css `.tree-row`). */
  .tree-toggle {
    position: absolute;
    inset-inline-start: 16px;
    z-index: 1;
    inline-size: 18px;
    block-size: 18px;
    min-height: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: none;
    color: var(--color-text-muted);
    border-radius: var(--radius-sm);
    padding: 0;
  }
  .tree-toggle:hover {
    background: var(--color-line);
  }
  .inside {
    display: flex;
    flex-direction: column;
    margin-inline-start: 14px;
  }
  .old {
    inline-size: 8px;
    block-size: 8px;
    border-radius: 50%;
    background: var(--color-waiting);
  }
</style>
