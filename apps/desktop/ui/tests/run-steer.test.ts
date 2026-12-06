// @vitest-environment happy-dom
// The task screen's message box for one coding run (ScreensModule.md SM-CG-7.1; OrdinHost.md OH-STEER):
// one test per scenario and Error Table row of the box.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import RunSteerBox from '../src/lib/views/RunSteerBox.svelte';
import RunScreen from '../src/lib/views/RunScreen.svelte';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { WS } from './fixed-support';
import { err, hello, LOCAL, ok, R1_GROUPS, settle, type FakeTransport } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const RUN_A = uid('run-a');
const RUN_B = uid('run-b');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();

async function flush(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    await settle();
    flushSync();
  }
}

async function app(setup: (t: FakeTransport) => void): Promise<{ app: AppContext; transport: FakeTransport }> {
  const made = await appWith((tr) => {
    tr.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS, 'runs', 'journal'])));
    setup(tr);
  });
  made.transport.sent.length = 0;
  return made;
}

async function drawBox(runId: string, setup: (t: FakeTransport) => void) {
  const made = await app(setup);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(RunSteerBox as never, {
    target,
    props: { backend: made.app.local, workspaceId: WS, runId } as never,
    context: new Map<unknown, unknown>([[APP_KEY, made.app]]),
  });
  await flush();
  return { target, transport: made.transport };
}

function type(target: HTMLElement, text: string): void {
  const box = target.querySelector<HTMLTextAreaElement>('textarea')!;
  box.value = text;
  box.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}

function send(target: HTMLElement): void {
  const button = [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Send')!;
  button.click();
}

describe('The task screen steers one run (SM-CG-7.1)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-CG-7
  it('Happy path — steering one run: the message goes to that run only', async () => {
    const { target, transport } = await drawBox(RUN_A, (t) => t.on('runs.steer', ok('told')));
    expect(clean(target.querySelector('label')?.textContent)).toBe('Message for this run only');
    type(target, 'Leave the tests alone');
    send(target);
    await flush();
    expect(transport.sentOf('runs.steer').map((e) => e.input)).toEqual([{ workspace_id: WS, run_id: RUN_A, text: 'Leave the tests alone' }]);
    expect(transport.sentOf('runs.steer').some((e) => (e.input as { run_id: string }).run_id === RUN_B)).toBe(false);
    expect(transport.sentOf('ordin.send_message')).toEqual([]);
    expect(clean(target.querySelector('.sent')?.textContent)).toBe('Leave the tests alone');
    expect(target.querySelector<HTMLTextAreaElement>('textarea')!.value).toBe('');
  });

  // Row: An empty steering message — not sent; focus stays in the box.
  it('Edge — an empty message is not sent and focus stays in the box', async () => {
    const { target, transport } = await drawBox(RUN_A, (t) => t.on('runs.steer', ok('told')));
    type(target, '   ');
    send(target);
    await flush();
    expect(transport.sentOf('runs.steer')).toEqual([]);
    expect(document.activeElement).toBe(target.querySelector('textarea'));
  });

  // Row: Steering a run that has ended, whose agent takes no message, or that waits to start.
  it.each([
    ['OH_RUN_ENDED', 'This run has finished; start a new one to change it.'],
    ['OH_STEER_UNSUPPORTED', "This agent can't take a message while it works. Stop it and start again with your change."],
    ['OH_STEER_NOT_STARTED', "It hasn't started yet; your message can go once it does."],
  ])('Error — %s draws its sentence under the box and keeps the text', async (code, sentence) => {
    const { target } = await drawBox(RUN_A, (t) => t.on('runs.steer', err(code, sentence)));
    type(target, 'Use the existing helper');
    send(target);
    await flush();
    expect(clean(target.textContent)).toContain(sentence);
    expect(target.querySelector<HTMLTextAreaElement>('textarea')!.value).toBe('Use the existing helper');
    expect(target.querySelector('.sent')).toBeNull();
  });
});

describe('The run screen and the box (SM-CG-7.1)', () => {
  // SPEC-GAP-1: until a run view says whether its run has a coding task (plan 29 FU-023), no box is drawn.
  it('Edge — a running document run draws no message box', async () => {
    const made = await app((t) =>
      t.on(
        'runs.get',
        ok({
          workspace_id: WS,
          run: {
            id: RUN_A,
            state: 'running',
            end_reason: null,
            agent: { kind: 'agent_instance', agent_instance_id: uid('agent') },
            adapter: 'claude_local',
            origin: { kind: 'task' },
            inputs_used: [],
            limits: { wall_clock_secs: 3600, idle_timeout_secs: 600 },
            queued_at: '2026-12-06T10:00:00.000Z',
            usage: {},
          },
          task: null,
        }),
      ),
    );
    const target = document.createElement('div');
    document.body.appendChild(target);
    drawn = mount(RunScreen as never, {
      target,
      props: { backend: made.app.local, workspaceId: WS, instance: RUN_A } as never,
      context: new Map<unknown, unknown>([[APP_KEY, made.app]]),
    });
    await settle(30);
    expect(target.querySelector('textarea')).toBeNull();
  });
});
