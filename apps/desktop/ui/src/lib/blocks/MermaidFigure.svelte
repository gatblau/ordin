<script lang="ts">
  // One Mermaid diagram as a figure (SM-MM-3), drawn again when its text or the theme changes (SM-MM-8);
  // when it cannot be drawn, the line and its text as code (SM-MM-7). Shared by MarkdownView and the
  // knowledge page so both readers draw a diagram the same way (SM-MM-2).
  import { drawDiagram, watchTheme } from './mermaid';
  import { t } from '../i18n/fluent';

  // spec: ordin-desktop/components/ScreensModule#SM-MM-3

  interface Props {
    text: string;
  }
  let { text }: Props = $props();

  let svg = $state.raw<DocumentFragment | null>(null);
  let failed = $state(false);
  let asked = 0;

  async function draw(source: string): Promise<void> {
    const mine = ++asked;
    const result = await drawDiagram(source);
    if (mine !== asked) return;
    failed = !result.ok;
    svg = result.ok ? result.svg : null;
  }

  $effect(() => {
    void draw(text);
  });
  // spec: ordin-desktop/components/ScreensModule#SM-MM-8
  $effect(() => watchTheme(() => void draw(text)));

  /** The SVG reaches the page only as DOMPurify's nodes (SM-MM-6, `mermaid.ts`); a copy, so a redraw of the same figure still has them. */
  function insert(drawn: DocumentFragment) {
    return (node: HTMLElement) => {
      node.replaceChildren(drawn.cloneNode(true));
      // SM-ZM-2: the drawing's width as a CSS length, so a zoomed pane scales the diagram with its text. The
      // web view zooms CSS lengths but not an SVG's own `width` attribute, so diagrams kept their size.
      const drawing = node.querySelector('svg');
      const width = Number(drawing?.getAttribute('width'));
      if (drawing !== null && Number.isFinite(width) && width > 0) drawing.style.inlineSize = `${width}px`;
    };
  }
</script>

{#if failed}
  <div class="diagram-failed">
    <p>{t('markdown-diagram-failed')}</p>
    <pre><code>{text}</code></pre>
  </div>
{:else}
  <figure class="diagram" role="img" aria-label={t('markdown-diagram')}>
    {#if svg !== null}<div class="drawing" {@attach insert(svg)}></div>{/if}
  </figure>
{/if}

<style>
  .diagram {
    margin-inline: 0;
    margin-block: var(--space-sm);
    overflow-x: auto;
  }
  /* SM-MM-8 (amended): Pele's colours and fonts from the app's tokens, so both themes follow. */
  .drawing {
    --pele-bg: var(--color-background);
    --pele-fg: var(--color-text);
    --pele-muted: var(--color-text-muted);
    --pele-line: var(--color-line-strong);
    --pele-surface: var(--color-surface);
    --pele-surface-alt: var(--color-diagram-path-fill);
    --pele-accent: var(--color-accent);
    --pele-border: var(--color-line-strong);
    --pele-font: var(--font-body);
    --pele-font-mono: var(--font-mono);
  }
  .drawing :global(svg) {
    max-inline-size: 100%;
    block-size: auto;
  }
  pre {
    overflow: auto;
    padding: var(--space-sm);
    background: var(--color-surface);
    border-radius: var(--radius-md);
  }
</style>
