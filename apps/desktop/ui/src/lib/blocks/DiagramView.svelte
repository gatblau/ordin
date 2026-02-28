<script lang="ts" module>
  /** SM-DG-1: the viewer page, carried with the screens' static files. */
  export const VIEWER_PAGE = '/drawio-viewer.html';
  /** SM-DG-8: how long the pane waits for the viewer's answer. */
  export const ANSWER_TIMEOUT_MS = 10_000;
</script>

<script lang="ts">
  // spec: ordin-desktop/components/ScreensModule#SM-DG-4
  // spec: ordin-desktop/components/ScreensModule#SM-DG-5
  // spec: ordin-desktop/components/ScreensModule#SM-DG-7
  // spec: ordin-desktop/components/ScreensModule#SM-DG-8
  // A draw.io diagram (FileService.md FS-DG-2) drawn by the bundled viewer page in a frame sandboxed
  // with scripts only. The diagram reaches the frame by one message; the frame answers drawn or failed.
  // Page tabs choose the page; Show the source shows the document as text.
  import { untrack } from 'svelte';
  import { t } from '../i18n/fluent';

  interface Props {
    xml: string;
    pages: string[];
    label: string;
  }
  let { xml, pages, label }: Props = $props();

  let frame: HTMLIFrameElement | undefined = $state();
  let page = $state(0);
  let showSource = $state(false);
  let failed = $state(false);
  let loaded = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  // The choice, the source switch and a failure reset when another file opens (SM-DG-7, SM-DG-8).
  // A frame already showing is sent the new document; a frame drawn again sends it when it loads.
  $effect(() => {
    void xml;
    untrack(() => {
      const showing = loaded && !showSource && !failed;
      page = 0;
      focused = 0;
      showSource = false;
      failed = false;
      if (showing) send();
    });
  });

  function dark(): boolean {
    const set = document.documentElement.getAttribute('data-theme');
    if (set === 'dark') return true;
    if (set === 'light') return false;
    return typeof matchMedia === 'function' && matchMedia('(prefers-color-scheme: dark)').matches;
  }

  function stopWaiting(): void {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
  }

  // SPEC-GAP-2: SM-DG-8 names the log line `screens.diagram_not_drawn`, but the screens have no log
  // channel to the core; the line goes to the WebView's console only.
  function notDrawn(reason: 'failed' | 'timeout'): void {
    stopWaiting();
    failed = true;
    loaded = false;
    console.warn('screens.diagram_not_drawn', { reason });
  }

  /** SM-DG-5: the one hand-off message, sent again for another page. */
  function send(): void {
    const target = frame?.contentWindow;
    if (!target) return;
    stopWaiting();
    target.postMessage({ type: 'ordin-diagram', xml, page, theme: dark() ? 'dark' : 'light' }, '*');
    timer = setTimeout(() => notDrawn('timeout'), ANSWER_TIMEOUT_MS);
  }

  // SM-DG-5: only the frame's own window, and only the two answers.
  function onMessage(event: MessageEvent): void {
    if (!frame || event.source !== frame.contentWindow) return;
    const type = (event.data as { type?: unknown } | null)?.type;
    if (type === 'ordin-diagram-drawn') stopWaiting();
    else if (type === 'ordin-diagram-failed') notDrawn('failed');
  }

  $effect(() => {
    window.addEventListener('message', onMessage);
    return () => {
      window.removeEventListener('message', onMessage);
      stopWaiting();
    };
  });

  // SM-DG-7: another page is sent to the frame already loaded; the frame is not reloaded.
  function choose(index: number): void {
    page = index;
    focused = index;
    send();
  }

  function toggleSource(): void {
    stopWaiting();
    showSource = !showSource;
    loaded = false;
  }

  // SM-DG-7: arrow keys move between the tabs; Enter or Space chooses.
  let focused = $state(0);
  let tabs: HTMLButtonElement[] = $state([]);
  function onKey(event: KeyboardEvent, index: number): void {
    if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') {
      event.preventDefault();
      const step = event.key === 'ArrowRight' ? 1 : -1;
      focused = (index + step + pages.length) % pages.length;
      tabs[focused]?.focus();
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      choose(index);
    }
  }
</script>

<div class="diagram">
  <button type="button" class="link" onclick={toggleSource}>{t(showSource ? 'doc-show-page' : 'doc-show-source')}</button>
  {#if showSource}
    <pre class="plain">{xml}</pre>
  {:else if failed}
    <p class="secondary">{t('doc-diagram-not-drawn')}</p>
    <pre class="plain">{xml}</pre>
  {:else}
    {#if pages.length >= 2}
      <div class="tabs" role="tablist" aria-label={label}>
        {#each pages as name, index (index)}
          <button
            type="button"
            role="tab"
            bind:this={tabs[index]}
            aria-selected={index === page}
            tabindex={index === focused ? 0 : -1}
            onclick={() => choose(index)}
            onkeydown={(event) => onKey(event, index)}>{name}</button
          >
        {/each}
      </div>
    {/if}
    <!-- SM-DG-4: scripts only; no same origin, no forms, no navigation of the app. -->
    <iframe
      class="frame"
      title={label}
      sandbox="allow-scripts"
      src={VIEWER_PAGE}
      bind:this={frame}
      onload={() => {
        loaded = true;
        send();
      }}
    ></iframe>
  {/if}
</div>

<style>
  .diagram {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-2, 8px);
  }
  .tabs {
    display: flex;
    gap: var(--space-1, 4px);
    flex-wrap: wrap;
  }
  .tabs [aria-selected='true'] {
    font-weight: 600;
    border-block-end: 2px solid currentColor;
  }
  .frame {
    inline-size: 100%;
    block-size: 70vh;
    border: 0;
  }
  .plain {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    margin: 0;
  }
</style>
