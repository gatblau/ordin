<script lang="ts">
  // The reading view of a linked Confluence page that holds a diagram (ScreensModule.md SM-CE-DG-7): the page
  // drawn as the Confluence editor draws it, not editable, with each Mermaid or draw.io macro drawn from the
  // page's attachment by the editor's rules (SM-CE-DG-2 to SM-CE-DG-6). A page with no diagram keeps the
  // sandboxed page frame (SM-HP-1). "Show the source" and the zoom are those of the page frame (SM-HP-2, SM-ZM-2).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CE-DG-7
  import { Editor } from '@tiptap/core';
  import { onDestroy, onMount } from 'svelte';

  import { ZOOMS, ZOOM_DEFAULT } from '../blocks/ZoomControl.svelte';
  import { t } from '../i18n/fluent';
  import { diagramDrawer, type ReadFile } from './confluence-diagrams';
  import { loadStorage } from './confluence-storage';

  interface Props {
    /** The page, as storage format. */
    source: string;
    label: string;
    pagePath: string;
    readFile: ReadFile;
    zoomAt?: number;
  }
  let { source, label, pagePath, readFile, zoomAt = ZOOM_DEFAULT }: Props = $props();

  let host = $state<HTMLDivElement | null>(null);
  let editor: Editor | null = null;
  let showSource = $state(false);
  const zoom = $derived(ZOOMS[zoomAt] ?? 1);

  onMount(() => {
    if (host === null) return;
    const diagram = diagramDrawer(readFile, pagePath, { unavailable: t('editor-diagram-unavailable'), diagram: t('markdown-diagram'), unnamed: (n) => `Page ${n}` });
    const loaded = loadStorage(source, { kept: t('editor-kept'), piece: (name) => t('editor-kept-piece', { name }), diagram });
    editor = new Editor({
      element: host,
      injectCSS: false,
      editable: false,
      extensions: loaded.extensions,
      content: loaded.content,
      editorProps: { attributes: { role: 'document', 'aria-label': label, class: 'md-surface' } },
    });
  });
  onDestroy(() => editor?.destroy());
</script>

<div class="page">
  <div class="tools">
    <button type="button" class="link" onclick={() => (showSource = !showSource)}>{t(showSource ? 'doc-show-page' : 'doc-show-source')}</button>
  </div>
  {#if showSource}<pre class="plain">{source}</pre>{/if}
  <div class="md-host" class:hidden={showSource} style:zoom={zoom} bind:this={host}></div>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .tools {
    display: flex;
    justify-content: flex-end;
  }
  .hidden {
    display: none;
  }
  .plain {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .md-host :global(.md-surface) {
    font-family: var(--font-confluence);
    padding: var(--space-sm) var(--space-12);
    line-height: 1.5;
    overflow-wrap: anywhere;
    outline: none;
  }
  .md-host :global(.md-surface blockquote) {
    margin-inline: 0;
    padding-inline-start: var(--space-12);
    border-inline-start: 3px solid var(--color-line-strong);
  }
  .md-host :global(.md-surface pre) {
    padding: var(--space-sm);
    border-radius: var(--radius-sm);
    background: var(--color-chip);
    font-family: var(--font-mono);
    white-space: pre-wrap;
  }
  .md-host :global(.md-surface a) {
    color: var(--color-accent-ink);
  }
  .md-host :global(.md-surface table) {
    border-collapse: collapse;
  }
  .md-host :global(.md-surface th),
  .md-host :global(.md-surface td) {
    padding: var(--space-04) var(--space-sm);
    border: 1px solid var(--color-line-strong);
    vertical-align: top;
  }
  .md-host :global(.md-surface .kept) {
    margin-block: var(--space-sm);
    padding: var(--space-sm);
    border: 1px dashed var(--color-line-strong);
    border-radius: var(--radius-sm);
    color: var(--color-text-muted);
    white-space: pre-wrap;
  }
  .md-host :global(.md-surface .kept.kept-diagram) {
    border: 0;
    padding: 0;
    color: var(--color-text);
    white-space: normal;
    overflow-x: auto;
  }
  .md-host :global(.md-surface .kept-diagram img),
  .md-host :global(.md-surface .kept-diagram svg) {
    max-inline-size: 100%;
    block-size: auto;
  }
  .md-host :global(.md-surface .diagram-unavailable) {
    margin-block: var(--space-04) 0;
    color: var(--color-text-secondary);
  }
</style>
