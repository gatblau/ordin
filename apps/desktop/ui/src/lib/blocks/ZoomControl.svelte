<script lang="ts" module>
  /** The zoom steps, smallest first (SM-PDF-1, SM-ZM-1). */
  export const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3];
  /** The index of 100%. */
  export const ZOOM_DEFAULT = 2;
</script>

<script lang="ts">
  // Zoom out, the percentage and Zoom in: small square buttons in the editor toolbar's style drawing
  // "−" and "+" (SM-PDF-1, amended January 2026; user decision; Approved by the user January 2026), shared
  // by a PDF and by Markdown documents and pages on the document page (SM-ZM-1).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-PDF-1
  // spec: ordin-desktop/components/ScreensModule#SM-ZM-1
  import { t } from '../i18n/fluent';

  let { zoomAt = $bindable(ZOOM_DEFAULT) }: { zoomAt?: number } = $props();
  const percent = $derived(Math.round((ZOOMS[zoomAt] ?? 1) * 100));
</script>

<div class="zoom" role="group" aria-label={t('doc-pdf-zoom', { percent })}>
  <button type="button" class="zoom-btn" aria-label={t('doc-pdf-zoom-out')} title={t('doc-pdf-zoom-out')} disabled={zoomAt === 0} onclick={() => (zoomAt = Math.max(0, zoomAt - 1))}><span aria-hidden="true">−</span></button>
  <span aria-live="polite">{t('doc-pdf-zoom', { percent })}</span>
  <button type="button" class="zoom-btn" aria-label={t('doc-pdf-zoom-in')} title={t('doc-pdf-zoom-in')} disabled={zoomAt === ZOOMS.length - 1} onclick={() => (zoomAt = Math.min(ZOOMS.length - 1, zoomAt + 1))}><span aria-hidden="true">+</span></button>
</div>

<style>
  .zoom {
    display: flex;
    gap: var(--space-04);
    align-items: center;
  }
  /* The editor toolbar's icon button (MarkdownEditor.svelte `.md-tool`). */
  .zoom-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    inline-size: 1.75rem;
    block-size: 1.75rem;
    min-height: 0;
    padding: 0;
    font-size: 1.125rem;
    line-height: 1;
  }
</style>
