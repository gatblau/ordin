// @vitest-environment happy-dom
// The register switched on and off in Settings (ScreensModule.md SM-RG-45 to SM-RG-48): what the section
// says, and what the workspace tree, an agent's page and an open architecture screen do at once.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { openScreen } from '../src/lib/shell/open-item';
import ScreenArea from '../src/lib/shell/ScreenArea.svelte';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import { getScreen } from '../src/lib/shell/screens';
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
const words = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const ON = 'Architecture is shown in every workspace. Turning this off hides it and stops agents from using it. Requests to publish that are waiting are withdrawn. Your registers are kept.';
const OFF = "Architecture is hidden and agents can't use it. Your registers are kept, and are here again when you turn this on.";
const OFF_NONE = 'Turn this on to keep a register of your systems and how they connect. It adds Architecture to every workspace.';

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

const setting = (on: boolean) => ({ key: 'register.enabled', value: on, set_by: 'person', person_may_change: true });

/** A program that keeps the switch. */
async function program(on: boolean, more: (t: FakeTransport) => void = () => undefined) {
  let stored = on;
  return appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS, 'register'])));
    const workspace = (id: string, name: string) => ({ id, name, created_at: '2026-01-20T09:30:02.114Z', own_folder_place_id: uid('p'), state: 'active' });
    t.on('workspaces.list', ok([workspace(WS, 'Payments'), workspace(OTHER, 'Loans')]));
    t.on('settings.get', (input) => ok({ section: (input as { section: string }).section, settings: (input as { section: string }).section === 'architecture_register' ? [setting(stored)] : [] }));
    t.on('settings.change', (input) => {
      stored = (input as { value: boolean }).value;
      return ok(setting(stored));
    });
    t.on('register.list', ok([{ id: REGISTER, name: 'Mine', elements: 40, team: null, main_of: [WS] }]));
    t.on('register.workspace', ok({ main: { id: REGISTER, name: 'Mine' } }));
    t.on('register.status', ok({ changes: 0, conflicts: 0, team: null, shared_revision: null, last_pull: null }));
    t.on('register.search', ok({ items: [], next_cursor: null }));
    t.on('register.report', ok({ tier: 'local', revision: null, figures: [], truncated: false }));
    t.on('register.list_planning', ok({ items: [], next_cursor: null }));
    t.on('register.access', ok(null));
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
const section = (app: AppContext) => draw(ArchitectureRegister, { backend: app.local, onservers: () => undefined }, app);
const agentPage = (app: AppContext) => draw(Agents, { backend: app.local, workspaceId: WS, instance: AGENT }, app);
/** The tree with both workspaces open, and how many of them have Architecture. */
async function tree(app: AppContext) {
  const target = await draw(WorkspaceTree, { backends: [app.local] }, app);
  for (const toggle of target.querySelectorAll<HTMLElement>('.tree-node[aria-expanded="false"] > .tree-toggle')) toggle.click();
  await flush();
  return { count: (): number => target.querySelectorAll('[data-testid="architecture-tree"]').length };
}
const box = (target: HTMLElement): HTMLInputElement => target.querySelector('input[role="switch"]') as HTMLInputElement;
const line = (target: HTMLElement): string => words(document.getElementById(box(target).getAttribute('aria-describedby') ?? '')?.textContent);
async function turn(target: HTMLElement): Promise<void> {
  box(target).click();
  await flush();
}

describe('the register switched on and off', () => {
  // Scenario: Happy path — off; Happy path — on again
  // spec: ordin-desktop/components/ScreensModule#SM-RG-45
  // spec: ordin-desktop/components/ScreensModule#SM-RG-46
  it('hides Architecture and the agents’ access at once, and shows them again', async () => {
    const { app, transport } = await program(true);
    const target = await section(app);
    const workspaces = await tree(app);
    const agent = await agentPage(app);
    const access = (): boolean => transport.sentOf('register.access').length > 0 && agent.querySelector('.register-access') !== null;
    expect(workspaces.count()).toBe(2);
    expect(access()).toBe(true);
    expect(words(box(target).closest('label')?.textContent)).toBe('Use architecture registers');
    expect([box(target).checked, line(target)]).toEqual([true, ON]);
    expect(target.querySelector('table')).not.toBeNull();
    // The setting is asked for once for the program, not for each workspace or screen.
    const asked = transport.sentOf('settings.get').filter((e) => (e.input as { section: string }).section === 'architecture_register');
    expect(asked).toHaveLength(1);

    await turn(target);
    expect(transport.sentOf('settings.change').map((e) => e.input)).toEqual([{ key: 'register.enabled', value: false }]);
    expect([workspaces.count(), access(), box(target).checked, line(target)]).toEqual([0, false, false, OFF]);
    // The switch and its line alone.
    expect(target.querySelectorAll('button, table, .hint')).toHaveLength(1);

    await turn(target);
    expect([workspaces.count(), access(), line(target)]).toEqual([2, true, ON]);
    expect(words(target.querySelector('tr[data-register]')?.textContent)).toContain('Mine');
  });

  // The value arrives after the rows are drawn, and the first workspace is the one that asks for it.
  // spec: ordin-desktop/components/ScreensModule#SM-RG-46
  it('shows Architecture in every workspace that is open when the program starts', async () => {
    const { app } = await program(true, (t) => {
      t.on('settings.get', async (input) => {
        await settle();
        const { section } = input as { section: string };
        return ok({ section, settings: section === 'architecture_register' ? [setting(true)] : [] });
      });
    });
    app.prefs.setExpanded([WS, OTHER].map((id) => `${app.local.id}:${id}`));
    const target = await draw(WorkspaceTree, { backends: [app.local] }, app);
    expect(target.querySelectorAll('.tree-node[aria-expanded="true"]')).toHaveLength(2);
    expect(target.querySelectorAll('[data-testid="architecture-tree"]')).toHaveLength(2);
  });

  // The two workspaces' tabs have one key, so the shell keeps the screen when the person goes from one to
  // the other. What was open or half typed belongs to the register of before.
  // spec: ordin-desktop/components/ScreensModule#SM-RG-49
  it('draws the other workspace’s register when the person goes to that workspace', async () => {
    const { app, transport } = await program(true, (t) => {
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

  // Scenario: Edge case — a new computer
  // spec: ordin-desktop/components/ScreensModule#SM-RG-45
  it('says on a computer with no register what turning it on adds', async () => {
    const { app } = await program(false, (t) => t.on('register.list', ok([])));
    const target = await section(app);
    expect([box(target).checked, line(target)]).toEqual([false, OFF_NONE]);
    await turn(target);
    expect(words(target.textContent)).toContain('You have no register yet.');
  });

  // Scenario: Edge case — a roadmap that is open
  // spec: ordin-desktop/components/ScreensModule#SM-RG-47
  it('an open architecture screen says that the register is off, and draws again when it is on', async () => {
    const { app, transport } = await program(true);
    const target = await section(app);
    const component = getScreen('register:roadmap')?.component;
    const screen = await draw(component, { backend: app.local, workspaceId: WS, instance: 'roadmap' }, app);
    expect(screen.querySelector('[data-widget="roadmap"], [data-testid="register-name"]')).not.toBeNull();
    (screen.querySelector('button[aria-label="Add an element to Mine…"]') as HTMLButtonElement).click();
    await flush();
    expect(screen.querySelector('form')).not.toBeNull();

    await turn(target);
    expect(words(screen.textContent)).toBe('Roadmap The architecture register is off. Open Settings');
    const sent = transport.sentOf('register.status').length;
    screen.querySelector('button')?.click();
    flushSync();
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, null))).toBe('settings:architecture-register');

    await turn(target);
    expect(transport.sentOf('register.status').length).toBeGreaterThan(sent);
    // As when it is first opened: the half-typed form is gone.
    expect(screen.querySelector('form')).toBeNull();
    expect(words(screen.querySelector('[data-testid="register-name"]')?.textContent)).toBe('Mine');
  });

  // Scenario: Error path — the setting cannot be saved
  // spec: ordin-desktop/components/ScreensModule#SM-RG-45
  it('a refused change leaves the switch and the tree as they were, with the sentence under it', async () => {
    const { app } = await program(true, (t) => t.on('settings.change', err('DSK_PREFERENCES_WRITE_FAILED', 'The setting was not saved.')));
    const target = await section(app);
    const workspaces = await tree(app);
    await turn(target);
    expect([box(target).checked, line(target), workspaces.count()]).toEqual([true, ON, 2]);
    expect(words(target.textContent)).toContain('The setting was not saved.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-46
  it('draws nothing of the register while the setting cannot be read, and reads it again on request', async () => {
    let readable = false;
    const { app } = await program(true, (t) => t.on('settings.get', () => (readable ? ok({ section: 'architecture_register', settings: [setting(true)] }) : err('SVC_INTERNAL', 'It could not be read.'))));
    const workspaces = await tree(app);
    const agent = await agentPage(app);
    const target = await section(app);
    expect([workspaces.count(), agent.querySelector('.register-access'), box(target), target.querySelector('table')]).toEqual([0, null, null, null]);
    expect(words(target.textContent)).toContain('It could not be read.');
    readable = true;
    [...target.querySelectorAll('button')].find((b) => words(b.textContent) === 'Try again')?.click();
    await flush();
    expect(box(target).checked).toBe(true);
    expect(workspaces.count()).toBe(2);
  });
});
