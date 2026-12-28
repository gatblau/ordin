// @vitest-environment happy-dom
// Principles, the app's switch and the menu entry (ScreensModule.md SM-AU-1 to SM-AU-4, as amended by
// SM-AU-11 to SM-AU-14 on 2026-12-13, ADR-140): the entry follows the app's switch, the screen lists
// principles and boundaries in order, the workspace's switch is never disabled, and Save sends both lists.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import { SCREEN_IDS } from '../src/lib/shell/screens';
import WorkspaceTree from '../src/lib/shell/WorkspaceTree.svelte';
import AutonomousDecisions from '../src/lib/views/Settings/AutonomousDecisions.svelte';
import { visibleSections } from '../src/lib/views/Settings/sections';
import PrinciplesScreen from '../src/lib/views/principles/PrinciplesScreen.svelte';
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

const WS = uid('ws');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const setting = (on: boolean) => ok({ section: 'autonomous_decisions', settings: [{ key: 'autonomy.enabled', value: on, set_by: 'person', person_may_change: true }] });
const view = (p: string[], b: string[], on = true) => ok({ workspace_id: WS, principles: p, boundaries: b, autonomy_on: on });

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

function draw(component: unknown, props: Record<string, unknown>, app: AppContext): HTMLElement {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(component as never, { target, props: props as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  return target;
}

async function withApp(setup: (t: FakeTransport) => FakeTransport) {
  return appWith((t) =>
    setup(
      t
        .on('service.hello', ok(hello(LOCAL, R1_GROUPS)))
        .on('workspaces.list', ok([{ id: WS, name: 'Q3 supplier review', created_at: '2026-01-20T09:30:02.114Z', own_folder_place_id: uid('p'), state: 'active' }])),
    ),
  );
}

const items = (): string[] => [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));

describe('Principles… in the workspace menu (SM-AU-2)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-2
  async function menu(on: boolean, how: 'more' | 'right-click') {
    const { app, transport } = await withApp((t) => t.on('settings.get', setting(on)));
    const target = draw(WorkspaceTree, { backends: [app.local] }, app);
    await flush();
    const node = target.querySelector('.tree-node') as HTMLElement;
    if (how === 'more') (node.querySelector('.tree-action') as HTMLButtonElement).click();
    else node.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    await flush();
    return { app, transport };
  }

  it('Edge case — no entry while the app’s switch is off, in either menu', async () => {
    for (const how of ['more', 'right-click'] as const) {
      await menu(false, how);
      expect(items(), how).not.toContain('Principles…');
      if (drawn !== null) void unmount(drawn);
      drawn = null;
      document.body.innerHTML = '';
    }
  });

  it('Happy path — the entry follows Rename… while the switch is on, in both menus', async () => {
    for (const how of ['more', 'right-click'] as const) {
      await menu(true, how);
      const list = items();
      expect(list, how).toContain('Principles…');
      expect(list.indexOf('Principles…'), how).toBe(list.indexOf('Rename…') + 1);
      if (drawn !== null) void unmount(drawn);
      drawn = null;
      document.body.innerHTML = '';
    }
  });

  it('Principles… opens the screen in the central pane for that workspace, titled with its name', async () => {
    const { app } = await menu(true, 'more');
    ([...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === 'Principles…') as HTMLButtonElement).click();
    await flush();
    const scope = ScreenAreaState.scope(LOCAL, WS);
    expect(app.screens.front(scope)).toBe(`${SCREEN_IDS.principles}:${WS}`);
    expect(clean(app.screens.tabs(scope).find((t) => t.key === `${SCREEN_IDS.principles}:${WS}`)?.title)).toBe('Principles — Q3 supplier review');
  });
});

describe('Settings › Autonomous decisions (SM-AU-1, SM-AU-11)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-11
  it('the section is listed after Memory, for this computer only', () => {
    const ids = visibleSections({ groups: new Set(R1_GROUPS), kind: 'local' }).map((s) => s.id);
    expect(ids.indexOf('autonomous-decisions')).toBe(ids.indexOf('what-ordin-remembers') + 1);
    expect(visibleSections({ groups: new Set(R1_GROUPS), kind: 'server' }).map((s) => s.id)).not.toContain('autonomous-decisions');
  });

  it('Happy path — the switch shows the stored value, on, with the line under it', async () => {
    const { app } = await withApp((t) => t.on('settings.get', setting(true)));
    const target = draw(AutonomousDecisions, { backend: app.local }, app);
    await flush();
    const sw = target.querySelector('input[role=switch]') as HTMLInputElement;
    expect(sw.checked).toBe(true);
    expect(clean(target.textContent)).toContain('Ordin never decides approvals, actions that reach people outside your email domain, or questions a workflow asks you.');
    expect(clean(target.textContent)).not.toMatch(/company/i);
  });

  it('turning it off sends settings.change; a refusal puts the switch back', async () => {
    const { app, transport } = await withApp((t) => t.on('settings.get', setting(true)).on('settings.change', err('DSK_PREFERENCES_WRITE_FAILED', "Couldn't save your settings.")));
    const target = draw(AutonomousDecisions, { backend: app.local }, app);
    await flush();
    const sw = target.querySelector('input[role=switch]') as HTMLInputElement;
    sw.click();
    await flush();
    expect(transport.sentOf('settings.change').map((e) => e.input)).toEqual([{ key: 'autonomy.enabled', value: false }]);
    expect(sw.checked).toBe(true);
  });
});

describe('The principles screen (SM-AU-3, SM-AU-4, SM-AU-12, SM-AU-13)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-3
  // spec: ordin-desktop/components/ScreensModule#SM-AU-12
  async function screen(p: string[], b: string[], extra: (t: FakeTransport) => FakeTransport = (t) => t) {
    const { app, transport } = await withApp((t) => extra(t.on('workspaces.principles', view(p, b))));
    app.screens.open(ScreenAreaState.scope(LOCAL, WS), `${SCREEN_IDS.principles}:${WS}`);
    const target = draw(PrinciplesScreen, { backend: app.local, workspaceId: WS, instance: WS }, app);
    await flush();
    transport.sent.length = 0;
    return { app, transport, target };
  }
  const rows = (target: HTMLElement, at: number): string[] =>
    [...(target.querySelectorAll('.list')[at] as HTMLElement).querySelectorAll<HTMLInputElement>('input[type=text]')].map((i) => i.value);

  it('Happy path — the screen shows the switch, the Principles list and the Boundaries list in order', async () => {
    const { target } = await screen(['Cost first', 'Then speed'], ['Never pay above list price']);
    expect(target.querySelector('input[role=switch]')).not.toBeNull();
    expect(rows(target, 0)).toEqual(['Cost first', 'Then speed']);
    expect(rows(target, 1)).toEqual(['Never pay above list price']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-44
  it('says what these principles are for, and names the register\'s only where the workspace shows Architecture', async () => {
    const about = async (groups: string[], on: boolean): Promise<string> => {
      const { target } = await screen(['Cost first'], [], (t) => t.on('service.hello', ok(hello(LOCAL, groups))).on('workspaces.functions', ok([{ function: 'architecture', shown: on, in_use: false }])));
      const said = clean(target.querySelector('.about')?.textContent);
      if (drawn !== null) void unmount(drawn);
      drawn = null;
      document.body.innerHTML = '';
      return said;
    };
    const first = 'What Ordin should favour when it decides for you in this workspace.';
    expect(await about([...R1_GROUPS, 'register'], true)).toBe(`${first} Rules for your systems are under Architecture principles.`);
    expect(await about([...R1_GROUPS, 'register'], false)).toBe(first);
    expect(await about([...R1_GROUPS], true)).toBe(first);
  });

  it('Happy path — with no principles the switch is enabled with the guidelines hint, and turning it on is sent', async () => {
    const { target, transport } = await screen([], [], (t) => t.on('workspaces.set_autonomy', view([], [], true)));
    const sw = target.querySelector('input[role=switch]') as HTMLInputElement;
    expect(sw.disabled).toBe(false);
    expect(clean(target.textContent)).toContain('With no principles, Ordin uses its built-in guidelines.');
    expect(clean(target.textContent)).not.toContain('Add a principle first');
    sw.click();
    await flush();
    expect(transport.sentOf('workspaces.set_autonomy').length).toBe(1);
  });

  it('Error case — a refused switch returns to its stored value with the message under it (SM-AU-13)', async () => {
    const { target } = await screen(['Cost first'], [], (t) => t.on('workspaces.set_autonomy', err('WS_DATASTORE_UNAVAILABLE', "ordin can't reach its saved work just now. Try again in a moment.")));
    const sw = target.querySelector('input[role=switch]') as HTMLInputElement;
    sw.click();
    await flush();
    expect(sw.checked).toBe(true);
    expect(clean(target.textContent)).toContain("ordin can't reach its saved work just now");
  });

  it('reordering and adding enable Save, which sends both lists in their new order', async () => {
    const { target, transport } = await screen(['Cost first', 'Then speed'], [], (t) => t.on('workspaces.set_principles', view(['Then speed', 'Cost first'], ['No weekends'])));
    const save = [...target.querySelectorAll<HTMLButtonElement>('.actions button')].find((b) => b.getAttribute('aria-label') === 'Save') as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    (target.querySelectorAll('.list')[0]?.querySelectorAll<HTMLButtonElement>('button[aria-label="Move down"]')[0] as HTMLButtonElement).click();
    ([...target.querySelectorAll<HTMLButtonElement>('button.add')].find((b) => clean(b.textContent) === 'Add a boundary') as HTMLButtonElement).click();
    await flush();
    const input = target.querySelectorAll('.list')[1]?.querySelector('input[type=text]') as HTMLInputElement;
    input.value = 'No weekends';
    input.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    expect(rows(target, 0)).toEqual(['Then speed', 'Cost first']);
    expect(save.disabled).toBe(false);
    save.click();
    await flush();
    expect(transport.sentOf('workspaces.set_principles').map((e) => e.input)).toEqual([{ workspace_id: WS, principles: ['Then speed', 'Cost first'], boundaries: ['No weekends'] }]);
    expect(save.disabled).toBe(true);
  });

  it('Error case — an invalid list shows the refusal under the list it concerns; nothing saved', async () => {
    const { target } = await screen(['Cost first'], [], (t) => t.on('workspaces.set_principles', err('SVC_INPUT_INVALID', 'Each principle and boundary needs some words.')));
    ([...target.querySelectorAll<HTMLButtonElement>('button.add')].find((b) => clean(b.textContent) === 'Add a boundary') as HTMLButtonElement).click();
    await flush();
    ([...target.querySelectorAll<HTMLButtonElement>('.actions button')].find((b) => b.getAttribute('aria-label') === 'Save') as HTMLButtonElement).click();
    await flush();
    expect(clean(target.querySelectorAll('.list')[1]?.textContent)).toContain('Each principle and boundary needs some words.');
    expect(clean(target.querySelectorAll('.list')[0]?.textContent)).not.toContain('Each principle and boundary needs some words.');
  });

  it('Error case — the store is unavailable: its sentence under the list and Save stays enabled (SM-AU-17)', async () => {
    // spec: ordin-desktop/components/ScreensModule#SM-AU-17
    const sentence = "ordin can't reach its saved work just now. Try again in a moment.";
    const { target } = await screen(['Cost first', 'Then speed'], [], (t) => t.on('workspaces.set_principles', err('WS_DATASTORE_UNAVAILABLE', sentence)));
    (target.querySelectorAll('.list')[0]?.querySelectorAll<HTMLButtonElement>('button[aria-label="Move down"]')[0] as HTMLButtonElement).click();
    await flush();
    const save = [...target.querySelectorAll<HTMLButtonElement>('.actions button')].find((b) => b.getAttribute('aria-label') === 'Save') as HTMLButtonElement;
    save.click();
    await flush();
    // Not tied to one list: drawn once, after both lists.
    expect(clean(target.textContent)).toContain(clean(sentence));
    expect(clean(target.querySelectorAll('.list')[0]?.textContent)).not.toContain(clean(sentence));
    expect(save.disabled).toBe(false);
  });

  it('SM-AU-4 — closing with unsaved changes asks; Cancel keeps the tab, Discard closes it', async () => {
    // spec: ordin-desktop/components/ScreensModule#SM-AU-4
    const { app, target } = await screen(['Cost first'], []);
    const scope = ScreenAreaState.scope(LOCAL, WS);
    const key = `${SCREEN_IDS.principles}:${WS}`;
    (target.querySelector('button[aria-label="Remove"]') as HTMLButtonElement).click();
    await flush();
    app.screens.close(scope, key);
    await flush();
    expect(app.screens.tabs(scope).map((t) => t.key)).toContain(key);
    expect(clean(target.textContent)).toContain('Save your changes to the principles?');
    ([...target.querySelectorAll<HTMLButtonElement>('.question button')].find((b) => clean(b.textContent) === 'Cancel') as HTMLButtonElement).click();
    await flush();
    expect(app.screens.tabs(scope).map((t) => t.key)).toContain(key);
    app.screens.close(scope, key);
    await flush();
    ([...target.querySelectorAll<HTMLButtonElement>('.question button')].find((b) => clean(b.textContent) === 'Discard') as HTMLButtonElement).click();
    await flush();
    expect(app.screens.tabs(scope).map((t) => t.key)).not.toContain(key);
  });

  it('closing with nothing changed closes at once', async () => {
    const { app } = await screen(['Cost first'], []);
    const scope = ScreenAreaState.scope(LOCAL, WS);
    const key = `${SCREEN_IDS.principles}:${WS}`;
    app.screens.close(scope, key);
    expect(app.screens.tabs(scope).map((t) => t.key)).not.toContain(key);
  });
});

describe('A team workspace shares its principles (SM-AU-18)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-18
  async function screen(team: unknown) {
    const { app } = await withApp((t) =>
      t.on('workspaces.principles', view(['Cost first'], ['No spend'])).on('team_knowledge.status', team === null ? err('TEAM_WORKSPACE_NOT_FOUND', 'Not found.') : ok(team)),
    );
    app.screens.open(ScreenAreaState.scope(LOCAL, WS), `${SCREEN_IDS.principles}:${WS}`);
    const target = draw(PrinciplesScreen, { backend: app.local, workspaceId: WS, instance: WS }, app);
    await flush();
    return target;
  }
  const line = (target: HTMLElement): string | null => clean(target.querySelector('.team-shared')?.textContent) || null;

  it('Happy path — a team workspace says the lists are shared', async () => {
    const target = await screen({ team_workspace: { state: 'team' } });
    expect(line(target)).toBe('Your team shares these principles and boundaries. Whether Ordin decides for you stays your own choice.');
  });

  it('Edge case — a workspace of one person shows no team line', async () => {
    expect(line(await screen({ team_workspace: null }))).toBeNull();
  });

  it('Edge case — a failed status read shows no team line', async () => {
    expect(line(await screen(null))).toBeNull();
  });
});
