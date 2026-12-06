// @vitest-environment happy-dom
// The agent layout follows the work (ScreensModule.md SM-WL-1 to SM-WL-3; Approved by the user 2026-12-05).
// SM-WL-4 (Focus on this screen) is in focus-screen.test.ts.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import App from '../src/App.svelte';
import { startApp } from '../src/lib/app/bootstrap';
import AgentRuns from '../src/lib/shell/AgentRuns.svelte';
import { AgentLayoutModel, runHasEnded } from '../src/lib/shell/agent-layout.svelte';
import '../src/lib/shell/load-registrations';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import type { HomeRow } from '../src/lib/service-api/types.gen';
import { KEYS, ViewPrefs, type StorageLike } from '../src/lib/store/view-prefs';
import { FakeTransport, ok, settle } from './support/fake-backend';
import { uid } from './support/ids';

let drawn: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const d of drawn) void unmount(d);
  drawn = [];
  document.body.innerHTML = '';
});

const store = (): { data: Map<string, string>; storage: StorageLike } => {
  const data = new Map<string, string>();
  return { data, storage: { getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v) } };
};
const flush = async (): Promise<void> => {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
};

async function window_(storage: StorageLike, setup: (t: FakeTransport) => void = () => undefined) {
  Object.defineProperty(window, 'innerWidth', { value: 1400, configurable: true });
  const transport = new FakeTransport();
  transport.on('setup.update_offer', ok({ offer: null })).on('setup.whats_new', ok({ whats_new: null }));
  setup(transport);
  const app = await startApp(transport, { document: null, storage });
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn.push(mount(App, { target, props: { app } }));
  await flush();
  return { app, target };
}
const conversationWidth = (target: HTMLElement): string => target.querySelector<HTMLElement>('.shell')!.style.getPropertyValue('--conversation-width');
const share = (n: number): string => `calc((100% - var(--rail-width)) * ${n / 100})`;
const scopeOf = (app: Awaited<ReturnType<typeof startApp>>): string => ScreenAreaState.scope(app.shell.openBackend, app.shell.openWorkspace);

describe('SM-WL-1 — the split follows what is in front', () => {
  it('Happy path — a review turns the split over, and choosing a conversation tab turns it back', async () => {
    const { storage } = store();
    new ViewPrefs(storage).setAgentWork({ restore: { rail: false, conversation: false } });
    const { app, target } = await window_(storage);
    expect(conversationWidth(target)).toBe(share(60));
    app.screens.open(scopeOf(app), `changes-waiting:${uid('p1')}`);
    await flush();
    expect(conversationWidth(target)).toBe(share(40));
    target.querySelector<HTMLButtonElement>('.conversation-tabs [role="tab"]')!.click();
    await flush();
    expect(conversationWidth(target)).toBe(share(60));
  });

  it('Edge — a result that arrives later moves nothing', async () => {
    const { storage } = store();
    new ViewPrefs(storage).setAgentWork({ restore: { rail: false, conversation: false } });
    const { app, target } = await window_(storage);
    app.screens.open(scopeOf(app), `changes-waiting:${uid('p1')}`, { inFront: false });
    await flush();
    expect(conversationWidth(target)).toBe(share(60));
  });

  it('Happy path — the run screen of a run that has ended is a review; a running one is not', async () => {
    const runs = new Map([
      [uid('ended'), 'completed'],
      [uid('live'), 'running'],
    ]);
    const { storage } = store();
    new ViewPrefs(storage).setAgentWork({ restore: { rail: false, conversation: false } });
    const { app, target } = await window_(storage, (t) =>
      t.on('runs.get', (input) => ok({ run: { state: runs.get((input as { run_id: string }).run_id) } })),
    );
    app.screens.open(scopeOf(app), `run:${uid('live')}`);
    await flush();
    expect(conversationWidth(target)).toBe(share(60));
    app.screens.open(scopeOf(app), `run:${uid('ended')}`);
    await flush();
    expect(conversationWidth(target)).toBe(share(40));
  });

  it('Edge — outside the agent layout a review changes nothing', async () => {
    const { storage } = store();
    const { app, target } = await window_(storage);
    app.screens.open(scopeOf(app), `changes-waiting:${uid('p1')}`);
    await flush();
    expect(conversationWidth(target)).not.toContain('var(--rail-width)');
  });

  it('runHasEnded — queued, running and paused are live; every other state has ended', () => {
    for (const s of ['queued', 'running', 'paused']) expect(runHasEnded(s)).toBe(false);
    for (const s of ['completed', 'failed', 'interrupted', 'stopped']) expect(runHasEnded(s)).toBe(true);
  });
});

describe('SM-WL-2 — the person drags the split', () => {
  it('Happy path — dragging is kept per state', async () => {
    const { storage, data } = store();
    const model = new AgentLayoutModel(new ViewPrefs(storage));
    await model.broughtToFront(`changes-waiting:${uid('p1')}`, async () => false);
    expect(model.state).toBe('reviewing');
    model.dragTo(700, 0, 1000);
    expect(model.share).toBe(30);
    const again = new AgentLayoutModel(new ViewPrefs(storage));
    expect(again.split).toEqual({ talking: 60, reviewing: 30 });
    expect(JSON.parse(data.get(KEYS.agentWorkSplit)!)).toEqual({ talking: 60, reviewing: 30 });
  });

  it('Edge — the split\'s limits: End gives the conversation 75% and no more; Home 30%; Enter the default', async () => {
    const { storage } = store();
    new ViewPrefs(storage).setAgentWork({ restore: { rail: false, conversation: false } });
    const { target } = await window_(storage);
    const separator = target.querySelector<HTMLElement>('.separator-conversation')!;
    expect(separator.tabIndex).toBe(0);
    expect(separator.getAttribute('aria-valuemin')).toBe('30');
    expect(separator.getAttribute('aria-valuemax')).toBe('75');
    separator.dispatchEvent(new KeyboardEvent('keydown', { key: 'End', bubbles: true }));
    await flush();
    expect(conversationWidth(target)).toBe(share(75));
    separator.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
    await flush();
    expect(conversationWidth(target)).toBe(share(75));
    separator.dispatchEvent(new KeyboardEvent('keydown', { key: 'Home', bubbles: true }));
    await flush();
    expect(conversationWidth(target)).toBe(share(30));
    separator.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    await flush();
    expect(conversationWidth(target)).toBe(share(60));
  });

  it('Error path — a stored split that does not parse, or is out of range, reads within the limits', () => {
    const { storage, data } = store();
    data.set(KEYS.agentWorkSplit, '"nonsense"');
    expect(new ViewPrefs(storage).agentWorkSplit()).toEqual({ talking: 60, reviewing: 40 });
    data.set(KEYS.agentWorkSplit, JSON.stringify({ talking: 90, reviewing: 5 }));
    expect(new ViewPrefs(storage).agentWorkSplit()).toEqual({ talking: 75, reviewing: 30 });
  });

  it('Edge — the conversation\'s own width is never changed by the split', async () => {
    const { storage } = store();
    new ViewPrefs(storage).setConversationWidth(500);
    const model = new AgentLayoutModel(new ViewPrefs(storage));
    model.key('End');
    expect(new ViewPrefs(storage).conversationWidth()).toBe(500);
  });
});

describe('SM-WL-3 — agent runs at the top of the conversation', () => {
  const WS = uid('ws');
  const row = (line: string, run: string): HomeRow => ({
    at: '2026-12-06T10:00:00Z', is_new: false, line, opens: { kind: 'run', run_id: uid(run), workspace_id: WS }, run_again: false, workspace_id: WS, workspace_name: 'Q3',
  });
  async function runs(running: HomeRow[], extra: { hasCode?: boolean; agentLayout?: boolean; workspaceName?: string } = {}, sent: unknown[] = []) {
    const { storage } = store();
    const { app } = await window_(storage, (t) => {
      t.on('home.view', ok({ new_count: 0, waiting: [], running, since_last_looked: [] }));
      t.on('ordin.send_message', (params: unknown) => {
        sent.push(params);
        return ok({ accepted: true });
      });
    });
    const target = document.createElement('div');
    document.body.appendChild(target);
    drawn.push(mount(AgentRuns, { target, props: { app, backend: app.local, workspaceId: WS, ...extra } }));
    await flush();
    return target;
  }

  it('Happy path — two tasks run: two lines under "Agent work in this workspace", each with Open', async () => {
    const target = await runs([row('Comparing the Q3 rates', 'r1'), row('Drafting the brief', 'r2')]);
    const list = target.querySelector('ul[aria-label="Agent work in this workspace"]')!;
    expect(list).not.toBeNull();
    const lines = [...list.querySelectorAll('li')];
    expect(lines.map((l) => l.querySelector('.line')!.textContent)).toEqual(['Comparing the Q3 rates', 'Drafting the brief']);
    for (const l of lines) expect(l.querySelector('button')!.getAttribute('aria-label')).toBe('Open');
  });

  it('Edge — nothing running: no agent work lines are drawn', async () => {
    const target = await runs([]);
    expect(target.querySelector('ul')).toBeNull();
  });
});

describe('SM-RST — the run strip in a workspace with code', () => {
  const WS = uid('ws');
  const row = (line: string): HomeRow => ({
    at: '2026-12-07T10:00:00Z', is_new: false, line, opens: { kind: 'run', run_id: uid('run'), workspace_id: WS }, run_again: false, workspace_id: WS, workspace_name: 'Code-test',
  });
  async function strip(running: HomeRow[], agentLayout: boolean, sent: unknown[] = []) {
    const { storage } = store();
    const { app } = await window_(storage, (t) => {
      t.on('home.view', ok({ new_count: 0, waiting: [], running, since_last_looked: [] }));
      t.on('ordin.send_message', (params: unknown) => {
        sent.push(params);
        return ok({ accepted: true });
      });
    });
    const target = document.createElement('div');
    document.body.appendChild(target);
    drawn.push(mount(AgentRuns, { target, props: { app, backend: app.local, workspaceId: WS, workspaceName: 'Code-test', hasCode: true, agentLayout } }));
    await flush();
    return target;
  }

  it('Happy path — nothing running, the strip still shows, folded, with icon buttons (SM-RST-1, SM-RST-2, SM-RST-4)', async () => {
    const target = await strip([], false);
    const head = target.querySelector('[data-testid="run-strip"]')!;
    expect(head).not.toBeNull();
    expect(head.textContent).toContain('Agent work');
    const toggle = target.querySelector<HTMLButtonElement>('[data-testid="agent-runs-toggle"]')!;
    expect(toggle.getAttribute('aria-label')).toBe('Show the agent work');
    expect(toggle.textContent!.trim()).toBe('');
    expect(target.querySelector('[data-testid="new-coding-task"]')!.getAttribute('aria-label')).toBe('New coding task…');
    expect(target.textContent).not.toContain('No coding tasks running.');
    toggle.click();
    await flush();
    expect(target.textContent).toContain('No coding tasks running.');
    expect(toggle.getAttribute('aria-label')).toBe('Hide the agent work');
  });

  it('Happy path — in the agent layout the lines show, named for the workspace, with no fold button (SM-RST-3)', async () => {
    const target = await strip([row('Fix login')], true);
    expect(target.querySelector('[data-testid="agent-runs-toggle"]')).toBeNull();
    // Fluent isolates the name with U+2068/U+2069, so the accessible name is read without them.
    expect(target.querySelector('ul')!.getAttribute('aria-label')!.replace(/[\u2068\u2069]/g, '')).toBe('Agent work in Code-test');
  });

  it('Happy path — a coding task started from the strip asks Ordin in words (SM-RST-5)', async () => {
    const sent: unknown[] = [];
    const target = await strip([], true, sent);
    target.querySelector<HTMLButtonElement>('[data-testid="new-coding-task"]')!.click();
    await flush();
    const area = document.querySelector<HTMLTextAreaElement>('[role="dialog"] textarea')!;
    const start = document.querySelector<HTMLButtonElement>('[role="dialog"] button[aria-label="Start"]')!;
    expect(start.disabled).toBe(true);
    area.value = '  Add *.log to .gitignore ';
    area.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    start.click();
    await flush();
    expect(sent).toEqual([expect.objectContaining({ workspace_id: WS, text: 'Add *.log to .gitignore' })]);
    expect(document.querySelector('[role="dialog"]')).toBeNull();
  });
});
