// @vitest-environment happy-dom
// **Import from LeanIX…** on the Architecture screen (ScreensModule.md SM-CI-1 to SM-CI-7), one test for each
// scenario: the real screen over the fake backend. Every name, value and id is invented.
import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import { startApp } from '../src/lib/app/bootstrap';
import { i18n } from '../src/lib/i18n/fluent';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import { leaveLeanixImport } from '../src/lib/views/register/leanix-import.svelte';
import { registerEntries } from '../src/lib/views/register/register-menu';
import ElementCard from '../src/lib/views/register/ElementCard.svelte';
import RegisterScreen from '../src/lib/views/register/RegisterScreen.svelte';
import { registerAt } from '../src/lib/views/register/register-model';
import { err, FakeTransport, ok, R1_GROUPS, settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const id = (n: number): string => `01940c2e-7a51-7c3a-9a0e-${n.toString(16).padStart(12, '0')}`;
const WORKSPACE = id(50);
const AT = { in: 'main', workspace_id: WORKSPACE };
const MINE = { id: id(60), name: 'Payments programme', elements: 0, team: null, main_of: [WORKSPACE] };
const TYPES = ['application', 'business_capability', 'it_component', 'interface', 'data_object', 'organisation', 'provider', 'technical_stack', 'platform', 'initiative', 'objective'];
const choices = (over: Record<string, unknown> = {}) => ok({ workspace: 'AcmeWs', needs_sign_in: false, types: TYPES.map((core_type, n) => ({ core_type, chosen: n < 4 })), ...over });
const EMPTY = {
  import_id: id(700), connector: 'leanix', scope: 'xx-1.leanix.net/AcmeWs', read_at: '2026-12-30T10:00:00Z', added: 0, changed: 0, same: 0, rows: [], conflicts: [], conflicts_total: 0,
  gone: [], gone_elements: 0, gone_relations: 0, gone_with: 0, deleted_here: [], deleted_here_total: 0, refused: [], refused_total: 0, same_name: 0,
};
const read = (preview: Record<string, unknown>, not_brought: unknown[] = []) => ok({ preview: { ...EMPTY, ...preview }, not_brought });
const FIRST = read({ added: 2, rows: [{ id: id(701), item_kind: 'element', name: 'Billing', change: 'added' }, { id: id(702), item_kind: 'element', name: 'Portal', change: 'added' }] });
const DONE = { added: 0, changed: 0, kept: 0, deleted: 0, brought_back: 0 };
const element = (name: string) => ({ element: { id: id(701), core_type: 'application', name, status: 'active', criticality: 'none', description: 'Mine', lifecycle: [], tags: [], extra: {}, external_links: [], provenance: { source: 'local' } }, meta: null, tier: 'local', revision: null });
const CONFLICT = { id: id(701), name: 'Billing', field: 'description', mine: 'My words', theirs: 'Their words' };

function transport(extra: (tr: FakeTransport) => void = () => undefined, groups = ['register', 'leanix']): FakeTransport {
  const tr = new FakeTransport({ localGroups: [...R1_GROUPS, ...groups] });
  tr.on('register.status', ok({ changes: 0, conflicts: 0, team: null, shared_revision: null, last_pull: null }));
  tr.on('register.search', ok({ items: [], next_cursor: null }));
  tr.on('register.list', ok([MINE]));
  tr.on('register.workspace', ok({ main: { id: MINE.id, name: MINE.name } }));
  tr.on('register.leanix_choices', choices());
  tr.on('register.leanix_progress', ok(null));
  tr.on('register.leanix_stop', ok({}));
  tr.on('register.leanix_read', FIRST);
  tr.on('register.leanix_apply', ok({ ...DONE, added: 2 }));
  extra(tr);
  return tr;
}

let drawn: { target: HTMLElement; part: ReturnType<typeof mount> }[] = [];
let backendId = 'local';
beforeEach(() => leaveLeanixImport(backendId, WORKSPACE));
afterEach(() => {
  vi.useRealTimers();
  for (const d of drawn) {
    void unmount(d.part);
    d.target.remove();
  }
  drawn = [];
  document.body.innerHTML = '';
});
async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}
async function appOn(tr: FakeTransport): Promise<AppContext> {
  const data = new Map<string, string>();
  const storage = { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) };
  const app = await startApp(tr, { document: null, storage, i18n });
  backendId = app.local.id;
  app.screens.open(ScreenAreaState.scope(app.local.id, WORKSPACE), 'register');
  return app;
}
async function draw(app: AppContext, component: Component<never> = RegisterScreen as Component<never>, props: Record<string, unknown> = { workspaceId: WORKSPACE, instance: null }) {
  const target = document.createElement('div');
  document.body.appendChild(target);
  const handle = registerAt(app.local.handle, { in: 'main', workspace_id: WORKSPACE });
  const part = mount(component, { target, props: { handle, backend: app.local, ...props } as never, context: new Map([[APP_KEY, app]]) });
  drawn.push({ target, part });
  await flush();
  return target;
}
async function close(target: HTMLElement): Promise<void> {
  const at = drawn.findIndex((d) => d.target === target);
  await unmount(drawn[at]!.part);
  target.remove();
  drawn.splice(at, 1);
  await flush();
}

const words = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const named = (name: string, root: ParentNode = document): HTMLButtonElement | undefined =>
  Array.from(root.querySelectorAll('button')).find((b) => (words(b.textContent) || words(b.getAttribute('aria-label'))) === name);
async function press(name: string, root: ParentNode = document): Promise<void> {
  const button = named(name, root);
  if (button === undefined) throw new Error(`no button "${name}" among: ${Array.from(root.querySelectorAll('button')).map((b) => words(b.textContent) || words(b.getAttribute('aria-label'))).join(' | ')}`);
  button.click();
  await flush();
}
const page = (target: ParentNode): HTMLElement | null => target.querySelector('[data-testid="leanix-import"]');
const main = (target: ParentNode): string => {
  const button = page(target)?.querySelector('[data-default="true"]');
  return words(button?.textContent) || words(button?.getAttribute('aria-label'));
};
const part = (target: ParentNode, name: string): HTMLElement | null => target.querySelector(`[data-part="${name}"]`);
const box = (target: ParentNode, name: string, value?: string): HTMLInputElement => target.querySelector<HTMLInputElement>(`input[name="${name}"]${value === undefined ? '' : `[value="${value}"]`}`)!;
async function click(input: HTMLInputElement): Promise<void> {
  input.click();
  await flush();
}
async function open(tr: FakeTransport) {
  const app = await appOn(tr);
  const target = await draw(app);
  await press('More actions', target);
  await press('Import from LeanIX…', target);
  return { app, target };
}
async function toPreview(tr: FakeTransport) {
  const got = await open(tr);
  await press('Read LeanIX', got.target);
  return got;
}
const applied = (tr: FakeTransport) => tr.sentOf('register.leanix_apply').map((e) => e.input);
const picks = (over: Record<string, unknown> = {}) => ({ take_theirs: 'none', delete_gone: 'none', bring_back: 'none', ...over });

describe('Import from LeanIX (SM-CI-1 to SM-CI-7)', () => {
  // Scenario: Happy path — a first import
  // spec: ordin-desktop/components/ScreensModule#SM-CI-1
  // spec: ordin-desktop/components/ScreensModule#SM-CI-2
  // spec: ordin-desktop/components/ScreensModule#SM-CI-5
  it('a first import shows what comes in, brings it in and says how many', async () => {
    const tr = transport();
    const { target } = await open(tr);
    expect(words(page(target)?.textContent)).toContain('Copies items from your LeanIX workspace AcmeWs into Payments programme. Nothing in LeanIX is changed.');
    expect(document.activeElement?.id).toBe('register-leanix-heading');
    const types = Array.from(target.querySelectorAll<HTMLInputElement>('input[name="type"]'));
    expect(types).toHaveLength(11);
    expect(types.filter((x) => x.checked).map((x) => x.value)).toEqual(TYPES.slice(0, 4));
    for (const x of types.slice(1, 4)) await click(x);
    await click(types[0]!);
    expect(named('Read LeanIX', target)?.disabled).toBe(true);
    await click(types[0]!);
    await press('Read LeanIX', target);
    expect(tr.sentOf('register.leanix_read').at(-1)?.input).toEqual({ at: AT, types: ['application'] });
    expect(words(target.querySelector('.counts')?.textContent)).toBe('2 new · 0 changed · 0 the same');
    expect(Array.from(part(target, 'rows')?.querySelectorAll('li') ?? []).map((l) => words(l.textContent))).toEqual(['Billing · New', 'Portal · New']);
    expect(target.querySelector('[data-testid="leanix-team"]')).toBeNull();
    expect(applied(tr)).toEqual([]);
    const searched = tr.sentOf('register.search').length;
    await press('Import 2 items', target);
    expect(applied(tr)).toEqual([{ at: AT, import_id: id(700), picks: picks() }]);
    expect(page(target)).toBeNull();
    expect(words(target.querySelector('.said')?.textContent)).toBe('Imported 2 items. Show the changes');
    expect(tr.sentOf('register.search').length).toBeGreaterThan(searched);
  });

  // Scenario: Happy path — both changed a description
  // spec: ordin-desktop/components/ScreensModule#SM-CI-4
  // spec: ordin-desktop/components/ScreensModule#SM-CI-6
  it('where both changed a value, yours is chosen, and the card names the other', async () => {
    const tr = transport((t) => {
      t.on('register.leanix_read', read({ added: 1, conflicts: [CONFLICT], conflicts_total: 1 }));
      t.on('register.leanix_apply', ok({ ...DONE, added: 1, kept: 1 }));
      t.on('register.get', ok({ element: element('Billing'), relations: [], sources: [{ connector: 'leanix', scope: EMPTY.scope, read_at: EMPTY.read_at, differs: [{ field: 'description', theirs: 'See https://example.org <b>now</b>' }, { field: 'criticality', theirs: 'high' }] }] }));
      t.on('register.neighbours', ok({ tier: 'local', revision: null, relations: [], elements: [], truncated: false }));
      t.on('register.report', ok({ tier: 'local', revision: null, figures: [], truncated: false }));
    });
    const { app, target } = await toPreview(tr);
    const both = part(target, 'both')!;
    expect(words(both.querySelector('legend')?.textContent)).toBe('Billing · Description');
    expect(Array.from(both.querySelectorAll('fieldset label')).map((l) => words(l.textContent))).toEqual(['Yours: My words', 'LeanIX’s: Their words']);
    const [mine, theirs] = Array.from(both.querySelectorAll<HTMLInputElement>('input[type="radio"]'));
    expect([mine?.checked, theirs?.checked]).toEqual([true, false]);
    await click(theirs!);
    expect(main(target)).toBe('Import 2 items');
    await click(mine!);
    expect(main(target)).toBe('Import 1 item');
    await press('More actions for Different in both', both);
    await press('Use LeanIX’s for all', both);
    expect(theirs?.checked).toBe(true);
    await press('More actions for Different in both', both);
    await press('Keep all mine', both);
    await press('Import 1 item', target);
    expect(applied(tr)).toEqual([{ at: AT, import_id: id(700), picks: picks() }]);
    expect(words(target.querySelector('.said')?.textContent)).toBe('Imported 1 item. You kept your own value in 1 place. Show the changes');

    const card = await draw(app, ElementCard as Component<never>, { tier: 'local', id: id(701) });
    const source = card.querySelector('[data-testid="card-leanix"]')!;
    expect(words(source.textContent)).toBe('From LeanIX, read 30 December 2026. LeanIX has another description: See https://example.org <b>now</b>LeanIX has another criticality: High');
    expect(source.querySelectorAll('a, b, button')).toHaveLength(0);
    const shared = await draw(app, ElementCard as Component<never>, { tier: 'shared', id: id(701) });
    expect(shared.querySelector('[data-testid="card-leanix"]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CI-5
  it('a chosen value is sent by item and field, or all of them at once', async () => {
    const second = { ...CONFLICT, field: 'name', mine: 'Billing', theirs: 'Invoicing' };
    const tr = transport((t) => {
      t.on('register.leanix_read', read({ conflicts: [CONFLICT, second], conflicts_total: 3 }));
      t.on('register.leanix_apply', err('RGS_BUSY', 'Try again.'));
    });
    const { target } = await toPreview(tr);
    const both = part(target, 'both')!;
    expect(words(both.textContent)).toContain('The first 2 of 3.');
    expect(main(target)).toBe('Done');
    await click(both.querySelectorAll<HTMLInputElement>('input[value="theirs"]')[1]!);
    await press('Import 1 item', target);
    expect(applied(tr).at(-1)).toMatchObject({ picks: picks({ take_theirs: { these: [[id(701), 'name']] } }) });
    // A refusal leaves everything as it was chosen.
    expect(words(target.querySelector('.error-line')?.textContent)).toBe('Try again.');
    await press('More actions for Different in both', both);
    await press('Use LeanIX’s for all', both);
    await press('Import 2 items', target);
    expect(applied(tr).at(-1)).toMatchObject({ picks: picks({ take_theirs: 'all' }) });
  });

  // Scenario: Edge case — nothing new
  // spec: ordin-desktop/components/ScreensModule#SM-CI-5
  it('with nothing new the page says how many are the same, and is done', async () => {
    const tr = transport((t) => t.on('register.leanix_read', read({ same: 2_410 })));
    const { target } = await toPreview(tr);
    expect(words(target.querySelector('.counts')?.textContent)).toBe('0 new · 0 changed · 2,410 the same');
    expect(main(target)).toBe('Done');
    expect(target.querySelectorAll('[data-part]')).toHaveLength(0);
    await press('Done', target);
    expect(page(target)).toBeNull();
    expect(applied(tr)).toEqual([]);
  });

  // Scenario: Edge case — the page is left at the preview
  // spec: ordin-desktop/components/ScreensModule#SM-CI-1
  it('leaving at the preview imports nothing', async () => {
    const tr = transport();
    const { app, target } = await toPreview(tr);
    await press('Cancel', target);
    expect(page(target)).toBeNull();
    await close(target);
    expect(page(await draw(app))).toBeNull();
    expect(applied(tr)).toEqual([]);
  });

  // Scenario: Edge case — an item is gone from LeanIX
  // spec: ordin-desktop/components/ScreensModule#SM-CI-4
  // spec: ordin-desktop/components/ScreensModule#SM-CI-5
  it('what is gone from LeanIX, or was deleted here, stays as it is unless it is ticked', async () => {
    const gone = [{ id: id(711), item_kind: 'element', name: 'Old CRM' }, { id: id(712), item_kind: 'relation', name: 'Old CRM → Sales' }];
    const tr = transport((t) => {
      t.on('register.leanix_read', read({ added: 1, gone, gone_elements: 3, gone_relations: 12, gone_with: 5, deleted_here: [{ id: id(713), item_kind: 'element', name: 'Fax' }], deleted_here_total: 1 }));
      t.on('register.leanix_apply', err('RGS_BUSY', 'Try again.'));
      t.on('register.count_deletion', ok({ elements: 1, relations: 4, planning: 0, fields: 0 }));
    });
    const { target } = await toPreview(tr);
    expect(Array.from(part(target, 'gone')!.querySelectorAll('.ticks li')).map((l) => words(l.textContent))).toEqual(['Old CRM', 'Link: Old CRM → Sales']);
    expect(Array.from(target.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')).some((x) => x.checked)).toBe(false);
    await press('Import 1 item', target);
    expect(applied(tr).at(-1)).toMatchObject({ picks: picks() });

    // Ticked: the number is named before anything is deleted.
    await click(box(target, 'gone', id(711)));
    await click(box(target, 'deleted', id(713)));
    // The register counts the links of the item, which go with it.
    await press('Import 7 items', target);
    expect(tr.sentOf('register.count_deletion').at(-1)?.input).toMatchObject({ what: { scope: 'items', ids: [id(711)] } });
    const dialog = (): string => words(document.querySelector('[role="dialog"], [role="alertdialog"]')?.textContent);
    expect(dialog()).toContain('Deletes 1 item and 4 links from your draft.');
    expect(applied(tr)).toHaveLength(1);
    await press('Cancel', document.querySelector('[role="dialog"], [role="alertdialog"]')!);
    expect(applied(tr)).toHaveLength(1);
    await click(box(target, 'gone-all'));
    expect(box(target, 'gone', id(712)).checked).toBe(true);
    await press('Import 22 items', target);
    expect(dialog()).toContain('Deletes 3 items and 17 links from your draft.');
    await press('Import 22 items', document.querySelector('[role="dialog"], [role="alertdialog"]')!);
    expect(applied(tr).at(-1)).toMatchObject({ picks: picks({ delete_gone: 'all', bring_back: { these: [id(713)] } }) });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CI-4
  it('what does not come in is counted by kind', async () => {
    const refused = [{ external_id: 'a', name: 'A', reason: 'RGS_PARENT_LOOP' }, { external_id: 'b', name: 'B', reason: 'RGS_PARENT_LOOP' }];
    const none = (name: string) => ({ why: 'relation_has_no_place', name, count: 0 });
    const tr = transport((t) => t.on('register.leanix_read', read({ added: 1, refused, refused_total: 2, same_name: 7 }, [
      { why: 'type_has_no_place', name: 'Contract', count: 12 }, none('relA'), none('relB'), { why: 'type_not_in_leanix', name: 'Platform', count: 0 },
      { why: 'value_unknown', name: 'businessCriticality', count: 1 }, { why: 'shortened', name: 'description', count: 2 }, { why: 'parent_has_no_place', name: 'Interface', count: 3 }, { why: 'other_end_not_here', name: 'relC', count: 4 },
    ])));
    const { target } = await toPreview(tr);
    const not = part(target, 'not')!;
    expect(not.tagName).toBe('DETAILS');
    const said = words(not.textContent);
    for (const line of [
      '7 new items have the same name as an item you already have. They are added beside it.', 'Contract: 12 items. Your register has no such type.', 'Links of 2 other kinds, which your register does not have.',
      'Platform: your LeanIX workspace has no such type.', 'businessCriticality: 1 item has a value your register does not know.', 'description: 2 texts were too long and are shortened.',
      'Interface: 3 items are part of another in LeanIX.', 'relC: 4 links lead to items that are not here.', "2 items: An item can't sit under one of its own parts.",
    ]) expect(said).toContain(line);
    expect(said).not.toContain('relA');
  });

  // Scenario: Edge case — the shared register
  // spec: ordin-desktop/components/ScreensModule#SM-CI-1
  it('is offered after Import… on "Your draft" only, in a build that has LeanIX', async () => {
    const base = { register: 'R', connected: true, writes: true, changes: 0, others: 0, leanix: true };
    const acts = (tier: 'local' | 'shared') => registerEntries({ ...base, tier }).map((e) => e.act);
    expect(acts('local').join(' ')).toContain('import leanix export');
    expect(acts('shared')).not.toContain('leanix');
    const target = await draw(await appOn(transport(undefined, ['register'])));
    await press('More actions', target);
    expect(named('Import…', target)).toBeDefined();
    expect(named('Import from LeanIX…', target)).toBeUndefined();
  });

  // Scenario: Edge case — keyboard only
  // spec: ordin-desktop/components/ScreensModule#SM-CI-7
  it('everything is a control the keyboard reaches, and the focus follows each step', async () => {
    let answer: (value: unknown) => void = () => undefined;
    const tr = transport((t) => t.on('register.leanix_read', (() => new Promise((done) => (answer = done))) as never));
    const { target } = await open(tr);
    const heading = target.querySelector('#register-leanix-heading');
    const reachable = (): void => {
      for (const x of Array.from(page(target)!.querySelectorAll<HTMLElement>('button, input'))) {
        expect(x.tabIndex, x.outerHTML).toBeGreaterThanOrEqual(0);
        expect(words(x.closest('label')?.textContent ?? x.textContent) || words(x.getAttribute('aria-label')), x.outerHTML).not.toBe('');
      }
      // A folded part is opened by its own summary, which the keyboard reaches by itself.
      for (const x of Array.from(page(target)!.querySelectorAll('details'))) expect(x.firstElementChild?.tagName).toBe('SUMMARY');
      expect(page(target)!.querySelector('[onclick], [role="button"]')).toBeNull();
    };
    reachable();
    named('Read LeanIX', target)!.focus();
    await press('Read LeanIX', target);
    expect(main(target)).toBe('Stop');
    expect(document.activeElement).toBe(heading);
    answer(read({ added: 1, rows: [{ id: id(701), item_kind: 'element', name: 'Billing', change: 'added' }], conflicts: [CONFLICT], conflicts_total: 1, gone: [{ id: id(711), item_kind: 'element', name: 'Old' }], gone_elements: 1 }));
    await flush();
    expect(document.activeElement).toBe(heading);
    reachable();
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    await flush();
    expect(page(target)).toBeNull();
    expect(applied(tr)).toEqual([]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CI-3
  it('says how far it is, once for each kind to a screen reader, and stops when asked', async () => {
    let answer: (value: unknown) => void = () => undefined;
    const tr = transport((t) => {
      t.on('register.leanix_read', (() => new Promise((done) => (answer = done))) as never);
      t.on('register.leanix_progress', ok({ core_type: 'application', read: 500, total: 1_200 }));
      t.on('register.leanix_stop', () => {
        answer(err('LXI_STOPPED', 'Reading LeanIX was stopped. Nothing was changed.'));
        return ok({});
      });
    });
    const { target } = await open(tr);
    await click(box(target, 'type', 'interface'));
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    named('Read LeanIX', target)!.click();
    await flush();
    vi.advanceTimersByTime(1_000);
    await flush();
    expect(words(target.querySelector('[data-testid="leanix-progress"]')?.textContent)).toBe('Reading applications: 500 of 1,200');
    expect(words(page(target)?.querySelector('[role="status"]')?.textContent)).toBe('Reading applications');
    await press('Stop', target);
    expect(target.querySelector('.error-line')).toBeNull();
    expect(Array.from(target.querySelectorAll<HTMLInputElement>('input[name="type"]')).filter((x) => x.checked).map((x) => x.value)).toEqual(TYPES.slice(0, 3));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CI-3
  it('another tab in front leaves the read alone, and closing its tab stops it', async () => {
    const tr = transport((t) => t.on('register.leanix_read', (() => new Promise(() => undefined)) as never));
    const { app, target } = await toPreview(tr);
    await close(target);
    expect(tr.sentOf('register.leanix_stop')).toHaveLength(0);
    const back = await draw(app);
    expect(main(back)).toBe('Stop');
    app.screens.close(ScreenAreaState.scope(app.local.id, WORKSPACE), 'register');
    await close(back);
    expect(tr.sentOf('register.leanix_stop')).toHaveLength(1);
  });

  // Scenario: Edge case — a register kept in step
  // spec: ordin-desktop/components/ScreensModule#SM-CI-5
  it('says before the import what becomes of the changes in a shared register', async () => {
    const shared = (in_step: boolean) => ok({ changes: 0, conflicts: 0, team: null, shared_revision: null, last_pull: null, shared: { place: { kind: 'repository', repository: 'acme/architecture' }, access: 'read_write', as_of: null, in_step, left_out: 0, held: 0, newer: false, confirming: false } });
    for (const [inStep, said] of [[true, 'These changes then go to your team like the rest of the workspace.'], [false, 'Your team’s register does not change until you publish.']] as const) {
      const tr = transport((t) => {
        t.on('register.status', shared(inStep));
        t.on('register.check_shared', shared(inStep));
      });
      const { target } = await toPreview(tr);
      expect(words(target.querySelector('[data-testid="leanix-team"]')?.textContent)).toBe(said);
      expect(applied(tr)).toEqual([]);
      await press('Cancel', target);
      await close(target);
    }
  });

  // Scenario: Error path — the sign-in has ended
  // spec: ordin-desktop/components/ScreensModule#SM-CI-2
  it('sends the person to Settings › LeanIX when it is not signed in, and reads the choices again after', async () => {
    const tr = transport((t) => t.on('register.leanix_choices', choices({ needs_sign_in: true })));
    const { app, target } = await open(tr);
    expect(words(target.querySelector('[data-testid="leanix-barred"]')?.textContent)).toBe('Your LeanIX sign-in has ended. Sign in again in Settings › LeanIX.');
    expect(main(target)).toBe('Open Settings');
    await press('Open Settings', target);
    expect(app.screens.front(ScreenAreaState.scope(app.local.id, null))).toBe('settings:leanix');
    await close(target);
    tr.on('register.leanix_choices', choices());
    const back = await draw(app);
    expect(main(back)).toBe('Read LeanIX');

    // It can also end while reading, or not be connected at all.
    tr.on('register.leanix_read', err('LEANIX_SIGN_IN_NEEDED', 'Your LeanIX sign-in has ended.', { action: 'sign_in_again' }));
    await press('Read LeanIX', back);
    expect(main(back)).toBe('Open Settings');
    await press('Cancel', back);
    tr.on('register.leanix_choices', choices({ workspace: null }));
    await press('More actions', back);
    await press('Import from LeanIX…', back);
    expect(words(back.querySelector('[data-testid="leanix-barred"]')?.textContent)).toContain("LeanIX isn't connected.");
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CI-3
  it('any other refusal stands above the choices, which stay as they were', async () => {
    const tr = transport((t) => t.on('register.leanix_read', err('LXI_TOO_LARGE', 'This is more than Ordin can bring in at once. Choose fewer kinds of items.')));
    const { target } = await open(tr);
    await click(box(target, 'type', 'platform'));
    await press('Read LeanIX', target);
    expect(words(target.querySelector('.error-line')?.textContent)).toBe('This is more than Ordin can bring in at once. Choose fewer kinds of items.');
    expect(main(target)).toBe('Read LeanIX');
    expect(box(target, 'type', 'platform').checked).toBe(true);
  });

  // Scenario: Error path — the register changed since
  // spec: ordin-desktop/components/ScreensModule#SM-CI-5
  it('a register that changed since is read again with the same types', async () => {
    const stale = 'Your register has changed since this was read. Read it again to see what would change now.';
    const tr = transport((t) => t.on('register.leanix_apply', err('RGS_IMPORT_STALE', stale)));
    const { target } = await open(tr);
    await click(box(target, 'type', 'interface'));
    await press('Read LeanIX', target);
    await press('Import 2 items', target);
    expect(words(target.querySelector('.error-line')?.textContent)).toBe(stale);
    await press('Read LeanIX', target);
    const [first, second] = tr.sentOf('register.leanix_read').map((e) => e.input);
    expect(second).toEqual(first);
    expect(main(target)).toBe('Import 2 items');
  });
});
