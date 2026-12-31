// @vitest-environment happy-dom
// The Agent builder's interviews on its page (ScreensModule.md SM-AG-9, SM-AG-10; user decision 2026-12-16):
// listed only on the builder's page, latest first; one read in place; Save as file on this computer, where a
// cancelled dialog shows nothing.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { startApp } from '../src/lib/app/bootstrap';
import { i18n } from '../src/lib/i18n/fluent';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import { AGENT_BUILDER_IDENTIFIER, newerAddable, newestAddable, shortRunId } from '../src/lib/views/authoring/builder-run.svelte';
import Agents from '../src/lib/views/fixed/Agents.svelte';
import { latestFirst, latestOutcome, runsByInterview } from '../src/lib/views/fixed/agent-interviews.svelte';
import { err, FakeTransport, ok, R1_GROUPS, settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const WS = '0192f0a1-7c3e-7b2a-9d41-5e6f7a8b9c0d';
const AGENT = '0192f400-0000-7000-8000-0000000000a1';
const OLDER = '0193a0f1-1111-7222-8333-000000000001';
const NEWER = '0193a0f1-1111-7222-8333-000000000002';
const GROUPS = [...R1_GROUPS, 'authoring'];

let drawn: { target: HTMLElement; part: ReturnType<typeof mount> } | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn.part);
  drawn?.target.remove();
  drawn = null;
});

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

const words = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').trim();
const buttonNamed = (root: ParentNode, name: string): HTMLButtonElement | undefined =>
  Array.from(root.querySelectorAll('button')).find((b) => words(b.textContent) === name);
const buttonStarting = (root: ParentNode, start: string): HTMLButtonElement | undefined =>
  Array.from(root.querySelectorAll('button')).find((b) => words(b.textContent).startsWith(start));
const headings = (root: ParentNode, tag: string): string[] => Array.from(root.querySelectorAll(tag)).map((h) => words(h.textContent));

const summaries = [
  { id: OLDER, kind: 'role', title: 'Invoice checker', status: 'complete', updated_at: '2026-12-01T10:00:00Z' },
  { id: NEWER, kind: 'role', title: 'Supplier chaser', status: 'interviewing', updated_at: '2026-12-15T10:00:00Z' },
];
const view = {
  id: NEWER,
  kind: 'role',
  title: 'Supplier chaser',
  status: 'interviewing',
  sections: [
    { key: 'identity', state: 'complete', items: [{ evidence: 'identity.1', text: 'Chases late suppliers.' }, { evidence: 'identity.2', text: 'Old wording.', superseded_by: 'identity.1' }] },
    { key: 'hand_offs', state: 'missing', items: [] },
  ],
};
const runs = [{ id: '0193a0f1-1111-7222-8333-0000000000aa', description: NEWER, operation: 'build', status: 'drafting', round: 1, updated_at: '2026-12-15T11:00:00Z' }];

async function page(options: { identifier?: string; setup?: (tr: FakeTransport) => void } = {}): Promise<{ app: AppContext; target: HTMLElement; transport: FakeTransport }> {
  const transport = new FakeTransport({ localGroups: GROUPS });
  const agent = { instance: { id: AGENT, display_name: 'Agent builder' }, agent_identifier: options.identifier ?? AGENT_BUILDER_IDENTIFIER, tasks: [], uses: [], workspaces: [] };
  transport.on('agents.list', ok([agent]));
  transport.on('agents.get', ok(agent));
  transport.on('agents.made_of', ok({ display_name: 'Agent builder', what_it_does: 'Builds agents.' }));
  transport.on('authoring.descriptions', ok(summaries));
  transport.on('authoring.builder_runs', ok(runs));
  transport.on('authoring.description', ok(view));
  options.setup?.(transport);
  const data = new Map<string, string>();
  const storage = { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) };
  const app = await startApp(transport, { document: null, storage, i18n });
  const target = document.createElement('div');
  document.body.appendChild(target);
  const part = mount(Agents, { target, props: { backend: app.local, workspaceId: WS, instance: AGENT }, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  drawn = { target, part };
  await flush();
  return { app, target, transport };
}

async function openNewer(target: HTMLElement): Promise<void> {
  buttonStarting(target, 'Supplier chaser')?.click();
  await flush();
}

describe('SM-AG-9 — the Agent builder lists its interviews', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AG-9
  it('pure rules — latest first', () => {
    expect(latestFirst(summaries as never).map((s) => s.title)).toEqual(['Supplier chaser', 'Invoice checker']);
  });

  it("Happy path — the builder's page lists them latest first, with status in words and the latest run's outcome", async () => {
    const { target, transport } = await page();
    expect(headings(target, 'h3')).toContain('Interviews');
    expect(transport.sentOf('authoring.descriptions')[0]?.input).toBe(WS);
    const lines = Array.from(target.querySelectorAll('button.link[aria-expanded]')).map((b) => words(b.textContent));
    expect(lines).toHaveLength(2);
    expect(lines[0]).toContain('Supplier chaser · interviewing');
    expect(lines[1]).toContain('Invoice checker · complete');
    expect(words(target.textContent)).toContain('Latest run: Drafting');
    expect(words(target.textContent)).not.toContain('Build not finished');
  });

  it("Edge — another agent's page reads and draws no interviews", async () => {
    const { target, transport } = await page({ identifier: 'urn:ordin:default:workspaces:quote-checker' });
    expect(headings(target, 'h3')).not.toContain('Interviews');
    expect(transport.sentOf('authoring.descriptions')).toHaveLength(0);
  });

  it('Edge — none: "No interviews yet."', async () => {
    const { target } = await page({ setup: (tr) => tr.on('authoring.descriptions', ok([])) });
    expect(words(target.textContent)).toContain('No interviews yet.');
  });

  it('Happy path — choosing a line reads the interview and shows it in place; choosing again closes it', async () => {
    const { target, transport } = await page();
    await openNewer(target);
    expect(transport.sentOf('authoring.description')[0]?.input).toBe(NEWER);
    expect(headings(target, 'h4')).toEqual(['Identity', 'Hand-offs']);
    const text = words(target.textContent);
    expect(text).toContain('Chases late suppliers.');
    expect(text).not.toContain('Old wording.');
    expect(text).toContain('Nothing yet.');
    await openNewer(target);
    expect(headings(target, 'h4')).toEqual([]);
  });
});

describe('SM-AG-10 — Save as file', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AG-10
  it('Happy path — sends the workspace and the interview, then announces "Saved."', async () => {
    const { app, target, transport } = await page({ setup: (tr) => tr.on('authoring.save_description', ok({ saved_path: '/Users/sam/Supplier chaser — interview.md' })) });
    await openNewer(target);
    buttonNamed(target, 'Save as file')?.click();
    await flush();
    expect(transport.sentOf('authoring.save_description').map((e) => e.input)).toEqual([{ workspace_id: WS, description_id: NEWER }]);
    expect(words(app.shell.announcement)).toBe('Saved.');
  });

  it('Edge — a cancelled dialog shows nothing', async () => {
    const { app, target } = await page({ setup: (tr) => tr.on('authoring.save_description', err('DSK_DIALOG_CANCELLED', 'Saving was cancelled.')) });
    await openNewer(target);
    const before = words(target.textContent);
    buttonNamed(target, 'Save as file')?.click();
    await flush();
    expect(words(target.textContent)).toBe(before);
    expect(words(app.shell.announcement)).not.toBe('Saved.');
  });
});

const run = (id: string, description: string | null, operation: string, status: string, updated_at: string) => ({ id, description, operation, status, round: 1, updated_at });
const R = (n: number): string => `0193a0f1-1111-7222-8333-0000000001${String(n).padStart(2, '0')}`;

describe('SM-AB-15 — builder runs under their interview on the builder\'s page', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AB-15
  it('pure rules — grouped by interview, newest first; no interview goes to other; outcome from the latest', () => {
    const all = [run(R(1), NEWER, 'build', 'stopped', '2026-12-15T11:00:00Z'), run(R(2), NEWER, 'fix', 'passed', '2026-12-16T09:00:00Z'), run(R(3), null, 'review', 'passed', '2026-12-14T09:00:00Z')];
    const { byInterview, other } = runsByInterview(all as never);
    expect(byInterview.get(NEWER)?.map((r) => r.id)).toEqual([R(2), R(1)]);
    expect(other.map((r) => r.id)).toEqual([R(3)]);
    expect(latestOutcome(all[1] as never)).toEqual({ message: 'agent-page-interview-ready', status: null });
    expect(latestOutcome(all[0] as never)).toEqual({ message: 'agent-page-interview-latest', status: 'builder-run-status-stopped' });
    expect(latestOutcome(all[2] as never).message).toBe('agent-page-interview-latest');
  });

  it('Happy path — a passed fix reads "Ready to add", runs newest first, and Open opens the run in front', async () => {
    const list = [run(R(1), NEWER, 'build', 'stopped', '2026-12-15T11:00:00Z'), run(R(2), NEWER, 'fix', 'passed', '2026-12-16T09:00:00Z')];
    const { app, target } = await page({ setup: (tr) => tr.on('authoring.builder_runs', ok(list)) });
    expect(words(target.querySelector('[data-testid="interview-outcome"]')?.textContent)).toBe('Ready to add');
    const lines = Array.from(target.querySelectorAll('[data-testid="builder-run"]')).map((l) => words(l.textContent));
    expect(lines).toHaveLength(2);
    expect(lines[0]).toContain('Fix an agent · Passed');
    expect(lines[1]).toContain('Build an agent · Stopped');
    (target.querySelector('[data-testid="builder-run"] button') as HTMLButtonElement).click();
    await flush();
    expect(app.screens.front(ScreenAreaState.scope(app.local.id, WS))).toBe(`builder-run:${R(2)}`);
  });

  it('Edge — more than three runs show the latest three and "Show all 4", which shows them all', async () => {
    const list = [1, 2, 3, 4].map((n) => run(R(n), NEWER, 'build', 'stopped', `2026-12-1${n}T10:00:00Z`));
    const { target } = await page({ setup: (tr) => tr.on('authoring.builder_runs', ok(list)) });
    expect(target.querySelectorAll('[data-testid="builder-run"]')).toHaveLength(3);
    buttonNamed(target, 'Show all 4')?.click();
    await flush();
    expect(target.querySelectorAll('[data-testid="builder-run"]')).toHaveLength(4);
    buttonNamed(target, 'Show fewer')?.click();
    await flush();
    expect(target.querySelectorAll('[data-testid="builder-run"]')).toHaveLength(3);
  });

  it('Edge — a run with no interview is listed under "Other runs"; an interview with no run has no mark', async () => {
    const { target } = await page({ setup: (tr) => tr.on('authoring.builder_runs', ok([run(R(9), null, 'review', 'passed', '2026-12-14T09:00:00Z')])) });
    expect(headings(target, 'h4')).toContain('Other runs');
    expect(words(target.querySelector('[data-testid="builder-run"]')?.textContent)).toContain('Review an agent · Passed');
    expect(target.querySelector('[data-testid="interview-outcome"]')).toBeNull();
  });
});

describe('SM-AB-16 — only the newest passed build or fix is offered to add', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AB-16
  it('pure rules — the newest passed build or fix of each group; an older one names the newer', () => {
    const all = [run(R(1), NEWER, 'build', 'passed', '2026-12-15T11:00:00Z'), run(R(2), NEWER, 'fix', 'passed', '2026-12-16T09:00:00Z'), run(R(3), NEWER, 'fix', 'stopped', '2026-12-17T09:00:00Z'), run(R(4), null, 'fix', 'passed', '2026-12-14T09:00:00Z')];
    expect(newestAddable(all as never)?.id).toBe(R(2));
    expect(newerAddable(all as never, R(1))?.id).toBe(R(2));
    expect(newerAddable(all as never, R(2))).toBeNull();
    expect(newerAddable(all as never, R(4))).toBeNull();
    expect(newestAddable([all[2]] as never)).toBeNull();
    expect(shortRunId(R(1))).toBe('0193a0f1');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-AB-16
  it('Happy path — each line shows its short id, and only the newest passed run reads "Ready to add"', async () => {
    const list = [run(R(1), NEWER, 'build', 'passed', '2026-12-15T11:00:00Z'), run(R(2), NEWER, 'fix', 'passed', '2026-12-16T09:00:00Z')];
    const { target } = await page({ setup: (tr) => tr.on('authoring.builder_runs', ok(list)) });
    const lines = Array.from(target.querySelectorAll('[data-testid="builder-run"]'));
    expect(words(lines[0]?.textContent)).toContain('0193a0f1 · Fix an agent · Passed');
    expect(lines[0]?.querySelector('[data-testid="run-ready"]')).not.toBeNull();
    expect(lines[1]?.querySelector('[data-testid="run-ready"]')).toBeNull();
    expect(words(lines[1]?.textContent)).toContain('Build an agent · Passed');
  });
});
