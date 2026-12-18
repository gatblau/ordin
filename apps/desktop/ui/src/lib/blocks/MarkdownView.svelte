<script lang="ts">
  // A Markdown document as a formatted page. The text becomes a tree (markdown.ts) and the tree becomes
  // elements, so markup in the text is shown literally. A link to a web address is a link that opens in
  // the person's browser, its address always shown (SM-WBL-1, SM-WBL-2); any other link is never a link (2C §7).
  import { isWebLink, parseMarkdown } from './markdown';
  import MermaidFigure from './MermaidFigure.svelte';
  import type { Inline } from './markdown';
  import { t } from '../i18n/fluent';
  import type { ServiceError } from '../service-api/types.gen';
  import ErrorLine from '../views/ErrorLine.svelte';
  import WebLink from './WebLink.svelte';

  interface Props {
    source: string;
    /** Draw each link's target after its words, as text (an approval's content view, SM-SF-1.5). */
    showTargets?: boolean;
    /** Draw a Mermaid block as a diagram (the document page and knowledge pages); otherwise it stays code (SM-MM-2). */
    diagrams?: boolean;
  }
  // spec: ordin-desktop/components/ScreensModule#SM-MM-2
  let { source, showTargets = false, diagrams = false }: Props = $props();
  const blocks = $derived(parseMarkdown(source, { diagrams }));

  /** The refusal of the last web link followed (SM-WBL-2). */
  let linkError = $state.raw<ServiceError | null>(null);
</script>

{#snippet inlines(list: Inline[])}
  {#each list as part, i (i)}
    {#if part.kind === 'strong'}<strong>{part.text}</strong>{:else if part.kind === 'emphasis'}<em>{part.text}</em>{:else if part.kind === 'code'}<code>{part.text}</code>{:else if part.kind === 'link' && isWebLink(part.target)}<WebLink text={part.text} target={part.target} onerror={(e) => (linkError = e)} />{:else if part.kind === 'link'}{part.text}{#if showTargets}{' '}({part.target}){/if}{:else}{part.text}{/if}
  {/each}
{/snippet}

<div class="markdown">
  {#each blocks as block, index (index)}
    {#if block.kind === 'heading'}
      <svelte:element this={`h${Math.min(6, block.level + 2)}`}>{@render inlines(block.inlines)}</svelte:element>
    {:else if block.kind === 'paragraph'}
      <p>{@render inlines(block.inlines)}</p>
    {:else if block.kind === 'list'}
      <svelte:element this={block.ordered ? 'ol' : 'ul'}>
        {#each block.items as item, k (k)}<li>{@render inlines(item)}</li>{/each}
      </svelte:element>
    {:else if block.kind === 'quote'}
      <blockquote>{@render inlines(block.inlines)}</blockquote>
    {:else if block.kind === 'code'}
      <pre><code>{block.text}</code></pre>
    {:else if block.kind === 'diagram'}
      <!-- A component is never a direct child of .markdown: its scoped rules would then reach every element (SM-MM-3). -->
      <div class="diagram-wrap"><MermaidFigure text={block.text} /></div>
    {:else if block.kind === 'table'}
      <!-- SM-MT-5: a table scrolls sideways in its own labelled region, never the page. -->
      <!-- A scrolling region must take focus so a keyboard can scroll it (SM-MT-5). -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="table-wrap" role="region" aria-label={t('markdown-table')} tabindex="0">
        <table>
          <thead>
            <tr>{#each block.header as cell, k (k)}<th scope="col" style:text-align={block.align[k]}>{@render inlines(cell)}</th>{/each}</tr>
          </thead>
          <tbody>
            {#each block.rows as row, r (r)}
              <tr>{#each row as cell, k (k)}<td style:text-align={block.align[k]}>{@render inlines(cell)}</td>{/each}</tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <hr />
    {/if}
  {/each}
</div>
{#if linkError !== null}<ErrorLine error={linkError} />{/if}

<style>
  .markdown {
    line-height: 1.5;
  }
  /* The reading width holds every block but a table (SM-MT-5). */
  .markdown > :not(.table-wrap) {
    max-inline-size: 70ch;
  }
  .table-wrap {
    overflow-x: auto;
    max-inline-size: 100%;
    margin-block: var(--space-sm);
  }
  table {
    border-collapse: collapse;
  }
  th,
  td {
    border: 1px solid var(--color-line);
    padding: var(--space-04) var(--space-sm);
    vertical-align: top;
  }
  blockquote {
    margin-inline: 0;
    padding-inline-start: var(--space-12);
    border-inline-start: 3px solid var(--color-line);
    color: var(--color-text-muted);
  }
  pre {
    overflow: auto;
    padding: var(--space-sm);
    background: var(--color-surface);
    border-radius: var(--radius-md);
  }
</style>
