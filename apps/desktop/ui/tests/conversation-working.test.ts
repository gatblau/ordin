// @vitest-environment happy-dom
// The working line (SM-WK-1), following the newest item (SM-SCR-1) and no way to close an item (SM-CL-1).
// Mounted, so the store's events, the seconds and the scrolling run.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import ConversationPanel from '../src/lib/shell/ConversationPanel.svelte';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { err, event, LOCAL, ok, settle, type FakeTransport } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
  vi.useRealTimers();
});

const WS = uid('ws');
const text = (el: Element | null): string => (el?.textContent ?? '').replace(/[⁨⁩]/g, '').trim();
const message = (body: string) => ({ kind: 'message', text: body, attachments: [] }) as never;
const SINCE = '2026-01-10T10:43:50.000Z';

async function draw(): Promise<{ target: HTMLElement; app: AppContext; transport: FakeTransport; seq: () => number }> {
  const { app, transport } = await appWith((t) =>
    t.on('ordin.list_conversations', ok({ items: [], next_cursor: null })).on('ordin.send_message', ok({ accepted: true, position_in_queue: 0 })),
  );
  app.shell.openWorkspaceTab(LOCAL, WS);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(ConversationPanel as never, { target, props: {} as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await settle(30);
  let n = 0;
  return { target, app, transport, seq: () => ++n };
}

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

const line = (target: HTMLElement): Element | null => target.querySelector('[role=status].working-line');

/** Gives the scrolling list a size: `height` of content in a 300 px box, scrolled by the person to `top`. */
function size(el: HTMLElement, height: number, top: number): void {
  grow(el, height);
  Object.defineProperty(el, 'clientHeight', { configurable: true, get: () => 300 });
  el.scrollTop = top;
  el.dispatchEvent(new Event('scroll'));
}

/** The content grows to `height` with no scrolling by the person (no scroll event). */
function grow(el: HTMLElement, height: number): void {
  Object.defineProperty(el, 'scrollHeight', { configurable: true, get: () => height });
}

describe('The working line (SM-WK-1)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WK-1
  it('Happy path — the working line comes and goes', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] });
    vi.setSystemTime(new Date(SINCE));
    const { target, transport, seq } = await draw();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    expect(text(line(target))).toBe('Ordin is working…');
    expect(line(target)?.getAttribute('aria-live')).toBe('polite');
    vi.advanceTimersByTime(12_000);
    flushSync();
    expect(text(line(target))).toBe('Ordin is working… 12 s');
    // Ordin's reply ends it.
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('reply'), block: message('Done.'), author: 'ordin' } as never));
    await flush();
    expect(line(target)).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-WK-1
  it('Edge case — the working line names what Ordin is doing; idle removes it', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] });
    vi.setSystemTime(new Date(Date.parse(SINCE) + 3_000));
    const { target, transport, seq } = await draw();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', doing: 'searching the library', since: SINCE } as never));
    await flush();
    expect(text(line(target))).toBe('Ordin is searching the library… 3 s');
    // The person's own message does not end it.
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('mine'), block: message('More?'), author: 'person' } as never));
    await flush();
    expect(line(target)).not.toBeNull();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'idle', since: SINCE } as never));
    await flush();
    expect(line(target)).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-WK-1
  // spec: ordin-desktop/components/ScreensModule#SM-WK-3
  it('Happy path — what Ordin is doing now shows under the working line and goes with it', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] });
    vi.setSystemTime(new Date(Date.parse(SINCE) + 3_000));
    const { target, transport, seq } = await draw();
    const now = () => target.querySelector('.working-now');
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    expect(now()).toBeNull();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', now: 'Reading neuralx-miniso.pptx…', since: SINCE } as never));
    await flush();
    expect(text(line(target))).toBe('Ordin is working…');
    expect(text(now())).toBe('Doing: Reading neuralx-miniso.pptx…');
    expect(now()?.getAttribute('aria-live')).toBeNull();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'idle', since: SINCE } as never));
    await flush();
    expect(now()).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-WK-4
  it('Happy path — a sign-in wait replaces the working line, stops the seconds and offers Sign in', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval', 'Date'] });
    vi.setSystemTime(new Date(Date.parse(SINCE) + 30_000));
    const { target, transport, seq } = await draw();
    transport.on('setup.sign_in_harness', ok({ harness: 'claude_code', id: 'h1', last_checked_at: SINCE, location: '/usr/local/bin/claude', signed_in: true, state: 'ready', tested: true, version: '2.1.323' } as never));
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', now: 'Reading a knowledge page…', since: SINCE } as never));
    await flush();
    expect(text(line(target))).toBe('Ordin is working… 30 s');
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', waiting: 'sign_in', harness: 'claude_code', since: SINCE } as never));
    await flush();
    expect(text(line(target))).toBe('Waiting for you to sign in to Claude Code');
    vi.advanceTimersByTime(5_000);
    await flush();
    expect(text(line(target))).toBe('Waiting for you to sign in to Claude Code');
    const signIn = [...target.querySelectorAll('button')].find((b) => text(b) === 'Sign in') as HTMLButtonElement;
    expect(signIn).toBeDefined();
    signIn.click();
    await flush();
    expect(transport.sentOf('setup.sign_in_harness').map((e) => e.input)).toEqual([{ harness: 'claude_code' }]);
    // Going on: the working line comes back by itself, with its seconds.
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    expect(text(line(target))).toMatch(/^Ordin is working… \d+ s$/);
    expect([...target.querySelectorAll('button')].some((b) => text(b) === 'Sign in')).toBe(false);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-WK-4
  it('Edge case — an approval wait and a Slack decision say so, with no button', async () => {
    const { target, transport, seq } = await draw();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', waiting: 'approval', since: SINCE } as never));
    await flush();
    expect(text(line(target))).toBe('Waiting for your approval in Needs you');
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', waiting: 'decision_elsewhere', since: SINCE } as never));
    await flush();
    expect(text(line(target))).toBe('Waiting for the decision in Slack');
    expect([...target.querySelectorAll('button')].some((b) => text(b) === 'Sign in')).toBe(false);
  });

  it('Edge case — another workspace working draws nothing here', async () => {
    const { target, transport, seq } = await draw();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: uid('other'), state: 'working', since: SINCE } as never));
    await flush();
    expect(line(target)).toBeNull();
  });
});

describe('The conversation follows the newest item (SM-SCR-1)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-SCR-1
  it('Happy path — sending scrolls to the newest item', async () => {
    const { target, transport, seq } = await draw();
    const scroller = target.querySelector('.conversation-scroll') as HTMLElement;
    size(scroller, 1000, 0); // scrolled to the top
    const box = target.querySelector('textarea') as HTMLTextAreaElement;
    box.value = 'Summarise the strategy';
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    const sendButton = [...target.querySelectorAll('button')].find((b) => text(b) === 'Send') as HTMLButtonElement;
    sendButton.click();
    await flush();
    expect(transport.sentOf('ordin.send_message')).toHaveLength(1);
    expect(scroller.scrollTop).toBe(1000);
    // The person's message arrives at the end and stays in view.
    grow(scroller, 1100);
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('mine'), block: message('Summarise the strategy'), author: 'person' } as never));
    await flush();
    expect(scroller.scrollTop).toBe(1100);
    expect(target.querySelector('.jump-newest')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-SCR-1
  it('Edge case — reading earlier items is not interrupted', async () => {
    const { target, transport, seq } = await draw();
    const scroller = target.querySelector('.conversation-scroll') as HTMLElement;
    size(scroller, 1000, 100); // scrolled up to read
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('reply'), block: message('Here it is.'), author: 'ordin' } as never));
    await flush();
    expect(scroller.scrollTop).toBe(100);
    const jump = target.querySelector('.jump-newest') as HTMLButtonElement;
    expect(text(jump)).toBe('New messages ↓');
    jump.click();
    await flush();
    expect(scroller.scrollTop).toBe(1000);
    expect(target.querySelector('.jump-newest')).toBeNull();
  });
});

describe('Items cannot be closed (SM-CL-1)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-CL-1
  it('Happy path — a card carries no close icon, and nothing offers Show again or Show closed items', async () => {
    const { target, app } = await draw();
    const table = { kind: 'table', title: 'Suppliers', columns: [], rows: [] } as never;
    app.local.conversation.set(WS, [
      { block_id: 'm', workspace_id: WS, block: message('Done.'), seq: 1, at: 'x', waiting: false },
      { block_id: 't', workspace_id: WS, block: table, seq: 2, at: 'x', waiting: false },
    ]);
    await flush();
    expect(target.querySelectorAll('button.item-close')).toHaveLength(0);
    expect(target.textContent).not.toContain('Show again');
    expect(target.textContent).not.toContain('Show closed items');
    expect(target.textContent).toContain('Done.');
  });
});

describe('Clear leaves the panel empty (SM-CF-1)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-CF-1
  it('Happy path — confirming Clear sends start_fresh and the old messages are no longer drawn', async () => {
    const { target, app, transport, seq } = await draw();
    transport.on('ordin.start_fresh', ok({ conversation_id: uid('fresh') }));
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('old'), block: message('An old answer.'), author: 'ordin' } as never));
    await flush();
    expect(text(target)).toContain('An old answer.');
    const press = (label: string, within: ParentNode): void => {
      // Clear above the conversation is an icon button named by its label; Clear in the dialog has words.
      const button = [...within.querySelectorAll('button')].find((b) => text(b) === label || b.getAttribute('aria-label') === label);
      expect(button, `a button named ${label}`).toBeDefined();
      button?.click();
    };
    press('Clear', target);
    await flush();
    // SM-NKP-1: the dialog asks with Clear and Cancel only.
    const dialog = document.body.querySelector('[role=dialog], dialog') ?? document.body;
    expect([...dialog.querySelectorAll('button')].map((b) => text(b)).sort()).toEqual(['Cancel', 'Clear']);
    expect(text(dialog)).toContain('Summarise instead keeps this conversation going.');
    expect(text(dialog)).not.toContain('key points');
    press('Clear', dialog);
    await flush();
    expect(transport.commandsSent()).toContain('ordin.start_fresh');
    expect(transport.commandsSent()).not.toContain('ordin.prepare_start_fresh');
    expect(text(target)).not.toContain('An old answer.');
    expect(app.local.conversation.get(WS) ?? []).toHaveLength(0);
  });

  it('Error path — a refused Clear keeps the messages and shows the error', async () => {
    const { target, transport, seq } = await draw();
    transport.on('ordin.start_fresh', err('OH_CREW_RUNNING', 'A crew is running.'));
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('keep'), block: message('Keep me.'), author: 'ordin' } as never));
    await flush();
    const press = (label: string, within: ParentNode): void => [...within.querySelectorAll('button')].find((b) => text(b) === label || b.getAttribute('aria-label') === label)?.click();
    press('Clear', target);
    await flush();
    press('Clear', document.body.querySelector('[role=dialog], dialog') ?? document.body);
    await flush();
    expect(text(target)).toContain('Keep me.');
    expect(text(target)).toContain('A crew is running.');
  });
});

describe('Clear also empties the message box (SM-CF-2)', () => {
  const clearButton = (target: HTMLElement): HTMLButtonElement => target.querySelector('button[aria-label="Clear"]') as HTMLButtonElement;
  const boxOf = (target: HTMLElement): HTMLTextAreaElement => target.querySelector('textarea') as HTMLTextAreaElement;
  const dialog = (): Element | null => document.body.querySelector('[role=dialog], dialog');
  const confirm = async (): Promise<void> => {
    [...(dialog()?.querySelectorAll('button') ?? [])].find((b) => text(b) === 'Clear')?.click();
    await flush();
  };
  const type = async (target: HTMLElement, value: string): Promise<void> => {
    boxOf(target).value = value;
    boxOf(target).dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
  };

  // spec: ordin-desktop/components/ScreensModule#SM-CF-2
  it('Happy path — with messages, the conversation and the typed text both go', async () => {
    const { target, transport, seq } = await draw();
    transport.on('ordin.start_fresh', ok({ conversation_id: uid('fresh') }));
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('old'), block: message('An old answer.'), author: 'ordin' } as never));
    await type(target, 'Not sent yet');
    clearButton(target).click();
    await flush();
    expect(text(dialog())).toContain('What you typed in the message box is removed.');
    await confirm();
    expect(transport.commandsSent()).toContain('ordin.start_fresh');
    expect(boxOf(target).value).toBe('');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CF-2
  it('Edge case — with no messages, only the box is emptied and no conversation starts', async () => {
    const { target, transport } = await draw();
    await flush();
    await type(target, 'Not sent yet');
    clearButton(target).click();
    await flush();
    expect(text(dialog())).toContain('Clear what you typed?');
    await confirm();
    expect(boxOf(target).value).toBe('');
    expect(transport.commandsSent()).not.toContain('ordin.start_fresh');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CF-2
  it('Edge case — with nothing to clear, Clear is off', async () => {
    const { target } = await draw();
    await flush();
    expect(clearButton(target).disabled).toBe(true);
    await type(target, 'x');
    expect(clearButton(target).disabled).toBe(false);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CF-2
  it('Error path — a refused Clear keeps the typed text', async () => {
    const { target, transport, seq } = await draw();
    transport.on('ordin.start_fresh', err('OH_CREW_RUNNING', 'A crew is running.'));
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('keep'), block: message('Keep me.'), author: 'ordin' } as never));
    await type(target, 'Not sent yet');
    clearButton(target).click();
    await flush();
    await confirm();
    expect(boxOf(target).value).toBe('Not sent yet');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CF-2
  it('Error path — a conversation that could not be read can still be cleared', async () => {
    const { target, app, transport } = await draw();
    transport.on('ordin.start_fresh', ok({ conversation_id: uid('fresh') }));
    app.local.conversation.delete(WS);
    await flush();
    clearButton(target).click();
    await flush();
    await confirm();
    expect(transport.commandsSent()).toContain('ordin.start_fresh');
  });
});

// Only a reported failure is a failed turn, with Try again in the conversation (ScreensModule.md, amendment
// 2026-02-28, SM-RF-4, SM-RF-5; SM-RF-2 keeps the Diagnostics record).
describe('A failed turn (SM-RF-4, SM-RF-5)', () => {
  async function sendText(target: HTMLElement, body: string): Promise<void> {
    const box = target.querySelector('textarea') as HTMLTextAreaElement;
    box.value = body;
    box.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    const sendButton = [...target.querySelectorAll('button')].find((b) => text(b) === 'Send') as HTMLButtonElement;
    sendButton.click();
    await flush();
  }
  const tryAgain = (target: HTMLElement) => target.querySelector<HTMLButtonElement>('.conv-try-again');
  const turnFailures = (app: AppContext) => app.diagnostics.entries.filter((e) => e.code === 'UI_TURN_FAILED');
  const NO_ANSWER = "I didn't get an answer back this time. Please send your message again.";

  // spec: ordin-desktop/components/ScreensModule#SM-RF-4
  it('Happy path — an offer mid-turn and no failure word draws no failure', async () => {
    const { target, app, transport, seq } = await draw();
    await sendText(target, 'Draft a workflow');
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('offer'), block: { kind: 'result', of: 'offer', offer: 'save_as_workflow', run_id: null }, author: 'ordin' } as never));
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'idle', since: SINCE } as never));
    await flush();
    expect(text(target)).not.toContain("couldn't get an answer");
    expect(tryAgain(target)).toBeNull();
    expect(turnFailures(app)).toEqual([]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RF-4
  it('Edge case — a turn that ends with no reply and no failure word draws nothing', async () => {
    const { target, app, transport, seq } = await draw();
    await sendText(target, 'who are you?');
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'idle', since: SINCE } as never));
    await flush();
    expect(line(target)).toBeNull();
    expect(tryAgain(target)).toBeNull();
    expect(turnFailures(app)).toEqual([]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RF-5
  // spec: ordin-desktop/components/ScreensModule#SM-RF-2
  it('Error path — the turn timed out: the host message with Try again, the cause in Diagnostics', async () => {
    const { target, app, transport, seq } = await draw();
    await sendText(target, 'who are you?');
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'idle', since: SINCE, failure: 'timeout' } as never));
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('no-answer'), block: message(NO_ANSWER), author: 'ordin' } as never));
    await flush();
    expect(text(target)).toContain(NO_ANSWER);
    expect(text(target)).not.toContain("couldn't get an answer");
    expect(target.querySelector('.error-line')).toBeNull();
    expect(text(tryAgain(target))).toBe('Try again');
    expect(turnFailures(app)).toEqual([expect.objectContaining({ code: 'UI_TURN_FAILED', detail: 'timeout', backend: LOCAL })]);
    tryAgain(target)?.click();
    await flush();
    expect(transport.sentOf('ordin.send_message').map((c) => (c.input as { text: string }).text)).toEqual(['who are you?', 'who are you?']);
    expect(tryAgain(target)).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RF-5
  it('Edge case — Try again goes when Ordin works again', async () => {
    const { target, transport, seq } = await draw();
    await sendText(target, 'who are you?');
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'idle', since: SINCE, failure: 'lost' } as never));
    await flush();
    expect(tryAgain(target)).not.toBeNull();
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    expect(tryAgain(target)).toBeNull();
  });
});

describe("The person's message shows the moment it is sent (SM-CV-5)", () => {
  const pending = (target: HTMLElement): string[] =>
    [...target.querySelectorAll('[data-testid=conv-pending-message] .bubble p')].map((p) => text(p));
  const bubbles = (target: HTMLElement): string[] => [...target.querySelectorAll('li.you .bubble p')].map((p) => text(p));

  async function sendText(target: HTMLElement, body: string): Promise<void> {
    const box = target.querySelector('textarea') as HTMLTextAreaElement;
    box.value = body;
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    ([...target.querySelectorAll('button')].find((b) => text(b) === 'Send') as HTMLButtonElement).click();
    await flush();
  }

  // spec: ordin-desktop/components/ScreensModule#SM-CV-5
  it('Happy path — the message shows at once and once only when recorded', async () => {
    const { target, transport, seq } = await draw();
    await sendText(target, 'Where were we?');
    expect(pending(target)).toEqual(['Where were we?']);
    transport.emit(event(LOCAL, seq(), { kind: 'ordin_turn_changed', workspace_id: WS, state: 'working', since: SINCE } as never));
    await flush();
    // Above the working line.
    const bubble = target.querySelector('[data-testid=conv-pending-message]') as Element;
    expect(bubble.compareDocumentPosition(line(target) as Element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('mine'), block: message('Where were we?'), author: 'person' } as never));
    await flush();
    expect(pending(target)).toEqual([]);
    expect(bubbles(target)).toEqual(['Where were we?']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CV-5
  it('Edge case — two quick messages both show, in order', async () => {
    const { target, transport, seq } = await draw();
    await sendText(target, 'First');
    await sendText(target, 'Second');
    expect(pending(target)).toEqual(['First', 'Second']);
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('mine-1'), block: message('First'), author: 'person' } as never));
    await flush();
    expect(pending(target)).toEqual(['Second']);
    expect(bubbles(target)).toEqual(['First', 'Second']);
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('mine-2'), block: message('Second'), author: 'person' } as never));
    await flush();
    expect(pending(target)).toEqual([]);
    expect(bubbles(target)).toEqual(['First', 'Second']);
  });

  // Ordin usually records the message before it answers the send; the text then showed twice.
  // spec: ordin-desktop/components/ScreensModule#SM-CV-5
  it('Edge case — a message recorded before the send is answered shows once', async () => {
    const { target, transport, seq } = await draw();
    let n = 0;
    for (const [i, body] of ['First', 'Second'].entries()) {
      transport.on('ordin.send_message', () => {
        transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid(`mine-${++n}`), block: message(body), author: 'person' } as never));
        return ok({ accepted: true, position_in_queue: 0 });
      });
      await sendText(target, body);
      expect(pending(target)).toEqual([]);
      expect(bubbles(target)).toEqual(['First', 'Second'].slice(0, i + 1));
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CV-5
  it('Edge case — the first of two is recorded while the second is being sent', async () => {
    const { target, transport, seq } = await draw();
    await sendText(target, 'First');
    transport.on('ordin.send_message', () => {
      transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('mine-1'), block: message('First'), author: 'person' } as never));
      return ok({ accepted: true, position_in_queue: 0 });
    });
    await sendText(target, 'Second');
    expect(pending(target)).toEqual(['Second']);
    expect(bubbles(target)).toEqual(['First', 'Second']);
    transport.emit(event(LOCAL, seq(), { kind: 'block_shown', workspace_id: WS, block_id: uid('mine-2'), block: message('Second'), author: 'person' } as never));
    await flush();
    expect(bubbles(target)).toEqual(['First', 'Second']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CV-5
  it('Error case — a refused send shows nothing', async () => {
    const { target, transport } = await draw();
    transport.on('ordin.send_message', ok({ accepted: false, position_in_queue: 0 } as never));
    await sendText(target, 'Hello');
    expect(pending(target)).toEqual([]);
    transport.on('ordin.send_message', err('internal', 'Something went wrong'));
    await sendText(target, 'Hello again');
    expect(pending(target)).toEqual([]);
  });
});
