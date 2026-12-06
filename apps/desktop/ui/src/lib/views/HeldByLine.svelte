<script module lang="ts">
  import type { Task } from '../service-api/types.gen';

  /** The task's words: its summary when built (D-SUM-1), else the first line of its request cut to 60. */
  export function taskWords(value: Task & { summary?: string | null }): string {
    const summary = value.summary?.trim();
    if (summary) return summary;
    const request = (value.free_text ?? value.command ?? '').trim();
    const line = request.split(/\r?\n/, 1)[0] ?? '';
    return line.length > 60 ? `${line.slice(0, 59)}…` : line;
  }
</script>

<script lang="ts">
  // A move, rename or bin refused because a running task holds the item: names the task and offers
  // Stop task (ScreensModule.md SM-LIVE-1, SM-LIVE-2, SM-LIVE-4; UX-A99). The run comes from the
  // error's `held_by_run` (2C wire W-HOLD-1); `runs.get` and `runs.stop` go to the local backend,
  // which owns the own folder. Any failure to read the run keeps the error's own sentence.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-1
  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-2
  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-4
  import { t } from '../i18n/fluent';
  import type { ServiceError } from '../service-api/types.gen';
  import { appOrNull } from './fixed/util';

  interface Props {
    error: ServiceError;
  }

  let { error }: Props = $props();

  const app = appOrNull();
  let task = $state<string | null>(null);
  let stopped = $state(false);
  let stopping = $state(false);
  let stopError = $state<ServiceError | null>(null);

  $effect(() => {
    const runId = error.held_by_run;
    task = null;
    stopped = false;
    stopError = null;
    if (!runId || app === null) return;
    let live = true;
    void app.local.handle.call('runs.get', { run_id: runId }).then((out) => {
      if (!live || out.kind !== 'ok' || !out.result.task) return;
      const words = taskWords(out.result.task);
      task = words === '' ? null : words;
    });
    return () => {
      live = false;
    };
  });

  async function stop(): Promise<void> {
    const runId = error.held_by_run;
    if (!runId || app === null || stopping) return;
    stopping = true;
    const out = await app.local.handle.call('runs.stop', { run_id: runId });
    stopping = false;
    if (out.kind === 'ok') stopped = true;
    else stopError = out.error;
  }
</script>

{#if stopped}
  <p class="error-sentence">{t('file-move-try-again')}</p>
{:else if task !== null}
  <p class="error-sentence">{t('file-move-in-use-named', { task })}</p>
  <button type="button" disabled={stopping} onclick={() => void stop()}>{t('file-move-stop-task')}</button>
  {#if stopError !== null}<p class="error-sentence">{stopError.message}</p>{/if}
{:else}
  <p class="error-sentence">{error.message}</p>
{/if}
