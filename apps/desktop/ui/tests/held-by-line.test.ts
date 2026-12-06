// @vitest-environment happy-dom
// A refusal that names the task holding the item (ScreensModule.md SM-LIVE-1 to SM-LIVE-4; 2C wire
// W-HOLD-1): one test per scenario, drawn through the error line every move, rename and bin uses.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import type { ServiceError } from '../src/lib/service-api/types.gen';
import ErrorLine from '../src/lib/views/ErrorLine.svelte';
import { taskWords } from '../src/lib/views/HeldByLine.svelte';
import { err, ok, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const RUN = uid('run');
const WS = uid('ws');
const OLD = 'An agent is working on it. Try again when its task ends.';
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const inUse = (held?: string): ServiceError => ({ code: 'FILE_MOVE_IN_USE', message: OLD, held_by_run: held ?? null });
const task = (free_text: string) => ({ id: uid('task'), workspace_id: WS, arguments: [], attached_artefacts: [], free_text, requested_at: '2026-12-06T10:00:00Z', target: { kind: 'agent' } });

async function flush(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    await settle();
    flushSync();
  }
}

type Reply = Parameters<Awaited<ReturnType<typeof appWith>>['transport']['on']>[1];

async function draw(error: ServiceError, replies: { get?: Reply; stop?: Reply } = {}) {
  const { app, transport } = await appWith((t) =>
    t
      .on('runs.get', replies.get ?? ok({ run: { id: RUN }, task: task("Read Acme's supply agreement\nand list the risks"), workspace_id: WS }))
      .on('runs.stop', replies.stop ?? ok({})),
  );
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(ErrorLine as never, { target, props: { error } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  return { transport, target };
}

const stopButton = (target: HTMLElement) => [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Stop task');

describe('A refusal that names its task (SM-LIVE)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-1
  it('Error — a running task holds the folder: its words and Stop task are drawn', async () => {
    const { target, transport } = await draw(inUse(RUN));
    expect(transport.sentOf('runs.get').map((e) => e.input)).toEqual([{ run_id: RUN }]);
    expect(clean(target.textContent)).toContain("“Read Acme's supply agreement” is working in here.");
    expect(clean(target.textContent)).not.toContain(OLD);
    expect(stopButton(target)).toBeDefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-2
  it('Stop task sends runs.stop and then says the task has stopped', async () => {
    const { target, transport } = await draw(inUse(RUN));
    stopButton(target)!.click();
    await flush();
    expect(transport.sentOf('runs.stop').map((e) => e.input)).toEqual([{ run_id: RUN }]);
    expect(clean(target.textContent)).toContain('The task has stopped. Try again.');
    expect(stopButton(target)).toBeUndefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-2
  it('Error — a refused stop keeps Stop task and says why', async () => {
    const { target } = await draw(inUse(RUN), { stop: err('SUP_RUN_NOT_FOUND', 'That task has already ended.') });
    stopButton(target)!.click();
    await flush();
    expect(clean(target.textContent)).toContain('That task has already ended.');
    expect(stopButton(target)).toBeDefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-1
  it('Edge — runs.get fails: the old sentence is drawn and no Stop task', async () => {
    const { target } = await draw(inUse(RUN), { get: err('SUP_RUN_NOT_FOUND', 'Gone.') });
    expect(clean(target.textContent)).toContain(OLD);
    expect(stopButton(target)).toBeUndefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-4
  it('Edge — an error without held_by_run is drawn with its own sentence and reads no run', async () => {
    const { target, transport } = await draw(inUse());
    expect(clean(target.textContent)).toContain(OLD);
    expect(transport.sentOf('runs.get')).toEqual([]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LIVE-4
  it("the task's words are its summary, else the first line of its request cut to 60", () => {
    expect(taskWords({ ...task('ignored'), summary: 'Compare the three supplier quotes' } as never)).toBe('Compare the three supplier quotes');
    expect(taskWords(task('One line\nTwo') as never)).toBe('One line');
    const long = 'x'.repeat(80);
    expect(taskWords(task(long) as never)).toBe(`${'x'.repeat(59)}…`);
  });
});
