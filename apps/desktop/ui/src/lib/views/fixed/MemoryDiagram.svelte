<script lang="ts">
  // The memory diagram (ADR-120 item 2; SM-SF-21): ECharts' `graph` series through `chart-draw.ts`'s loader.
  // The canvas is hidden from assistive technology: the lists beside it are its equivalent (SM-SF-22). A
  // press on a box or an arrow is handed to the screen; the drawing itself changes nothing. When drawing
  // fails, `UI_CHART_RENDER_FAILED` is recorded and the canvas is not shown, so the lists stand alone.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-SF-21
  // spec: ordin-desktop/components/ScreensModule#SM-SF-22
  // spec: ordin-desktop/components/ScreensModule#SM-SF-28
  // spec: ordin-desktop/components/ScreensModule#SM-SF-32
  // spec: ordin-desktop/components/ScreensModule#SM-SF-34
  import { onMount } from 'svelte';

  import type { DiagnosticSink } from '../../backend/backend';
  import { drawChart, loadEcharts, type ChartInstance, type ChartLoader } from '../../blocks/chart-draw';
  import { t } from '../../i18n/fluent';
  import type { DiagramView } from '../../service-api/types.gen';
  import { clampZoom, diagramColours, diagramOption, diagramPress, ZOOM_MAX, ZOOM_MIN, ZOOM_STEP, type DiagramPress } from './diagram-option';

  interface Props {
    view: DiagramView;
    diagnostics: DiagnosticSink | undefined;
    onpress: (press: Exclude<DiagramPress, null>) => void;
    /** The fact whose panel is open, drawn marked (SM-SF-28). */
    selected?: string | null;
    /** The chart library; ECharts unless a test gives its own. */
    load?: ChartLoader;
  }
  let { view, diagnostics, onpress, selected = null, load = loadEcharts }: Props = $props();

  let element = $state<HTMLElement | null>(null);
  let failed = $state(false);
  let instance: ChartInstance | null = null;
  /** SM-SF-34: the series' zoom, followed through the wheel and pinch (`graphRoam`) and the buttons. */
  let zoom = $state(1);

  const reducedMotion = (): boolean => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  // The theme's colours, read when drawn and again on a theme change (ADR-116).
  const option = (v: DiagramView): ReturnType<typeof diagramOption> => {
    const style = getComputedStyle(document.documentElement);
    return diagramOption(v, diagramColours((name) => style.getPropertyValue(name).trim()), { animate: !reducedMotion(), selected, zoom });
  };

  function redraw(): void {
    if (instance === null) return;
    try {
      instance.setOption(option(view), true);
    } catch {
      diagnostics?.record('UI_CHART_RENDER_FAILED');
      failed = true;
    }
  }

  onMount(() => {
    let disposed = false;
    const cleanups: Array<() => void> = [];
    void (async () => {
      if (element === null) return;
      const result = await drawChart(element, option(view), diagnostics, load);
      if (disposed) {
        if (result.kind === 'drawn') result.instance.dispose();
        return;
      }
      if (result.kind === 'failed') {
        failed = true;
        return;
      }
      instance = result.instance;
      instance.on?.('click', (params) => {
        const press = diagramPress(params);
        if (press !== null) onpress(press);
      });
      instance.on?.('graphRoam', (params) => {
        const factor = (params as { zoom?: unknown } | null)?.zoom;
        if (typeof factor === 'number') zoom = clampZoom(zoom * factor);
      });
      // Drawn again on a theme change (ADR-116), and resized with its box.
      const scheme = matchMedia('(prefers-color-scheme: dark)');
      scheme.addEventListener('change', redraw);
      cleanups.push(() => scheme.removeEventListener('change', redraw));
      const attributes = new MutationObserver(redraw);
      attributes.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'style'] });
      cleanups.push(() => attributes.disconnect());
      if (typeof ResizeObserver === 'function') {
        const size = new ResizeObserver(() => instance?.resize());
        size.observe(element);
        cleanups.push(() => size.disconnect());
      }
    })();
    return () => {
      disposed = true;
      for (const stop of cleanups) stop();
      instance?.dispose();
      instance = null;
    };
  });

  // A new `DiagramView` (a new centre) or a new selected fact redraws the same canvas.
  $effect(() => {
    void view;
    void selected;
    redraw();
  });

  /** SM-SF-34: Zoom in and Zoom out keep the layout and the pan; Fit lays the drawing out again at size 1. */
  function zoomBy(factor: number): void {
    zoom = clampZoom(zoom * factor);
    instance?.setOption({ series: [{ zoom }] });
  }
  function fit(): void {
    zoom = 1;
    redraw();
  }
</script>

<div class="diagram-frame" hidden={failed}>
  <div bind:this={element} class="diagram-canvas" aria-hidden="true"></div>
  <div class="diagram-zoom">
    <button type="button" class="small" disabled={zoom <= ZOOM_MIN} onclick={() => zoomBy(1 / ZOOM_STEP)}>{t('doc-pdf-zoom-out')}</button>
    <button type="button" class="small" disabled={zoom >= ZOOM_MAX} onclick={() => zoomBy(ZOOM_STEP)}>{t('doc-pdf-zoom-in')}</button>
    <button type="button" class="small" onclick={fit}>{t('memory-diagram-fit')}</button>
  </div>
</div>
<!-- A drawing failure is said in words, so the person knows why only the lists are there (SM-SF-21). -->
{#if failed}<p class="diagram-not-drawn" role="status">{t('memory-diagram-not-drawn')}</p>{/if}

<style>
  /* SM-SF-32: as wide as the centre and 70% of the window's height, never under 420 px. */
  .diagram-frame {
    position: relative;
  }
  .diagram-frame[hidden] {
    display: none;
  }
  .diagram-zoom {
    position: absolute;
    inset-block-start: var(--space-sm);
    inset-inline-end: var(--space-sm);
    display: flex;
    gap: var(--space-04);
  }
  .diagram-canvas {
    inline-size: 100%;
    block-size: 70vh;
    min-block-size: 420px;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
    background: var(--color-background);
  }
  .diagram-not-drawn {
    margin: 0;
    color: var(--color-text-muted);
  }
</style>
