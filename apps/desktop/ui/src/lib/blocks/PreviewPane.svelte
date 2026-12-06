<script lang="ts">
  // spec: ordin-desktop/components/ScreensModule#SM-PDF-1
  // spec: ordin-desktop/components/ScreensModule#SM-PV-1
  // spec: ordin-desktop/components/ScreensModule#SM-HP-1
  // spec: ordin-desktop/components/ScreensModule#SM-HP-2
  // spec: ordin-desktop/components/ScreensModule#SM-HP-3
  // spec: ordin-desktop/components/ScreensModule#SM-DG-4
  // spec: ordin-desktop/components/ScreensModule#SM-ZM-1
  // spec: ordin-desktop/components/ScreensModule#SM-ZM-2
  // spec: ordin-desktop/components/ScreensModule#SM-ZM-3
  // spec: ordin-desktop/components/ScreensModule#SM-TB-1
  // A `Preview` from the core drawn as the document page draws a `files.preview` result: text as text
  // nodes, an image from its bytes, a PDF page by page (SM-PDF-1, amended January 2026, user decision;
  // Approved by the user January 2026), a thumbnail; for `none`, nothing (SM-SF-1.1), or on the document
  // page a line saying so (SM-PV-1). The pane draws content only: actions on the document live in its ⋯ menu.
  import { t } from '../i18n/fluent';
  import type { Preview } from '../service-api/types.gen';
  import DiagramView from './DiagramView.svelte';
  import MarkdownView from './MarkdownView.svelte';
  import PdfView from './pdf/PdfView.svelte';
  import ZoomControl, { ZOOMS, ZOOM_DEFAULT } from './ZoomControl.svelte';

  interface Props {
    preview: Preview;
    /** The file's name, used as the image's text alternative. */
    label: string;
    /** Show where each Markdown link points (an approval's content view). */
    showTargets?: boolean;
    /** The document page: `none` says there is no preview (SM-PV-1). */
    onDocumentPage?: boolean;
    /** **Open in its app** after the last page drawn of a long PDF (SM-PDF-1); absent where it is not offered. */
    onopen?: () => void;
    /** SM-TB-1: the document page draws the zoom in its own toolbar; the pane scales by `zoomAt` only. */
    zoomInToolbar?: boolean;
    zoomAt?: number;
  }
  let { preview, label, showTargets = false, onDocumentPage = false, onopen, zoomInToolbar = false, zoomAt = $bindable(ZOOM_DEFAULT) }: Props = $props();

  // Vector images are left out on purpose: only raster types are drawn from bytes.
  const IMAGE_TYPES = ['image/png', 'image/jpeg', 'image/gif', 'image/webp'];

  // SM-HP-1: the page's own policy. Nothing loads but data images; nothing runs (the frame's sandbox
  // has no token, and no script source is allowed).
  const PAGE_CSP = "default-src 'none'; img-src data:; style-src 'unsafe-inline'";

  // SM-HP-2: the source instead of the page; back to the page whenever another preview arrives.
  // SM-ZM-3: the zoom is not remembered; every preview opens at 100%.
  let showSource = $state(false);
  const zoom = $derived(ZOOMS[zoomAt] ?? 1);
  // SM-ZM-2: the pane's width at 100% (measured outside the zoom), so a diagram's cap is its width at 100%.
  let paneWidth = $state(0);
  $effect(() => {
    void preview;
    showSource = false;
    zoomAt = ZOOM_DEFAULT;
  });

  // SM-HP-1: the theme's text, background and font, read from the pane's tokens, for the page's style.
  let pane: HTMLElement | undefined = $state();
  // CSS system colours until the tokens are read (the frame cannot see the window's properties).
  const THEME_FALLBACK = { color: 'CanvasText', background: 'Canvas', font: 'system-ui, sans-serif' };
  let theme = $state(THEME_FALLBACK);
  $effect(() => {
    if (pane === undefined) return;
    const style = getComputedStyle(pane);
    const read = (token: string, fallback: string): string => style.getPropertyValue(token).trim() || fallback;
    theme = {
      color: read('--color-text', THEME_FALLBACK.color),
      background: read('--color-surface', THEME_FALLBACK.background),
      font: read('--font-body', THEME_FALLBACK.font),
    };
  });

  /** A CSS value with nothing that could close the style element or the declaration. */
  const safe = (value: string): string => value.replace(/[<>{};"&]/g, '');

  // The theme's values go on the page's body; the page's own style holds layout rules only.
  // SM-ZM-2: on the document page, the zoom step (a number from ZOOMS, never page text) scales the page.
  const pageDocument = (html: string, scale: number): string =>
    `<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${PAGE_CSP}">` +
    `<style>${onDocumentPage ? `html{zoom:${Number(scale)}}` : ''}body{margin:0;padding:12px;overflow-wrap:anywhere}img{max-width:100%;height:auto}` +
    `table{border-collapse:collapse}td,th{border:1px solid currentColor;padding:4px 8px}` +
    `blockquote{margin:8px 0;padding:8px 12px;border-left:3px solid currentColor}pre{white-space:pre-wrap}</style>` +
    `<body style="color:${safe(theme.color)};background:${safe(theme.background)};font-family:${safe(theme.font)}">` +
    html;
</script>

{#if preview.kind === 'diagram'}
  <!-- SM-DG-4: a draw.io diagram, drawn by the bundled viewer page in its own frame. -->
  <DiagramView xml={preview.xml} pages={preview.pages} {label} />
{:else if preview.kind === 'page'}
  <div class="page" bind:this={pane}>
    <div class="tools">
      <button type="button" class="link" onclick={() => (showSource = !showSource)}>{t(showSource ? 'doc-show-page' : 'doc-show-source')}</button>
      {#if onDocumentPage && !showSource && !zoomInToolbar}<ZoomControl bind:zoomAt />{/if}
    </div>
    {#if showSource}
      <pre class="plain">{preview.source}</pre>
    {:else}
      <!-- SM-HP-1: a sandbox with no token: no scripts, no same origin, no forms, no navigation. -->
      <iframe class="frame" title={label} sandbox="" srcdoc={pageDocument(preview.html, zoom)}></iframe>
    {/if}
  </div>
{:else if preview.kind === 'text'}
  {#if preview.markdown && onDocumentPage}
    <!-- SM-ZM-1, SM-ZM-2: on the document page a Markdown document zooms. -->
    <div class="zoomed" bind:clientWidth={paneWidth}>
      {#if !zoomInToolbar}<ZoomControl bind:zoomAt />{/if}
      <div class="zoom-body" style:zoom={zoom} style:--pane-width={paneWidth > 0 ? `${paneWidth}px` : undefined}><MarkdownView source={preview.text} {showTargets} diagrams /></div>
    </div>
  {:else if preview.markdown}
    <MarkdownView source={preview.text} {showTargets} diagrams />
  {:else}
    <pre class="plain">{preview.text}</pre>
  {/if}
{:else if preview.kind === 'image'}
  {#if IMAGE_TYPES.includes(preview.media_type)}
    <img class="picture" src={`data:${preview.media_type};base64,${preview.bytes_b64}`} alt={label} />
  {:else}
    <p>{t('block-cannot-show')}</p>
  {/if}
{:else if preview.kind === 'thumbnail'}
  <img class="picture" src={`data:image/png;base64,${preview.png_b64}`} alt={label} />
{:else if preview.kind === 'pdf'}
  <!-- SM-PDF-1: pdf.js draws the pages on canvases; no `object`, `embed` or `iframe` (object-src 'none'). -->
  <PdfView bytes={preview.bytes_b64} {label} {onopen} />
{:else if onDocumentPage}
  <!-- SM-PV-1: no preview of this kind (kind `none`): a line, never an empty page. -->
  <p class="secondary">{t('doc-no-preview')}</p>
{/if}

<style>
  .plain {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    margin: 0;
  }
  .page {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2, 8px);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    align-items: center;
  }
  .zoomed {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .zoom-body {
    min-inline-size: 0;
  }
  /* SM-ZM-2: the drawing's own inline `max-width:100%` holds it to the column, which CSS zoom leaves the same
     on screen. Here the cap is the diagram's width at 100% (the pane or the 70ch reading column, whichever is
     narrower), so the zoom scales every diagram by its percentage; a wider one scrolls in its own figure.
     The cap sits on the drawing's box, not the SVG: Pele gives the SVG its own `font:16px`, and the macOS
     web view does not zoom a `ch` measured in that font, so a wide diagram kept its size there. */
  .zoom-body :global(figure.diagram .drawing) {
    inline-size: min(var(--pane-width, 100%), 70ch);
  }
  .zoom-body :global(figure.diagram .drawing svg) {
    max-inline-size: 100% !important;
  }
  .frame {
    inline-size: 100%;
    block-size: 70vh;
    border: 0;
  }
  .picture {
    max-inline-size: 100%;
    block-size: auto;
  }
</style>
