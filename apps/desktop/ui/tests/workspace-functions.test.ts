// @vitest-environment happy-dom
// The functions a workspace shows (ScreensModule.md SM-FN-1 to SM-FN-4): the section of ticks in the
// workspace's menu, and what the tree, an agent's page and an open screen do at once.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import type { FunctionView } from '../src/lib/service-api/types.gen';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { openScreen } from '../src/lib/shell/open-item';
import ScreenArea from '../src/lib/shell/ScreenArea.svelte';
import WorkspaceTree from '../src/lib/shell/WorkspaceTree.svelte';
import Agents from '../src/lib/views/fixed/Agents.svelte';
import '../src/lib/views/register/register';
import { REGISTER_SCREEN } from '../src/lib/views/register/register-model';
import ArchitectureRegister from '../src/lib/views/Settings/ArchitectureRegister.svelte';
import { err, hello, LOCAL, ok, R1_GROUPS, settle, type FakeTransport } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const [WS, OTHER, AGENT, REGISTER] = [uid('ws'), uid('other'), uid('agent'), uid('register')] as const;
const words = (s: string | null | undefined): string => (s ?? '').replace(/[\u2068\u2069]/g, '').replace(/\s+/g, ' ').trim();
type Name = FunctionView['function'];

let drawn: ReturnType<typeof mount>[] = [];
afterEach(() => {
  for (const part of drawn) void unmount(part);
  drawn = [];
  document.body.innerHTML = '';
});

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

/** A program that keeps what each workspace shows. */
async function program(on: Partial<Record<string, Name[]>>, more: (t: FakeTransport) => void = () => undefined, busy: Name[] = []) {
  const stored = new Map<string, Set<Name>>([WS, OTHER].map((id) => [id, new Set(on[id] ?? [])]));
  const view = (id: string, name: Name): FunctionView => ({ function: name, shown: stored.get(id)?.has(name) ?? false, in_use: busy.includes(name) });
  return appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS, 'register', 'minutes'])));
    const workspace = (id: string, name: string) => ({ id, name, created_at: '2026-01-20T09:30:02.114Z', own_folder_place_id: uid('p'), state: 'active' });
    t.on('workspaces.list', ok([workspace(WS, 'Payments'), workspace(OTHER, 'Loans')]));
    t.on('workspaces.functions', (input) => ok((['architecture', 'minutes', 'email'] as const).map((n) => view((input as { workspace_id: string }).workspace_id, n))));
    t.on('workspaces.set_function', (input) => {
      const { workspace_id, function: name, on: shown } = input as { workspace_id: string; function: Name; on: boolean };
      if (shown) stored.get(workspace_id)?.add(name);
      else stored.get(workspace_id)?.delete(name);
      return ok(view(workspace_id, name));
    });
    t.on('register.list', ok([{ id: REGISTER, name: 'Mine', elements: 40, team: null, main_of: [WS] }]));
    t.on('register.workspace', ok({ main: { id: REGISTER, name: 'Mine' } }));
    t.on('register.status', ok({ changes: 0, conflicts: 0, team: null, shared_revision: null, last_pull: null }));
    t.on('register.search', ok({ items: [], next_cursor: null }));
    t.on('register.report', ok({ tier: 'local', revision: null, figures: [], truncated: false }));
    t.on('register.list_planning', ok({ items: [], next_cursor: null }));
    t.on('register.access', ok(null));
    t.on('minutes.list', ok({ items: [], next_cursor: null }));
    t.on('minutes.jobs', ok([]));
    t.on('agents.get', ok({ instance: { id: AGENT, display_name: 'Quote checker' }, tasks: [], uses: [], workspaces: [] }));
    t.on('agents.made_of', ok({ display_name: 'Quote checker', what_it_does: 'Checks supplier quotes.' }));
    t.on('workspaces.links', ok([]));
    more(t);
    return t;
  });
}

async function draw(component: unknown, props: Record<string, unknown>, app: AppContext): Promise<HTMLElement> {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn.push(mount(component as never, { target, props: props as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) }));
  await flush();
  return target;
}
/** The tree with both workspaces open. */
async function tree(app: AppContext) {
  const target = await draw(WorkspaceTree, { backends: [app.local] }, app);
  for (const toggle of target.querySelectorAll<HTMLElement>('.tree-node[aria-expanded="false"] > .tree-toggle')) toggle.click();
  await flush();
  const rows = (): number => target.querySelectorAll('[data-testid="architecture-tree"]').length;
  const menu = async (name: string): Promise<HTMLElement> => {
    [...target.querySelectorAll<HTMLElement>('button[aria-haspopup="menu"]')].find((b) => words(b.getAttribute('aria-label')).includes(name))?.click();
    await flush();
    return target.querySelector('[data-testid="ws-functions"]') as HTMLElement;
  };
  return { target, rows, menu };
}
const entry = (section: HTMLElement, name: Name): HTMLButtonElement => section.querySelector(`[data-function="${name}"]`) as HTMLButtonElement;
const ticks = (section: HTMLElement): [string, string | null][] => [...section.querySelectorAll('[role="menuitemcheckbox"]')].map((b) => [words(b.textContent), b.getAttribute('aria-checked')]);
async function press(button: HTMLElement): Promise<void> {
  button.click();
  await flush();
}

describe('the functions a workspace shows', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FN-1
  // spec: ordin-desktop/components/ScreensModule#SM-FN-3
  it('ticks and unticks in the workspace’s menu, which stays open, for that workspace alone', async () => {
    const { app, transport } = await program({ [OTHER]: ['architecture'] });
    const t = await tree(app);
    const agent = await draw(Agents, { backend: app.local, workspaceId: WS, instance: AGENT }, app);
    const access = (): boolean => agent.querySelector('.register-access') !== null;
    expect([t.rows(), access()]).toEqual([1, false]);
    const section = await t.menu('Payments');
    expect(words(section.querySelector('.heading')?.textContent)).toBe('Show in this workspace');
    expect(words(section.textContent)).not.toContain('Only on this computer');
    expect(ticks(section)).toEqual([['Architecture', 'false'], ['Minutes', 'false'], ['Email', 'false']]);
    // After Principles… and before Archive.
    const entries = [...t.target.querySelectorAll('[role="menu"] [role^="menuitem"]')].map((b) => words(b.textContent));
    expect(entries.indexOf('Email')).toBeLessThan(entries.indexOf('Archive'));
    expect(entries.slice(0, entries.indexOf('Architecture'))).not.toContain('Archive');

    await press(entry(section, 'architecture'));
    expect(transport.sentOf('workspaces.set_function').map((e) => e.input)).toEqual([{ workspace_id: WS, function: 'architecture', on: true }]);
    expect(section.isConnected).toBe(true);
    expect([ticks(section)[0], t.rows(), access()]).toEqual([['Architecture', 'true'], 2, true]);
    await press(entry(section, 'architecture'));
    expect([ticks(section)[0], t.rows(), access()]).toEqual([['Architecture', 'false'], 1, false]);
  });

  // Scenario: Happy path — agents hidden in one workspace
  // spec: ordin-desktop/components/ScreensModule#SM-FN-5
  it('hides Agents, Dashboards and Knowledge in one workspace, and says that Ordin still uses the last', async () => {
    const { app } = await program({ [WS]: ['agents', 'dashboards'], [OTHER]: ['agents', 'dashboards'] }, (t) => {
      const all = new Map([[WS, new Set(['agents', 'dashboards', 'knowledge'])], [OTHER, new Set(['agents', 'dashboards', 'knowledge'])]]);
      const view = (id: string, name: Name): FunctionView => ({ function: name, shown: all.get(id)?.has(name) ?? false, in_use: false });
      t.on('workspaces.functions', (input) => ok((['agents', 'dashboards', 'knowledge'] as const).map((n) => view((input as { workspace_id: string }).workspace_id, n))));
      t.on('workspaces.set_function', (input) => {
        const { workspace_id, function: name, on } = input as { workspace_id: string; function: Name; on: boolean };
        if (on) all.get(workspace_id)?.add(name);
        else all.get(workspace_id)?.delete(name);
        return ok(view(workspace_id, name));
      });
      t.on('agents.list', ok([]));
      t.on('dashboards.list', ok([]));
    });
    const t = await tree(app);
    const rows = (name: string): number => [...t.target.querySelectorAll('.tree-row')].filter((n) => words(n.textContent) === name).length;
    const all = (): number[] => ['Agents', 'Dashboards', 'Knowledge'].map(rows);
    expect(all()).toEqual([2, 2, 2]);
    const section = await t.menu('Payments');
    expect(ticks(section)).toEqual([['Agents', 'true'], ['Dashboards', 'true'], ['Knowledge', 'true']]);
    expect(words(section.textContent)).not.toContain('Ordin still remembers');
    for (const name of ['agents', 'dashboards', 'knowledge'] as const) await press(entry(section, name));
    expect(ticks(section)).toEqual([['Agents', 'false'], ['Dashboards', 'false'], ['Knowledge', 'false']]);
    expect(words(section.textContent)).toContain('Ordin still remembers, and still uses what is in it.');
    expect(all()).toEqual([1, 1, 1]);
  });

  // Scenario: Error path — the functions cannot be read
  // spec: ordin-desktop/components/ScreensModule#SM-FN-5
  it('draws Agents, Dashboards and Knowledge while the functions cannot be read', async () => {
    const { app } = await program({}, (t) => t.on('workspaces.functions', err('WS_DATASTORE_UNAVAILABLE', 'Not now.')));
    const t = await tree(app);
    const rows = [...t.target.querySelectorAll('.tree-row')].map((n) => words(n.textContent));
    for (const name of ['Agents', 'Dashboards', 'Knowledge']) expect(rows.filter((r) => r === name)).toHaveLength(2);
    expect(rows).not.toContain('Architecture');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FN-1
  it('is walked with the arrows and closed with Escape', async () => {
    const { app } = await program({});
    const t = await tree(app);
    const section = await t.menu('Payments');
    const menu = section.closest('[role="menu"]') as HTMLElement;
    const key = (name: string) => {
      (document.activeElement as HTMLElement).dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true }));
      flushSync();
    };
    entry(section, 'architecture').focus();
    key('ArrowDown');
    expect(document.activeElement).toBe(entry(section, 'minutes'));
    key('ArrowUp');
    expect(document.activeElement).toBe(entry(section, 'architecture'));
    key('Escape');
    expect(menu.isConnected).toBe(false);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FN-2
  it('keeps what is in use ticked, and says why', async () => {
    const { app, transport } = await program({ [WS]: ['minutes', 'email'] }, () => undefined, ['minutes', 'email']);
    const t = await tree(app);
    const section = await t.menu('Payments');
    const why = (name: Name): string => words(document.getElementById(entry(section, name).getAttribute('aria-describedby') ?? '')?.textContent);
    expect([why('minutes'), why('email')]).toEqual(['A recording or a file is being worked on', 'Connected. Disconnect it first.']);
    expect(entry(section, 'minutes').getAttribute('aria-disabled')).toBe('true');
    await press(entry(section, 'minutes'));
    expect(transport.sentOf('workspaces.set_function')).toHaveLength(0);
    expect(entry(section, 'architecture').getAttribute('aria-disabled')).toBe('false');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FN-1
  it('a refused change leaves the tick and the tree as they were, with the sentence under it', async () => {
    const { app } = await program({ [WS]: ['architecture'] }, (tr) => tr.on('workspaces.set_function', err('WS_FUNCTION_IN_USE', 'It is in use.')));
    const t = await tree(app);
    const section = await t.menu('Payments');
    await press(entry(section, 'architecture'));
    expect([ticks(section)[0], t.rows()]).toEqual([['Architecture', 'true'], 1]);
    expect(words(section.textContent)).toContain('It is in use.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FN-3
  it('draws no row while what is shown cannot be read, and reads it again on request', async () => {
    let readable = false;
    const { app } = await program({}, (tr) => tr.on('workspaces.functions', () => (readable ? ok([{ function: 'architecture', shown: true, in_use: false }]) : err('SVC_INTERNAL', 'It could not be read.'))));
    const t = await tree(app);
    const section = await t.menu('Payments');
    expect([t.rows(), ticks(section)]).toEqual([0, []]);
    expect(words(section.textContent)).toContain('It could not be read.');
    readable = true;
    await press([...section.querySelectorAll('button')].find((b) => words(b.textContent) === 'Try again') as HTMLElement);
    expect(t.rows()).toBe(1);
  });

  // The change of another window or of the program itself arrives as an event.
  // spec: ordin-desktop/components/ScreensModule#SM-FN-3
  it('reads again when the workspace changes', async () => {
    const { app, transport } = await program({});
    const t = await tree(app);
    expect(t.rows()).toBe(0);
    transport.on('workspaces.functions', ok([{ function: 'architecture', shown: true, in_use: false }]));
    app.local.workspaceRevisions.set(WS, app.local.workspaceRevision(WS) + 1);
    await flush();
    expect(t.rows()).toBe(1);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FN-3
  it('an open screen says that its function is not shown, and Show it draws it afresh', async () => {
    const { app } = await program({ [WS]: ['architecture'] });
    const t = await tree(app);
    openScreen(app, app.local.id, WS, REGISTER_SCREEN);
    await flush();
    const area = await draw(ScreenArea, {}, app);
    const panel = area.querySelector('#screen-panel') as HTMLElement;
    expect(panel.querySelector('[data-testid="register-name"]')).not.toBeNull();
    const section = await t.menu('Payments');
    await press(entry(section, 'architecture'));
    expect(words(panel.textContent)).toBe('Architecture Architecture is not shown in this workspace. Show it');
    await press(panel.querySelector('button') as HTMLElement);
    expect(words(panel.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Mine');
    expect(t.rows()).toBe(1);
  });

  // The two workspaces' tabs have one key, so the shell keeps the screen when the person goes from one to
  // the other. What was open or half typed belongs to the register of before.
  // spec: ordin-desktop/components/ScreensModule#SM-RG-49
  it('draws the other workspace’s register when the person goes to that workspace', async () => {
    const { app, transport } = await program({ [WS]: ['architecture'], [OTHER]: ['architecture'] }, (t) => {
      const second = uid('second');
      t.on('register.list', ok([{ id: REGISTER, name: 'Mine', elements: 40, team: null, main_of: [WS] }, { id: second, name: 'Theirs', elements: 2, team: null, main_of: [OTHER] }]));
      t.on('register.workspace', (input) => ok({ main: (input as { workspace_id: string }).workspace_id === WS ? { id: REGISTER, name: 'Mine' } : { id: second, name: 'Theirs' } }));
    });
    const go = async (workspace: string): Promise<void> => {
      openScreen(app, app.local.id, workspace, REGISTER_SCREEN);
      await flush();
    };
    await go(WS);
    const target = await draw(ScreenArea, {}, app);
    expect(words(target.textContent)).toContain('Mine');
    await go(OTHER);
    expect(words(target.textContent)).toContain('Theirs');
    expect(words(target.textContent)).not.toContain('Mine');
    expect([...target.querySelectorAll('button')].map((b) => words(b.getAttribute('aria-label')))).toContain('Add an element to Theirs…');
    const searched = transport.sentOf('register.search').at(-1)?.input as { at: unknown };
    expect(searched.at).toEqual({ in: 'main', workspace_id: OTHER });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FN-4
  it('Settings › Architecture registers has no switch and always shows its table', async () => {
    const { app } = await program({});
    const target = await draw(ArchitectureRegister, { backend: app.local, onservers: () => undefined }, app);
    expect(target.querySelector('[role="switch"]')).toBeNull();
    expect(words(target.querySelector('tr[data-register]')?.textContent)).toContain('Mine');
  });

  // Scenario: Happy path — adding from the tree
  // spec: ordin-desktop/components/ScreensModule#SM-RG-57
  it('the ⋯ menu of Architecture does on the element list what is chosen in the tree', async () => {
    const { app } = await program({ [WS]: ['architecture'] }, (tr) => tr.on('register.status', ok({ changes: 2, conflicts: 0, team: [uid('server'), uid('team')], shared_revision: 4, last_pull: null })));
    const t = await tree(app);
    const area = await draw(ScreenArea, {}, app);
    const row = t.target.querySelector('[data-testid="architecture-tree"]') as HTMLElement;
    const open = async (): Promise<HTMLElement[]> => {
      row.querySelector('.tree-row')?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
      await flush();
      return [...row.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    };
    const choose = async (name: string): Promise<void> => press((await open()).find((b) => words(b.textContent) === name) as HTMLElement);
    expect((await open()).map((b) => words(b.textContent))).toEqual([
      'Add an element to Mine…', 'Add a principle to Mine…', 'Publish…', 'Pull from the team server', 'Import…', 'Export…', 'Save the register report as PDF…', 'Change register…', 'Delete…',
    ]);
    expect(document.activeElement).toBe(row.querySelector('[role="menuitem"]'));
    await choose('Add an element to Mine…');
    expect(row.querySelector('[role="menu"]')).toBeNull();
    expect(words(area.querySelector('form h3')?.textContent)).toBe('Add an element to Mine');
    // What is half typed is not thrown away.
    await choose('Delete…');
    expect(area.querySelector('form')).not.toBeNull();
    expect(words(area.querySelector('.said')?.textContent)).toBe('Save or cancel what is open here first.');
    await press(area.querySelector('form button[aria-label="Cancel"]') as HTMLElement);
    await choose('Export…');
    expect(words(area.querySelector('form h3')?.textContent)).toBe('Export the register');
  });

  // Scenario: Happy path — adding from the tree
  // Scenario: Edge case — a form is open
  // spec: ordin-desktop/components/ScreensModule#SM-RG-69
  it('adds a principle from the tree and from the element list, on the screen of the principles', async () => {
    const { app } = await program({ [WS]: ['architecture'] });
    const t = await tree(app);
    const area = await draw(ScreenArea, {}, app);
    const entry = (root: ParentNode, name: string): HTMLElement => [...root.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((b) => words(b.textContent) === name) as HTMLElement;
    const inTree = async (): Promise<void> => {
      const row = t.target.querySelector('[data-testid="architecture-tree"]') as HTMLElement;
      row.querySelector('.tree-row')?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
      await flush();
      await press(entry(row, 'Add a principle to Mine…'));
    };
    const title = (): string => words(area.querySelector('form h3')?.textContent);
    await inTree();
    expect(words(area.querySelector('#register-heading')?.textContent)).toBe('Architecture principles');
    expect(title()).toBe('Add a principle to Mine');
    const name = area.querySelector('form input') as HTMLInputElement;
    name.value = 'Half typed';
    name.dispatchEvent(new Event('input', { bubbles: true }));
    await inTree();
    expect((area.querySelector('form input') as HTMLInputElement).value).toBe('Half typed');
    expect(words(area.querySelector('.said')?.textContent)).toBe('Save or cancel what is open here first.');
    await press(area.querySelector('form button[aria-label="Cancel"]') as HTMLElement);
    openScreen(app, app.local.id, WS, REGISTER_SCREEN);
    await flush();
    await press(area.querySelector('.screen-header [aria-haspopup="menu"]') as HTMLElement);
    await press(entry(area, 'Add a principle to Mine…'));
    expect(title()).toBe('Add a principle to Mine');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-57
  it('has one entry in a workspace with no register, which opens the page to choose one', async () => {
    const { app } = await program({ [WS]: ['architecture'] }, (tr) => tr.on('register.workspace', ok({ main: null })));
    const t = await tree(app);
    const area = await draw(ScreenArea, {}, app);
    await press(t.target.querySelector('[data-testid="architecture-tree"] [aria-haspopup="menu"]') as HTMLElement);
    const items = [...t.target.querySelectorAll<HTMLElement>('[data-testid="architecture-tree"] [role="menuitem"]')];
    expect(items.map((b) => words(b.textContent))).toEqual(['Choose a register…']);
    await press(items[0] as HTMLElement);
    expect(area.querySelector('#screen-panel form, #screen-panel fieldset')).not.toBeNull();
  });
});
