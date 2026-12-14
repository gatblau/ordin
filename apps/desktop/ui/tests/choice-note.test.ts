// @vitest-environment happy-dom
// The choice note and Choose differently (ScreensModule.md SM-AU-5, SM-AU-6, SM-AU-8, SM-AU-9): a decision
// Ordin made is a note in the conversation, never in *Needs you*; Choose differently sends
// `crews.choose_differently` and says how the choice reached the member; a re-sent block replaces the
// drawn one in place.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import BlockBody from '../src/lib/blocks/BlockBody.svelte';
import { placementOf } from '../src/lib/blocks/types';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { err, event, hello, LOCAL, ok, R1_GROUPS, settle, type FakeTransport } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = uid('ws');
const CREW = uid('crew');
const DECISION = uid('decision');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const choice = (can_change = true) => ({
  kind: 'choice' as const,
  can_change,
  chosen: 'Kestrel',
  crew_run_id: CREW,
  decision_id: DECISION,
  deciding_principle: 'Cost first',
  member_name: 'Analyst',
  question: 'Which supplier should the report compare first?',
  reason: 'Kestrel has the lowest rate this quarter.',
  rejected: ['Acme', 'Northwind'],
  rejected_options: [1, 3],
});

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

async function note(setup: (t: FakeTransport) => FakeTransport = (t) => t, block = choice()) {
  const { app, transport } = await appWith((t) => setup(t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS, 'crews'])))));
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(BlockBody as never, { target, props: { backend: app.local, workspaceId: WS, blockId: 'c1', block } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  transport.sent.length = 0;
  return { app: app as AppContext, transport, target };
}

const button = (label: string): HTMLButtonElement => [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === label) as HTMLButtonElement;

describe('The choice note (SM-AU-5, SM-AU-9)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-5
  it('Happy path — the note says what Ordin chose, for whom, the question, why and what was not chosen', async () => {
    const { target } = await note();
    const n = target.querySelector('[role=note]') as HTMLElement;
    expect(n.getAttribute('aria-label')).toBe('Decision Ordin made');
    const words = clean(n.textContent);
    expect(words).toContain('Ordin chose Kestrel for Analyst');
    expect(words).toContain('Question: Which supplier should the report compare first?');
    expect(words).toContain('Because: Cost first');
    expect(words).toContain('Kestrel has the lowest rate this quarter.');
    expect(words).toContain('Not chosen: Acme, Northwind');
    expect(button('Choose differently')).toBeDefined();
  });

  it('a choice is drawn in full in the conversation and never waits in Needs you', async () => {
    const { app } = await note();
    expect(placementOf(choice() as never)).toBe('full');
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'block_shown', workspace_id: WS, block_id: 'c1', block: choice() } as never));
    expect(app.local.conversation.get(WS)?.[0]?.waiting).toBe(false);
  });

  it('without a deciding principle there is no Because line', async () => {
    const { target } = await note((t) => t, { ...choice(), deciding_principle: null } as never);
    expect(clean(target.textContent)).not.toContain('Because:');
  });
});

describe('Choose differently (SM-AU-6)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-15
  it('Edge case — a note stored before the places sends the picked option as its words', async () => {
    const { rejected_options: _, ...older } = choice();
    const { transport } = await note((t) => t.on('crews.choose_differently', ok({ delivered: 'told' })), older as never);
    button('Choose differently').click();
    await flush();
    button('Northwind').click();
    await flush();
    expect(transport.sentOf('crews.choose_differently').map((e) => (e.input as { choice: unknown }).choice)).toEqual([{ kind: 'other', text: 'Northwind' }]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AU-6
  it('Happy path — the menu offers each option not chosen and Something else…; picking one sends crews.choose_differently and says it was sent', async () => {
    const { transport, target } = await note((t) => t.on('crews.choose_differently', ok({ delivered: 'told' })));
    button('Choose differently').click();
    await flush();
    expect([...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent))).toEqual(['Acme', 'Northwind', 'Something else…']);
    button('Acme').click();
    await flush();
    const sent = transport.sentOf('crews.choose_differently').map((e) => e.input as { crew_run_id: string; decision_id: string; choice: unknown });
    expect(sent.length).toBe(1);
    expect(sent[0]?.crew_run_id).toBe(CREW);
    expect(sent[0]?.decision_id).toBe(DECISION);
    // SM-AU-15: the option's place among the decision's options, so the orchestrator can check it.
    expect(sent[0]?.choice).toEqual({ kind: 'option', option: 1 });
    expect(clean(target.textContent)).toContain('Sent to Analyst: Acme');
    expect(button('Choose differently')).toBeUndefined();
  });

  it('step_redone says the member is doing the step again', async () => {
    const { target } = await note((t) => t.on('crews.choose_differently', ok({ delivered: 'step_redone' })));
    button('Choose differently').click();
    await flush();
    button('Northwind').click();
    await flush();
    expect(clean(target.textContent)).toContain('Analyst is doing this step again with your choice');
    expect(button('Choose differently')).toBeUndefined();
  });

  it('Something else… sends the words typed, at most 500 characters', async () => {
    const { transport, target } = await note((t) => t.on('crews.choose_differently', ok({ delivered: 'told' })));
    button('Choose differently').click();
    await flush();
    button('Something else…').click();
    await flush();
    const box = target.querySelector('form.other input') as HTMLInputElement;
    expect(box.maxLength).toBe(500);
    box.value = 'Compare both, Kestrel first';
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    button('Send').click();
    await flush();
    expect(transport.sentOf('crews.choose_differently').map((e) => (e.input as { choice: unknown }).choice)).toEqual([{ kind: 'other', text: 'Compare both, Kestrel first' }]);
    expect(clean(target.textContent)).toContain('Sent to Analyst: Compare both, Kestrel first');
  });

  it('Error case — CREW_DECISION_CLOSED says the step has finished and removes the control', async () => {
    const { target } = await note((t) => t.on('crews.choose_differently', err('CREW_DECISION_CLOSED', 'closed')));
    button('Choose differently').click();
    await flush();
    button('Acme').click();
    await flush();
    expect(clean(target.textContent)).toContain("This step has finished, so the decision can't be changed.");
    expect(button('Choose differently')).toBeUndefined();
  });

  it('with can_change false there is no Choose differently', async () => {
    await note((t) => t, choice(false));
    expect(button('Choose differently')).toBeUndefined();
  });
});

describe('A re-sent block (SM-AU-8)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-8
  it('a repeated block_shown replaces the drawn block in place, keeping its place, for a choice, a question and a message', async () => {
    const { app } = await appWith((t) => t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS, 'crews']))));
    const s = app.local;
    let seq = s.lastSeq;
    const show = (id: string, block: unknown) => s.apply(event(LOCAL, ++seq, { kind: 'block_shown', workspace_id: WS, block_id: id, block } as never));
    await show('m1', { kind: 'message', text: 'Starting.' });
    await show('c1', choice(true));
    await show('q1', { kind: 'question', question: 'Which?', choices: ['A', 'B'], allow_other: false });
    s.markAnswered(WS, 'q1');
    await show('c1', choice(false));
    await show('q1', { kind: 'question', question: 'Which, again?', choices: ['A', 'B'], allow_other: false });
    await show('m1', { kind: 'message', text: 'Started.' });
    const list = s.conversation.get(WS) ?? [];
    expect(list.map((i) => i.block_id)).toEqual(['m1', 'c1', 'q1']);
    expect((list[1]?.block as { can_change: boolean }).can_change).toBe(false);
    expect((list[2]?.block as { question: string }).question).toBe('Which, again?');
    expect(list[2]?.waiting).toBe(false);
    expect((list[0]?.block as { text: string }).text).toBe('Started.');
  });

  it('Behavioural — the re-sent note is drawn without Choose differently', async () => {
    const { target } = await note((t) => t, choice(true));
    expect(button('Choose differently')).toBeDefined();
    if (drawn !== null) void unmount(drawn);
    drawn = null;
    target.remove();
    const again = await note((t) => t, choice(false));
    expect(button('Choose differently')).toBeUndefined();
    expect(clean(again.target.textContent)).toContain('Ordin chose Kestrel for Analyst');
  });
});
