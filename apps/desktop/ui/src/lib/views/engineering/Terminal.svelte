<script lang="ts">
  // The engineer's terminal screen (xterm.js, loaded on first use). On a server's workspace there are
  // no code views yet (`server-no-code-views`).
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { ScreenProps } from '../../shell/screens';
  import ErrorLine from '../ErrorLine.svelte';
  import { appOrNull } from '../fixed/util';
  import { readFromDocument, terminalTheme, watchTheme } from './code-theme';
  import { ensureProject } from './projects';
  import { TerminalController } from './terminal-controller.svelte';
  import { loadXterm } from './xterm';
  import { terminalRuns, takeRuns } from './terminal-run.svelte';

  let { backend, instance }: ScreenProps = $props();
  // The app context is read while the screen is set up; Svelte's getContext answers nothing in onMount, so
  // the terminal never started (plan 04 FU-005).
  const app = appOrNull();

  let host = $state<HTMLElement | null>(null);
  let controller = $state<TerminalController | null>(null);
  const noCode = $derived(backend.kind === 'server');
  let stop: (() => void) | null = null;
  // SM-TFIT-3: the tab and the heading name the repository once its project is read; "Terminal" until then.
  // spec: ordin-desktop/components/ScreensModule#SM-TFIT-3
  let repository = $state<string | null>(null);
  const title = $derived(repository === null ? t('engineering-terminal-title') : t('engineering-terminal-tab', { repository }));

  // SM-MK-4: a line left for this project's terminal (a Makefile's Run) is sent once the stream is open,
  // and at once when it already is.
  // spec: ordin-desktop/components/ScreensModule#SM-MK-4
  $effect(() => {
    const c = controller;
    const projectId = instance ?? '';
    if (c === null || c.stream === null || c.closed || (terminalRuns.get(projectId)?.length ?? 0) === 0) return;
    void (async () => {
      for (const line of takeRuns(projectId)) await c.input(line);
    })();
  });

  onMount(() => {
    if (noCode) return;
    void nameTab();
    void start();
    return () => {
      stop?.();
      void controller?.close();
    };
  });

  async function nameTab(): Promise<void> {
    if (app === null || instance === null) return;
    const read = await ensureProject(backend.handle, instance);
    if (!read.ok) return;
    repository = read.project.display_name;
    app.screens.retitle(`terminal:${instance}`, title);
  }

  async function start(): Promise<void> {
    if (app === null || host === null) return;
    const { Terminal, FitAddon } = await loadXterm();
    // The screen may have closed while xterm loaded: a detached host takes no terminal.
    if (host?.isConnected !== true) return;
    const term = new Terminal({
      cursorBlink: true,
      convertEol: false,
      // A link in terminal output comes from a command or an agent: never open it (secscan F2).
      linkHandler: { activate: () => {} },
    });
    // SM-TFIT-1: sized to the whole box before the shell starts; SM-TFIT-2: refitted, once a frame at most,
    // whenever the box changes size, never while it is hidden (zero width or height).
    // spec: ordin-desktop/components/ScreensModule#SM-TFIT-1
    // spec: ordin-desktop/components/ScreensModule#SM-TFIT-2
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host);
    const box = host;
    const refit = (): void => {
      if (box.clientWidth === 0 || box.clientHeight === 0) return;
      fit.fit();
    };
    refit();
    let frame = 0;
    const observer = new ResizeObserver(() => {
      if (frame !== 0) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        refit();
      });
    });
    observer.observe(box);
    const paint = (): void => {
      term.options.theme = terminalTheme(readFromDocument());
    };
    paint();
    const stopPaint = watchTheme(paint);
    const c = new TerminalController(backend.handle, app.streams, (bytes) => term.write(bytes));
    controller = c;
    const data = term.onData((text) => void c.input(text));
    const size = term.onResize(({ cols, rows }) => void c.resize(cols, rows));
    stop = () => {
      observer.disconnect();
      if (frame !== 0) cancelAnimationFrame(frame);
      stopPaint();
      data.dispose();
      size.dispose();
      term.dispose();
    };
    await c.open(instance ?? '', term.cols, term.rows);
  }
</script>

<section class="terminal" aria-labelledby="terminal-heading">
  <h2 id="terminal-heading" tabindex="-1" data-region-focus>{title}</h2>
  {#if noCode}
    <p>{t('server-no-code-views')}</p>
  {:else}
    <ErrorLine error={controller?.error ?? null} />
    <div class="terminal-host" bind:this={host}></div>
  {/if}
</section>

<style>
  /* Like the code editor, the terminal fills its screen's body (SM-TFIT-1). */
  .terminal {
    display: flex;
    flex-direction: column;
    max-inline-size: none;
    min-block-size: 60vh;
    block-size: 100%;
  }
  .terminal-host {
    flex: 1 1 auto;
    min-block-size: 240px;
    min-inline-size: 0;
    overflow: hidden;
  }
</style>
