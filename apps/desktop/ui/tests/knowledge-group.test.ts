// @vitest-environment happy-dom
// The Knowledge row of a workspace (ScreensModule.md SM-KG-1, SM-KG-2): Wiki and Memory in it, what it keeps
// between starts, and the mark of a page that may be out of date.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import KnowledgeGroup from '../src/lib/shell/KnowledgeGroup.svelte';
import { err, hello, LOCAL, ok, R1_GROUPS, settle, type FakeTransport } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const WS = uid('ws');
const words = (s: string | null | undefined): string => (s ?? '').replace(/[\u2068\u2069]/g, '').replace(/\s+/g, ' ').trim();
let drawn: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const part of drawn) void unmount(part);
  drawn = [];
  document.body.innerHTML = '';
});
async function flush(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    await settle();
    flushSync();
  }
}
const page = (title: string, state: string) => ({
  id: uid(title), workspace_id: WS, title, state, own_folder: '', cites_other_computer: false, last_changed_at: '2026-12-28T09:00:00.000Z', past_stale_after: false, read_only: false, tags: [], trust: 'unchecked', written_by: { kind: 'person' },
});
/** Answers as the program does: with `state:out-of-date`, only those pages. */
const listing = (...states: string[]) => (input: unknown) => {
  const old = (input as { filter?: string }).filter === 'state:out-of-date';
  const pages = states.filter((s) => !old || s === 'may_be_out_of_date').map((s, i) => page(`Page ${i}`, s));
  return ok({ this_workspace: pages, from_agents: [], from_other_teams: [], not_adopted: [] });
};

async function program(more: (t: FakeTransport) => void = () => undefined) {
  return appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, R1_GROUPS)));
    t.on('workspaces.list', ok([{ id: WS, name: 'Payments', created_at: 'x', own_folder_place_id: uid('p'), state: 'active' }]));
    t.on('knowledge.list', listing('current'));
    more(t);
    return t;
  });
}
async function draw(app: AppContext): Promise<HTMLElement> {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn.push(mount(KnowledgeGroup as never, { target, props: { backend: app.local, workspaceId: WS } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) }));
  await flush();
  return target;
}
const rows = (target: HTMLElement): string[] => [...target.querySelectorAll('.tree-row')].map((r) => words(r.textContent));
const row = (target: HTMLElement): HTMLButtonElement => target.querySelector('.tree-row') as HTMLButtonElement;
const mark = (target: HTMLElement): string | null => target.querySelector('.old')?.getAttribute('aria-label') ?? null;

describe('the Knowledge row', () => {
  // Scenario: Happy path — one row, two inside
  // spec: ordin-desktop/components/ScreensModule#SM-KG-1
  it('unfolds to Wiki and Memory, and stays as it was left', async () => {
    const { app } = await program();
    const target = await draw(app);
    expect(rows(target)).toEqual(['Knowledge']);
    row(target).click();
    await flush();
    expect(rows(target)).toEqual(['Knowledge', 'Wiki', 'Memory']);
    expect(rows(await draw(app))).toEqual(['Knowledge', 'Wiki', 'Memory']);
  });

  // Scenario: Edge case — the arrow keys inside
  // spec: ordin-desktop/components/ScreensModule#SM-KG-1
  it('is folded by an arrow key of its own and not by one that Wiki answered', async () => {
    const { app } = await program();
    const target = await draw(app);
    const key = async (node: Element, name: string) => {
      node.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true }));
      await flush();
    };
    await key(row(target), 'ArrowRight');
    const wiki = target.querySelector('[data-testid="knowledge-tree"]') as HTMLElement;
    await key(wiki, 'ArrowRight');
    expect(wiki.getAttribute('aria-expanded')).toBe('true');
    await key(wiki, 'ArrowLeft');
    expect(wiki.getAttribute('aria-expanded')).toBe('false');
    expect(rows(target)).toContain('Memory');
    await key(row(target), 'ArrowLeft');
    expect(rows(target)).toEqual(['Knowledge']);
  });

  // Scenario: Happy path — a page grew old; Error path — the pages cannot be read
  // spec: ordin-desktop/components/ScreensModule#SM-KG-2
  it('says while folded that a page may be out of date', async () => {
    const old = await program((t) => t.on('knowledge.list', listing('current', 'may_be_out_of_date')));
    expect(mark(await draw(old.app))).toBe('A page may be out of date');
    expect(mark(await draw((await program()).app))).toBeNull();
    const failing = await program((t) => t.on('knowledge.list', err('KNOW_STORE_UNAVAILABLE', 'Not now.')));
    const target = await draw(failing.app);
    expect([rows(target), mark(target)]).toEqual([['Knowledge'], null]);
  });
});
