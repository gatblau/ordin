// @vitest-environment happy-dom
// SM-PG-6 and SM-PG-7: a progress card starts from what the run has already done, and a crew's card
// shows each member at work.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import BlockBody from '../src/lib/blocks/BlockBody.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import { err, event, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);
let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = '0192f0a1-7c3e-7b2a-9d41-5e6f7a8b9c0d';
const RUN = '0192a1c2-3344-7556-8677-8899aabbccdd';
const CREW = '0192a1c2-3344-7556-8677-8899aabbccee';
const M1 = '0192a1c2-3344-7556-8677-8899aabbcc01';
const M2 = '0192a1c2-3344-7556-8677-8899aabbcc02';
const A1 = '0192a1c2-3344-7556-8677-8899aabbcca1';
const A2 = '0192a1c2-3344-7556-8677-8899aabbcca2';
const GROUPS = [...R1_GROUPS, 'runs', 'crews'];
const step = (run: string, position: number, mark: string) => ({ id: `${run}-s${position}`, position, line: `Step ${position}`, mark, plan_version: 1, run_id: run, events_seen: [], marks_set: [], came_from: 'agents_plan' });

function runView(id: string, agent: string, progress: unknown) {
  return {
    run: { id, adapter: 'claude', agent: { kind: 'agent_instance', agent_instance_id: agent }, inputs_used: [], limits: {}, origin: { kind: 'conversation' }, queued_at: '2026-12-11T10:00:00Z', started_at: '2026-12-11T10:00:01Z', state: 'running', usage: {} },
    startup: null,
    workspace_id: WS,
    task: null,
    ...(progress !== undefined ? { progress } : {}),
  };
}
const agentOf = (name: string) => ok({ instance: { display_name: name } });

/** Text without Fluent's bidi isolation marks. */
const plain = (s: string | null | undefined): string => (s ?? '').replace(/[\u2068\u2069]/g, '');

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

async function draw(block: unknown, setup: (t: import('./support/fake-backend').FakeTransport) => void) {
  const { app, transport } = await appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, GROUPS)));
    setup(t);
  });
  const target = document.createElement('div');
  document.body.appendChild(target);
  let seq = 0;
  const send = async (body: unknown) => {
    transport.emit(event(LOCAL, ++seq, body as never));
    await flush();
  };
  return {
    app,
    transport,
    target,
    send,
    // Sends live events numbered from `from`.
    sendAt: async (at: number, body: unknown) => {
      transport.emit(event(LOCAL, at, body as never));
      await flush();
    },
    mountIt: async () => {
      drawn = mount(BlockBody as never, { target, props: { backend: app.local, workspaceId: WS, blockId: 'b1', block } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
      await flush();
    },
  };
}

describe('A progress card starts from what the run has already done (SM-PG-6)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-PG-6
  it('Happy path — a card opened mid-run shows earlier lines, and a new line appears once after them', async () => {
    const lines = Array.from({ length: 12 }, (_, i) => `Line ${i + 1}`);
    const plan = [step(RUN, 1, 'done'), step(RUN, 2, 'now'), step(RUN, 3, 'next'), step(RUN, 4, 'next')];
    const w = await draw({ kind: 'plan_progress', subject: { kind: 'run', run_id: RUN } }, (t) =>
      t.on('runs.get', ok(runView(RUN, A1, { lines, plan_version: 1, steps: plan, last_seq: 30 }))),
    );
    await w.mountIt();
    expect(w.transport.sentOf('runs.get')).toHaveLength(1);
    const r = w.app.local.runs.get(RUN)!;
    expect(r.seeded).toBe(true);
    expect(r.plan?.steps).toHaveLength(4);
    expect(r.progressLines.map((l) => (l.kind === 'line' ? l.line : ''))).toEqual(lines);
    // A live line the seeding covered is not drawn twice; a newer one is drawn once.
    await w.sendAt(30, { kind: 'run_progress', run_id: RUN, progress: { line: 'Line 12' } });
    await w.sendAt(31, { kind: 'run_progress', run_id: RUN, progress: { line: 'Line 13' } });
    const after = w.app.local.runs.get(RUN)!.progressLines.map((l) => (l.kind === 'line' ? l.line : ''));
    expect(after).toEqual([...lines, 'Line 13']);
    expect(plain(w.target.textContent)).toContain('Now: Step 2');
  });

  it('Edge case — a live line received before the reply is drawn after the seeded lines', async () => {
    let answer: (v: unknown) => void = () => undefined;
    const reply = new Promise((resolve) => (answer = resolve));
    const w = await draw({ kind: 'plan_progress', subject: { kind: 'run', run_id: RUN } }, (t) =>
      t.on('runs.get', async () => (await reply) as never),
    );
    const seeding = w.app.local.seedRun(RUN);
    await w.sendAt(40, { kind: 'run_progress', run_id: RUN, progress: { line: 'Live forty' } });
    answer(ok(runView(RUN, A1, { lines: ['Seeded one', 'Seeded two'], steps: [], last_seq: 39 })));
    await seeding;
    const got = w.app.local.runs.get(RUN)!.progressLines.map((l) => (l.kind === 'line' ? l.line : ''));
    expect(got).toEqual(['Seeded one', 'Seeded two', 'Live forty']);
    expect(w.app.local.runs.get(RUN)!.seededTo).toBe(39);
  });

  it('Error — a refused runs.get draws what live events give, and no error line', async () => {
    const w = await draw({ kind: 'plan_progress', subject: { kind: 'run', run_id: RUN } }, (t) =>
      t.on('runs.get', err('SVC_NOT_ANSWERED', 'No.')),
    );
    await w.send({ kind: 'run_progress', run_id: RUN, progress: { line: 'Live only' } });
    await w.mountIt();
    const r = w.app.local.runs.get(RUN)!;
    expect(r.seeded).toBe(true);
    expect(r.progressLines.map((l) => (l.kind === 'line' ? l.line : ''))).toEqual(['Live only']);
    expect(w.target.querySelector('[role="alert"]')).toBeNull();
    // Seeding is once: a second draw sends nothing more.
    await w.app.local.seedRun(RUN);
    expect(w.transport.sentOf('runs.get')).toHaveLength(1);
  });
});

describe("A crew's progress card shows each member at work (SM-PG-7)", () => {
  const crewsGet = (members: string[], number = 1) =>
    ok({ crew_run: { id: CREW, state: 'running' }, rounds: [{ crew_run_id: CREW, number, coordinator_decision: '', guardrail_decisions: [], member_runs: members, opened_at: '2026-12-11T10:00:00Z' }] });

  // spec: ordin-desktop/components/ScreensModule#SM-PG-7
  it("Happy path — one row per member with the agent's name, its state word and its Now sentence", async () => {
    const w = await draw({ kind: 'plan_progress', subject: { kind: 'crew_run', crew_run_id: CREW } }, (t) =>
      t
        .on('crews.get', crewsGet([M1, M2]))
        .on('runs.get', (input) => {
          const id = (input as { run_id: string }).run_id;
          return id === M1
            ? ok(runView(M1, A1, { lines: [], plan_version: 1, steps: [step(M1, 1, 'now')], last_seq: 5 }))
            : ok(runView(M2, A2, { lines: ['Reading the quote'], steps: [], last_seq: 5 }));
        })
        .on('agents.get', (input) => agentOf((input as { agent_instance_id: string }).agent_instance_id === A1 ? 'Writer' : 'Checker')),
    );
    await w.mountIt();
    const rows = [...w.target.querySelectorAll('.members li')].map((li) => plain(li.textContent).replace(/\s+/g, ' ').trim());
    expect(rows).toHaveLength(2);
    expect(rows[0]).toContain('Writer: Step 1');
    expect(rows[1]).toContain('Checker: Reading the quote');
    expect(rows[0]).toContain('Working');
  });

  it('Edge case — a new round re-reads crews.get and shows its members', async () => {
    let members = [M1];
    const w = await draw({ kind: 'plan_progress', subject: { kind: 'crew_run', crew_run_id: CREW } }, (t) =>
      t
        .on('crews.get', () => crewsGet(members, members.length))
        .on('runs.get', (input) => ok(runView((input as { run_id: string }).run_id, A1, undefined)))
        .on('agents.get', agentOf('Writer')),
    );
    await w.mountIt();
    expect(w.target.querySelectorAll('.members li')).toHaveLength(1);
    members = [M1, M2];
    await w.send({ kind: 'crew_round_changed', crew_run_id: CREW, round: 2, state: 'running' });
    expect(w.transport.sentOf('crews.get')).toHaveLength(2);
    expect(w.target.querySelectorAll('.members li')).toHaveLength(2);
  });

  it('Error — a refused crews.get draws the error line below the state line', async () => {
    const w = await draw({ kind: 'plan_progress', subject: { kind: 'crew_run', crew_run_id: CREW } }, (t) =>
      t.on('crews.get', err('CREW_NOT_FOUND', 'That crew run is not known.', { action: 'try_again' })),
    );
    await w.mountIt();
    expect(w.target.querySelectorAll('.members li')).toHaveLength(0);
    expect(w.target.textContent).toContain('That crew run is not known.');
  });
});
