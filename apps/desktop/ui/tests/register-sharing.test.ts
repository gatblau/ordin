// @vitest-environment happy-dom
// The register shared with a team, without a server (ScreensModule.md SM-RG-63 to SM-RG-68): connecting a
// place, news from the team, refusals, unread items, the offer in a team workspace, and the words.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { startApp } from '../src/lib/app/bootstrap';
import { i18n } from '../src/lib/i18n/fluent';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import OpenTeamWorkspaceDialog from '../src/lib/views/fixed/OpenTeamWorkspaceDialog.svelte';
import TeamRegisterOffer from '../src/lib/views/fixed/TeamRegisterOffer.svelte';
import { TeamController } from '../src/lib/views/fixed/team.svelte';
import { changeVerb } from '../src/lib/views/fixed/team-workspace.svelte';
import { momentWords } from '../src/lib/views/register/as-of';
import ChangeRegisterForm from '../src/lib/views/register/ChangeRegisterForm.svelte';
import ChangeSetReview from '../src/lib/views/register/ChangeSetReview.svelte';
import { registerAt } from '../src/lib/views/register/register-model';
import RegisterScreen from '../src/lib/views/register/RegisterScreen.svelte';
import ArchitectureRegister from '../src/lib/views/Settings/ArchitectureRegister.svelte';
import { err, FakeTransport, ok, R1_GROUPS, settle } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';
import { status as teamStatus, teamWs } from './team-workspace-support';

beforeAll(loadWindowCatalogue);

const id = (n: number): string => `01940c2e-7a51-7c3a-9a0e-${n.toString(16).padStart(12, '0')}`;
const WORKSPACE = id(50);
const AT = { in: 'main', workspace_id: WORKSPACE };
const NAMED = { in: 'named', register: id(60) };
const MINE = { id: id(60), name: 'My architecture', elements: 12, team: null, shared: null, main_of: [WORKSPACE] };
const PLACE = { host: 'github.com', repository: 'acme/architecture', branch: 'main', folder: 'architecture-register' };
const LABEL = 'acme/architecture › architecture-register';
const AS_OF = '2026-12-28T14:05:00.000Z';
const WHEN = (): string => words(momentWords(AS_OF));
const SHARED = { place: PLACE, label: LABEL, access: 'read_write', as_of: AS_OF, newer: false, left_out: 0, confirming: false, trouble: null };
const statusOf = (shared: Record<string, unknown> | null, more: Record<string, unknown> = {}) =>
  ok({ changes: 0, conflicts: 0, team: null, shared_revision: null, last_pull: null, shared: shared === null ? null : { ...SHARED, ...shared }, ...more });
const element = (n: number, state = 'edited') => ({
  element: { id: id(n), core_type: 'application', name: `Item ${n}`, status: 'active', criticality: 'none', lifecycle: [], tags: [], extra: {}, external_links: [], provenance: { source: 'local' } },
  meta: { state, base_revision: 3, version: 2 }, tier: 'local', revision: null,
});
const page = (items: unknown[]) => ok({ items, next_cursor: null });

function transport(extra: (t: FakeTransport) => void = () => undefined): FakeTransport {
  const t = new FakeTransport({ localGroups: [...R1_GROUPS, 'register', 'team_knowledge'] });
  t.on('register.status', statusOf(null));
  t.on('register.search', page([]));
  t.on('register.list_planning', page([]));
  t.on('register.get', (input) => ok({ element: element(Number.parseInt((input as { id: string }).id.slice(-4), 16)), relations: [] }));
  t.on('register.list', ok([MINE]));
  t.on('register.workspace', ok({ main: { id: MINE.id, name: MINE.name } }));
  t.on('register.field_use', ok([]));
  t.on('register.check_shared', () => t.replies.get('register.status') as never);
  t.on('team_knowledge.status', ok(teamStatus()));
  t.on('workspaces.list', ok([{ id: WORKSPACE, name: 'Payments', state: 'active' }]));
  extra(t);
  return t;
}

let drawn: { target: HTMLElement; part: ReturnType<typeof mount> }[] = [];
afterEach(() => {
  for (const d of drawn) {
    void unmount(d.part);
    d.target.remove();
  }
  drawn = [];
  document.body.innerHTML = '';
});
async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) {
    await settle();
    flushSync();
  }
}
async function draw(component: unknown, props: Record<string, unknown>, tr: FakeTransport) {
  const data = new Map<string, string>();
  const storage = { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v) };
  const app: AppContext = await startApp(tr, { document: null, storage, i18n });
  const target = document.createElement('div');
  document.body.appendChild(target);
  const handle = component === ChangeSetReview ? registerAt(app.local.handle, AT as never) : app.local.handle;
  const part = mount(component as Component<never>, { target, props: { handle, backend: app.local, ...props } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  drawn.push({ target, part });
  await flush();
  return { app, tr, target };
}
const words = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const named = (name: string, root: ParentNode = document): HTMLButtonElement | undefined =>
  Array.from(root.querySelectorAll('button')).find((b) => (words(b.textContent) || words(b.getAttribute('aria-label'))) === name);
const press = async (name: string, root: ParentNode = document): Promise<void> => {
  const button = named(name, root);
  expect(button, name).toBeDefined();
  button?.click();
  await flush();
};
const type = async (box: HTMLInputElement, value: string): Promise<void> => {
  box.value = value;
  box.dispatchEvent(new Event('input', { bubbles: true }));
  await flush();
};

describe('Sharing with your team (SM-RG-63)', () => {
  const settings = async (tr: FakeTransport, more: Record<string, unknown> = {}) => {
    const got = await draw(ArchitectureRegister, { onservers: () => undefined, ...more }, tr);
    got.target.querySelector<HTMLButtonElement>('tr[data-register] th button')?.click();
    await flush();
    const part = (): HTMLElement => got.target.querySelector('[data-testid="register-sharing"]') as HTMLElement;
    return { ...got, part, field: () => part().querySelector('[data-field="address"]') as HTMLInputElement };
  };
  const look = (more: Record<string, unknown> = {}) => ok({ place: PLACE, label: LABEL, access: 'read_write', holds: null, used_by: null, ...more });

  // Scenario: Happy path — connecting to an empty place
  // spec: ordin-desktop/components/ScreensModule#SM-RG-63
  it('looks before it connects, by the keyboard alone, and says where the register is shared', async () => {
    const tr = transport((t) => {
      t.on('register.look_at_folder', look());
      t.on('register.connect_folder', () => {
        t.on('register.status', statusOf({ as_of: null }));
        return statusOf({ as_of: null });
      });
    });
    const { part, field } = await settings(tr);
    expect(words(part().textContent)).toContain('This register is on this computer only.');
    await press('Share with your team…', part());
    expect(document.activeElement).toBe(field());
    await type(field(), 'https://github.com/acme/architecture');
    expect(named('Connect', part())?.disabled).toBe(true);
    field().dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
    await flush();
    expect(tr.sentOf('register.look_at_folder')[0]?.input).toEqual({ address: 'https://github.com/acme/architecture' });
    expect(words(part().querySelector('[data-testid="register-look"]')?.textContent)).toBe('acme/architecture holds no register yet. Yours will be there when you publish.');
    expect(tr.sentOf('register.connect_folder')).toHaveLength(0);
    // Another address has to be looked at again.
    await type(field(), 'https://github.com/acme/other');
    expect(named('Connect', part())?.disabled).toBe(true);
    await type(field(), 'https://github.com/acme/architecture');
    await press('Look', part());
    await press('Connect', part());
    expect(tr.sentOf('register.connect_folder')[0]?.input).toEqual({ at: NAMED, address: 'https://github.com/acme/architecture', offer_in: [] });
    expect(words(part().textContent)).toContain(`Shared in ${LABEL}. Not published yet.`);
    expect(document.activeElement).toBe(part().querySelector('h5'));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-63
  it('says what the place holds, and gives no way on where there is none', async () => {
    const holds = { shared_id: id(90), name: 'Payments programme', items: 214 };
    const answers = [
      [look({ holds }), 'This place holds the register Payments programme, with 214 items. You will get them. Your own 12 items stay, for you to publish.', false],
      [look({ holds, access: 'read_only' }), 'This place holds the register Payments programme, with 214 items. You can read it and not change it.', false],
      [look({ holds, used_by: { ...MINE, id: id(61), name: 'Group standards' } }), 'Your register “Group standards” already uses this place.', true],
      [look({ access: 'read_only' }), "You can read your team's register and not change it.", true],
    ] as const;
    for (const [answer, says, barred] of answers) {
      const { part, field } = await settings(transport((t) => t.on('register.look_at_folder', answer as never)));
      await press('Share with your team…', part());
      await type(field(), 'https://github.com/acme/architecture');
      await press('Look', part());
      expect(words(part().querySelector('[data-testid="register-look"]')?.textContent)).toContain(says);
      expect(named('Connect', part())?.disabled).toBe(barred);
    }
  });

  // Scenario: Error path — no access
  // spec: ordin-desktop/components/ScreensModule#SM-RG-63
  it('says under the field why a place cannot be looked at, and offers the sign-in when that is why', async () => {
    let signIns = 0;
    const tr = transport((t) => t.on('register.look_at_folder', err('RGS_SHARED_NO_ACCESS', 'You cannot open this repository.')));
    const { part, field } = await settings(tr, { onsignin: () => (signIns += 1) });
    await press('Share with your team…', part());
    await type(field(), 'https://github.com/acme/architecture');
    await press('Look', part());
    const said = part().querySelector(`#${field().getAttribute('aria-describedby')?.split(' ')[1] ?? ''}`);
    expect(words(said?.textContent)).toContain('You cannot open this repository.');
    expect(named('Connect', part())?.disabled).toBe(true);
    expect(field().value).toBe('https://github.com/acme/architecture');
    tr.on('register.look_at_folder', { kind: 'err', error: { code: 'RGS_SHARED_SIGN_IN', message: 'Sign in again.', action: 'sign_in_again' } } as never);
    await press('Look', part());
    await press('Sign in', part());
    expect(signIns).toBe(1);
  });

  // Scenario: Error path — the address of a folder
  // spec: ordin-desktop/components/ScreensModule#SM-RG-63
  it('asks for a repository, and refuses the address of a folder', async () => {
    const refusal = 'Ordin cannot use this address. Give the address of a repository on GitHub or GitLab, not of a folder in it.';
    const { part, field } = await settings(transport((t) => t.on('register.look_at_folder', err('RGS_SHARED_ADDRESS', refusal))));
    await press('Share with your team…', part());
    expect(words(part().textContent)).toContain('One repository holds one shared register');
    await type(field(), 'https://github.com/acme/architecture/tree/main/docs');
    await press('Look', part());
    expect(words(part().textContent)).toContain(refusal);
    expect(named('Connect', part())?.disabled).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-63
  it('offers the repositories of the team workspaces that use it, and to name it there', async () => {
    const binding = { folder: 'knowledge', host: 'github.com', repository: 'acme/payments', access: 'read_write' };
    const tr = transport((t) => {
      t.on('team_knowledge.status', ok(teamStatus({ binding, team_workspace: teamWs() })));
      t.on('register.look_at_folder', look());
      t.on('register.connect_folder', statusOf({}));
    });
    const { app, part, field } = await settings(tr);
    const name = app.local.workspaces.find((w) => w.id === WORKSPACE)?.name;
    expect(name).toBeDefined();
    await press('Share with your team…', part());
    await press('acme/payments', part());
    expect(field().value).toBe('https://github.com/acme/payments');
    const tick = part().querySelector<HTMLInputElement>('input[type="checkbox"]');
    expect(tick?.checked).toBe(true);
    expect(words(tick?.closest('label')?.textContent)).toBe(`Offer it to people who open ${name ?? ''}`);
    await press('Look', part());
    await press('Connect', part());
    expect(tr.sentOf('register.connect_folder')[0]?.input).toMatchObject({ offer_in: [WORKSPACE] });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-63
  it('shows the date and the access, names the place in the table, and stops only when asked twice', async () => {
    const tr = transport((t) => {
      t.on('register.list', ok([{ ...MINE, shared: LABEL }]));
      t.on('register.status', statusOf({ access: 'read_only' }));
      t.on('register.stop_sharing', () => {
        t.on('register.status', statusOf(null));
        return statusOf(null);
      });
    });
    const { target, part } = await settings(tr);
    expect(words(target.querySelector('tr[data-register]')?.textContent)).toContain(LABEL);
    expect(words(part().textContent)).toContain(`Shared in ${LABEL}. As of ${WHEN()}. You can read it and not change it.`);
    part().querySelector<HTMLButtonElement>('[aria-haspopup="menu"]')?.click();
    await flush();
    await press('Stop sharing…', part());
    expect(tr.sentOf('register.stop_sharing')).toHaveLength(0);
    const dialog = document.querySelector('[role="dialog"]') as HTMLElement;
    expect(words(dialog.textContent)).toContain("Stop sharing My architecture? It stays on this computer with all its items. Your team's register stays as it is.");
    await press('Stop sharing', dialog);
    expect(tr.sentOf('register.stop_sharing')[0]?.input).toEqual({ at: NAMED });
    expect(words(part().textContent)).toContain('This register is on this computer only.');
  });

  // Scenario: Edge case — a default build
  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  it('has no word about a team server', async () => {
    const { target } = await settings(transport());
    expect(words(target.textContent)).not.toMatch(/server/i);
  });
});

describe('the shared register on the architecture screens (SM-RG-64, SM-RG-65, SM-RG-67)', () => {
  const screen = (tr: FakeTransport, instance: string | null = null) => draw(RegisterScreen, { workspaceId: WORKSPACE, instance }, tr);
  const menu = async (target: HTMLElement): Promise<string[]> => {
    target.querySelector<HTMLButtonElement>('.menu-host > button')?.click();
    await flush();
    return Array.from(target.querySelectorAll('.menu-host [role="menuitem"]')).map((b) => words(b.textContent));
  };

  // spec: ordin-desktop/components/ScreensModule#SM-RG-64
  it('names the shared tier by its date, and offers to publish only to who may', async () => {
    const mine = await screen(transport((t) => t.on('register.status', statusOf({}, { changes: 2 }))));
    expect(Array.from(mine.target.querySelectorAll('.tier-switch option')).map((o) => words(o.textContent))).toEqual(['Your draft', `Shared, as of ${WHEN()}`]);
    expect(named('Publish', mine.target)).toBeDefined();
    expect(await menu(mine.target)).toEqual(expect.arrayContaining(['Publish…', "Get your team's changes"]));
    const select = mine.target.querySelector('.tier-switch select') as HTMLSelectElement;
    select.value = 'shared';
    select.dispatchEvent(new Event('change', { bubbles: true }));
    await flush();
    expect(words(mine.target.querySelector('[data-testid="widget-tier"]')?.textContent)).toBe(`Shared, as of ${WHEN()}`);
    const reader = await screen(transport((t) => t.on('register.status', statusOf({ access: 'read_only' }, { changes: 2 }))));
    expect(named('Publish', reader.target)).toBeUndefined();
    const offered = await menu(reader.target);
    expect(offered).toContain("Get your team's changes");
    expect(offered).not.toContain('Publish…');
  });

  // Scenario: Edge case — news while a screen is open
  // spec: ordin-desktop/components/ScreensModule#SM-RG-65
  it('asks for news when it opens and every five minutes, shows it, and takes nothing in unasked', async () => {
    const tr = transport((t) => {
      t.on('register.status', statusOf({}));
      t.on('register.pull', () => {
        t.on('register.status', statusOf({}));
        return ok({ updated: 1, new_conflicts: 0, revision: 2 });
      });
    });
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    try {
      const { target } = await screen(tr);
      expect(tr.sentOf('register.check_shared')).toHaveLength(1);
      tr.on('register.status', statusOf({ newer: true }));
      vi.advanceTimersByTime(5 * 60_000);
      await flush();
      expect(tr.sentOf('register.check_shared')).toHaveLength(2);
      expect(words(target.querySelector('[data-testid="register-news"]')?.textContent)).toBe('Your team has published changes. Get them');
      expect(tr.sentOf('register.pull')).toHaveLength(0);
      const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
      vi.advanceTimersByTime(5 * 60_000);
      await flush();
      expect(tr.sentOf('register.check_shared')).toHaveLength(2);
      hidden.mockRestore();
      await press('Get them', target);
      expect(tr.sentOf('register.pull')).toHaveLength(1);
      expect(words(target.querySelector('[data-testid="register-news"]')?.textContent)).toBe('');
    } finally {
      vi.useRealTimers();
    }
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-65
  it('says what failed once, lets the draft be used, and tries again', async () => {
    const tr = transport((t) => {
      t.on('register.status', statusOf({ trouble: 'RGS_SHARED_UNREACHABLE', confirming: true }));
      t.on('register.search', page([element(1)]));
    });
    const { target } = await screen(tr);
    expect(words(target.textContent)).toContain("Your team's register can't be reached just now.");
    expect(words(target.textContent)).toContain('Ordin is finding out whether your last changes arrived.');
    expect(target.querySelectorAll('.list tbody tr')).toHaveLength(1);
    tr.on('register.status', statusOf({}));
    await press('Try again', target);
    expect(tr.sentOf('register.check_shared')).toHaveLength(2);
    expect(target.querySelector('.error-line')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-67
  it('opens the list of what could not be read, by name or by file', async () => {
    const tr = transport((t) => {
      t.on('register.status', statusOf({ left_out: 2 }));
      t.on('register.left_out', ok([{ code: 'RGS_FILE_UNREADABLE', name: 'Ledger', path: `elements/01/${id(1)}.json` }, { code: 'RGS_FILE_TOO_LARGE', name: null, path: 'elements/02/two.json' }]));
    });
    const { target } = await screen(tr);
    await press('2 shared items could not be read.', target);
    const list = target.querySelector('[data-testid="unread-items"]') as HTMLElement;
    expect(document.activeElement).toBe(list.querySelector('h3'));
    const cells = Array.from(list.querySelectorAll('tbody tr')).map((r) => Array.from(r.children).map((c) => words(c.textContent)));
    expect(cells).toEqual([['Ledger', 'Its file cannot be read.'], ['elements/02/two.json', 'Its file is larger than Ordin reads.']]);
    expect(words(list.textContent)).toContain('Their last good version is kept where there is one.');
    await press('Back to Architecture', target);
    expect(target.querySelector('[data-widget="element-list"]')).not.toBeNull();
  });
});

describe('a publish that is refused (SM-RG-66)', () => {
  const publish = async (target: HTMLElement): Promise<void> => {
    await type(target.querySelector('.message input') as HTMLInputElement, 'New links');
    target.querySelector<HTMLButtonElement>('[data-default="true"]')?.click();
    await flush();
  };

  // Scenario: Error path — a conflict
  // spec: ordin-desktop/components/ScreensModule#SM-RG-66
  it('names the items the team changed, leads to their choices, and publishes again when they are settled', async () => {
    let state = 'edited';
    const tr = transport((t) => {
      t.on('register.status', statusOf({}));
      t.on('register.search', (input) => page((input as { states: string[] }).states.length === 1 && state !== 'conflicting' ? [] : [element(1, state)]));
      t.on('register.get', () => ok({ element: element(1, state), relations: [], ...(state === 'conflicting' ? { conflict: { theirs: null, theirs_revision: 4, fields: ['deleted'] } } : {}) }));
      t.on('register.publish', () => {
        state = 'conflicting';
        return ok({ outcome: 'refused', conflicts: [id(1)], problems: [] });
      });
      t.on('register.resolve', () => {
        state = 'edited';
        return ok({ element: element(1), relations: [] });
      });
    });
    const { target } = await draw(ChangeSetReview, { tier: 'local' }, tr);
    await publish(target);
    const refused = target.querySelector('.refused') as HTMLElement;
    expect(words(refused.querySelector('p')?.textContent)).toBe('1 item was changed by your team since you last got it. Nothing was published.');
    expect(target.querySelector('[data-default="true"]')).toBeNull();
    await press('Item 1', refused);
    expect(words(document.activeElement?.textContent)).toBe('Keep mine');
    expect(named('Remove it here too', target)).toBeDefined();
    await press('Keep mine', target);
    expect(target.querySelector('.refused')).toBeNull();
    expect(target.querySelector('[data-default="true"]')).not.toBeNull();
    expect((target.querySelector('.message input') as HTMLInputElement).value).toBe('New links');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-66
  it('names each item that breaks a rule with its sentence, and opens it', async () => {
    const opened: unknown[] = [];
    const target1 = { kind: 'target', id: id(70), name: 'Payments 2027', status: 'active', state: 'draft', objectives: [], leads_to: [] };
    const tr = transport((t) => {
      t.on('register.status', statusOf({ left_out: 1 }));
      t.on('register.left_out', ok([{ code: 'RGS_FILE_UNREADABLE', name: 'Item 1', path: `elements/01/${id(1)}.json` }]));
      t.on('register.search', (input) => page((input as { states: string[] }).states.length === 1 ? [] : [element(1)]));
      t.on('register.list_planning', (input) => page((input as { kind: string }).kind === 'target' ? [{ record: target1, meta: { state: 'edited', base_revision: 1, version: 2 }, tier: 'local', revision: null }] : []));
      t.on('register.publish', ok({ outcome: 'refused', conflicts: [], problems: [{ id: id(1), name: 'Item 1', code: 'RGS_PARENT_LOOP' }, { id: id(70), name: 'Payments 2027', code: 'RGS_STAGE_LOOP' }] }));
    });
    const { target } = await draw(ChangeSetReview, { tier: 'local', onopen: (one: string) => opened.push(one), onrecord: (view: string, one: string) => opened.push([view, one]) }, tr);
    expect(words(target.querySelector(`[data-change="${id(1)}"]`)?.textContent)).toContain('The shared copy cannot be read. Yours takes its place.');
    await publish(target);
    const refused = target.querySelector('.refused') as HTMLElement;
    expect(words(refused.textContent)).toContain('Nothing was published, because of these items:');
    expect(words(refused.textContent)).not.toContain('error-');
    await press('Item 1', refused);
    await press('Payments 2027', refused);
    expect(opened).toEqual([id(1), ['targets', id(70)]]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-66
  it('keeps what was chosen when the place is busy', async () => {
    const tr = transport((t) => {
      t.on('register.search', (input) => page((input as { states: string[] }).states.length === 1 ? [] : [element(1), element(2)]));
      t.on('register.publish', err('RGS_SHARED_BUSY', 'Others are publishing at the same moment.'));
    });
    const { target } = await draw(ChangeSetReview, { tier: 'local' }, tr);
    target.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')[1]?.click();
    await flush();
    await publish(target);
    expect(words(target.textContent)).toContain('Others are publishing at the same moment.');
    expect(Array.from(target.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')).map((b) => b.checked)).toEqual([true, false]);
    expect(named('Publish 1 change', target)?.disabled).toBe(false);
  });
});

describe('the offer in a team workspace (SM-RG-68)', () => {
  // Scenario: Happy path — using the team's register
  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  it('uses the register on request, saying which one it replaces, and opens its list', async () => {
    let answered = 0;
    const tr = transport((t) => {
      t.on('team_knowledge.accept_register', ok({ ...MINE, id: id(61), name: 'Payments programme' }));
      t.on('workspaces.functions', ok([{ function: 'architecture', shown: true }]));
    });
    const { app, target } = await draw(TeamRegisterOffer, { workspaceId: WORKSPACE, name: 'Payments programme', onanswered: () => (answered += 1) }, tr);
    expect(words(target.textContent)).toContain('Your team shares an architecture register here: Payments programme. This workspace uses My architecture. It will use Payments programme instead. My architecture stays, in Settings.');
    const opened = vi.spyOn(app.screens, 'open');
    await press('Use it', target);
    expect(tr.sentOf('team_knowledge.accept_register')[0]?.input).toEqual({ ws: WORKSPACE });
    expect(answered).toBe(1);
    expect(opened.mock.calls.map((c) => c[1])).toEqual(['register']);
    expect(tr.sentOf('workspaces.functions').length).toBeGreaterThan(0);
  });

  // Scenario: Edge case — not now
  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  it('takes the line away on Not now, and Change register… still lists the register', async () => {
    let answered = 0;
    const named2 = { name: 'Payments programme', place: PLACE, changed_by: 'asha', changed_at: AS_OF };
    const tr = transport((t) => {
      t.on('team_knowledge.decline_register', ok({}));
      t.on('team_knowledge.accept_register', ok({ ...MINE, id: id(61) }));
      t.on('team_knowledge.status', ok(teamStatus({ team_workspace: teamWs({ register: named2, register_offered: false }) })));
    });
    const offer = await draw(TeamRegisterOffer, { workspaceId: WORKSPACE, name: 'Payments programme', onanswered: () => (answered += 1) }, tr);
    await press('Not now', offer.target);
    expect(tr.sentOf('team_knowledge.decline_register')[0]?.input).toEqual({ ws: WORKSPACE });
    expect(answered).toBe(1);
    const { target } = await draw(ChangeRegisterForm, { workspaceId: WORKSPACE, workspaces: [], registers: [MINE], used: MINE, onclose: () => undefined, onsaved: () => undefined }, tr);
    const choice = Array.from(target.querySelectorAll('label')).find((l) => words(l.textContent).includes('Shared in this workspace'));
    expect(words(choice?.textContent)).toContain('Payments programme');
    choice?.querySelector('input')?.click();
    await flush();
    target.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await flush();
    expect(tr.sentOf('team_knowledge.accept_register')).toHaveLength(1);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  it('keeps the line and says why when the register cannot be used', async () => {
    let answered = 0;
    const tr = transport((t) => t.on('team_knowledge.accept_register', err('RGS_SHARED_UNREACHABLE', "Your team's register can't be reached just now.")));
    const { target } = await draw(TeamRegisterOffer, { workspaceId: WORKSPACE, name: 'Payments programme', onanswered: () => (answered += 1) }, tr);
    await press('Use it', target);
    expect(answered).toBe(0);
    expect(words(target.textContent)).toContain("Your team's register can't be reached just now.");
    expect(named('Use it', target)?.disabled).toBe(false);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  it('the preview of a team workspace names its register and asks nothing', async () => {
    const preview = { agents: [], folder_name: 'knowledge', knowledge: { new_facts: 0, new_pages: 0 }, name: 'Payments', name_in_use: false, places: [], register: 'Payments programme', results: 'here' };
    const tr = transport((t) => t.on('team_knowledge.workspace_open_preview', ok(preview)));
    const { target } = await draw(OpenTeamWorkspaceDialog, { onopened: () => undefined, onclose: () => undefined }, tr);
    await type(target.querySelector('input[type="text"]') as HTMLInputElement, 'https://github.com/acme/payments');
    target.querySelector('form')?.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    await flush();
    expect(words(target.querySelector('.preview')?.textContent)).toContain('Architecture register: Payments programme');
    expect(words(target.textContent)).not.toMatch(/server/i);
  });
});

describe('the words (SM-RG-68, Rules)', () => {
  const CATALOGUES = join(import.meta.dirname, '../../../../crates/ordin-localisation/catalogues');
  const text = (locale: string, file: string): [string, string][] => {
    const out: [string, string][] = [];
    for (const line of readFileSync(join(CATALOGUES, locale, `${file}.ftl`), 'utf8').split('\n')) {
      const start = /^([a-z][a-z0-9-]*) =(.*)$/.exec(line);
      if (start !== null) out.push([start[1] ?? '', start[2] ?? '']);
      else if (/^\s/.test(line) && out.length > 0) (out[out.length - 1] as [string, string])[1] += ` ${line.trim()}`;
    }
    return out;
  };
  /** Words of Git, and of a firm, that a person must not meet; each language's usual ones, beside the English. */
  const ENGLISH = 'branch(?:es)?|commit(?:s|ted)?|push(?:es|ed)?|pull(?:s|ed)?|merg(?:e|es|ed|ing)|rebas\\w*|clon(?:e|es|ed|ing)|fetch(?:es|ed)?|revisions?';
  const WORDS: Record<string, string> = {
    'en-GB': `${ENGLISH}|compan(?:y|ies)`,
    'de-DE': `${ENGLISH}|zweige?|zusammenf[üu]hr\\w*|klon\\w*|revision(?:en)?|firma|unternehmen`,
    'es-ES': `${ENGLISH}|ramas?|confirmaci[óo]n(?:es)?|fusi[óo]n\\w*|clon(?:ar|a|ado)|revisi[óo]n(?:es)?|empresas?`,
    'fr-FR': `${ENGLISH}|branches?|fusionn?\\w*|clon(?:er|age)|r[ée]visions?|entreprises?|soci[ée]t[ée]s?`,
  };

  // Scenario: Edge case — the words
  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  it.each(Object.keys(WORDS))('no text of the register uses a word of Git or names a company in %s', (locale) => {
    const banned = new RegExp(`(?<![\\p{L}])(?:${WORDS[locale] ?? ''})(?![\\p{L}])`, 'iu');
    const all = [...text(locale, 'screens-register'), ...text(locale, 'errors-register'), ...text(locale, 'screens-fixed').filter(([key]) => key.includes('register'))];
    expect(all.length).toBeGreaterThan(300);
    expect(all.filter(([, value]) => banned.test(value.replace(/\{[^}]*\}/g, '')))).toEqual([]);
  });

  // spec: ordin-desktop/components/TeamKnowledgeService#TW-RG-3
  it('says who changed the register of a workspace', () => {
    expect(changeVerb('register_changed')).toBe('changed which architecture register the workspace uses');
  });
});

describe('A team workspace shares in its own repository (SM-RG-73)', () => {
  const team = (more: Record<string, unknown> = {}, binding: Record<string, unknown> = {}) =>
    ok(teamStatus({ team_workspace: teamWs({ register: null, ...more }), binding: { host: 'github.com', repository: 'acme/payments', branch: 'main', folder: '', access: 'read_write', source_link_id: id(9), ...binding } }));
  const OWN = { host: 'github.com', repository: 'acme/payments', branch: 'main', folder: 'architecture-register' };
  const look = (more: Record<string, unknown> = {}) => ok({ place: OWN, label: 'acme/payments › architecture-register', access: 'read_write', holds: null, used_by: null, ...more });
  const open = (tr: FakeTransport) => draw(RegisterScreen, { workspaceId: WORKSPACE, instance: null }, tr);
  const line = (target: HTMLElement) => target.querySelector('[data-testid="only-here"]');

  // Scenario: Happy path — shared without an address
  // spec: ordin-desktop/components/ScreensModule#SM-RG-73
  it('says that the team sees nothing, shares without an address, and then says that the changes are on their way', async () => {
    const tr = transport((t) => {
      t.on('team_knowledge.status', team());
      t.on('register.status', statusOf(null, { changes: 3 }));
      t.on('register.look_at_folder', look());
      t.on('register.connect_folder', () => {
        t.on('register.status', statusOf({ as_of: null, in_step: true }, { changes: 3 }));
        return statusOf({ as_of: null, in_step: true }, { changes: 3 });
      });
    });
    const { target } = await open(tr);
    expect(words(line(target)?.textContent)).toBe('Only on this computer. Your team cannot see it. Share with your team…');
    await press('Share with your team…', line(target) as HTMLElement);
    expect(target.querySelector('input[data-field="address"]')).toBeNull();
    expect(words(target.querySelector('.planning-form')?.textContent)).toContain('It will be kept in acme/payments, the repository of this team workspace, and in step with your team');
    expect(tr.sentOf('register.look_at_folder')[0]?.input).toEqual({ address: 'https://github.com/acme/payments' });
    expect(tr.sentOf('register.connect_folder')).toHaveLength(0);
    await press('Share', target);
    expect(tr.sentOf('register.connect_folder').map((e) => e.input)).toEqual([{ at: AT, address: 'https://github.com/acme/payments', offer_in: [WORKSPACE] }]);
    expect(line(target)).toBeNull();
    expect(target.querySelector('.planning-form')).toBeNull();
    expect(tr.sentOf('register.publish')).toHaveLength(0);
    expect(words(target.querySelector('[data-testid="in-step"]')?.textContent)).toBe('3 changes are on their way to your team.');
  });

  // Scenarios: Happy path — nothing to publish or to get; Edge cases — newer items, and changes that cannot go
  // spec: ordin-desktop/components/ScreensModule#SM-RG-75
  it('has no Publish and no Get while Ordin keeps it in step', async () => {
    const tr = transport((t) => {
      t.on('team_knowledge.status', team({ register: { place: OWN, name: 'Payments', changed_by: 'sam', changed_at: AS_OF } }));
      t.on('register.status', statusOf({ in_step: true }, { changes: 1 }));
    });
    const { target } = await open(tr);
    expect(words(target.querySelector('[data-testid="in-step"]')?.textContent)).toBe('1 change is on its way to your team.');
    expect(named('Publish…', target)).toBeUndefined();
    target.querySelector<HTMLButtonElement>('.screen-header [aria-haspopup="menu"]')?.click();
    await flush();
    const menu = words(target.querySelector('.screen-header [role="menu"]')?.textContent);
    expect(menu).not.toContain('Publish');
    expect(menu).not.toContain('Get the latest');

    const newer = transport((t) => {
      t.on('team_knowledge.status', team());
      t.on('register.status', statusOf({ in_step: true }));
      t.on('register.check_shared', () => {
        t.on('register.status', statusOf({ in_step: true, newer: true }));
        return statusOf({ in_step: true, newer: true });
      });
      t.on('register.pull', () => {
        t.on('register.status', statusOf({ in_step: true }));
        return ok({ updated: 1, new_conflicts: 0, revision: 4, left_out: 0 });
      });
    });
    await open(newer);
    await flush();
    expect(newer.sentOf('register.pull')).toHaveLength(1);

    const held = await open(transport((t) => {
      t.on('team_knowledge.status', team());
      t.on('register.status', statusOf({ in_step: true, held: 2 }, { changes: 2 }));
    }));
    const says = held.target.querySelector('[data-testid="in-step"]') as HTMLElement;
    expect(words(says.textContent)).toBe('2 changes could not go to your team. See which');
    await press('See which', says);
    expect(held.target.querySelector('[data-testid="in-step"]')).toBeNull();
  });

  // Scenarios: Edge cases — not a team workspace, only reading, the team has one already
  // spec: ordin-desktop/components/ScreensModule#SM-RG-73
  it('offers it only where this person can share it', async () => {
    for (const answer of [
      ok(teamStatus()),
      team({}, { access: 'read_only' }),
      team({ register: { place: PLACE, name: 'Theirs', changed_by: 'sam', changed_at: AS_OF } }),
    ]) {
      const { target } = await open(transport((t) => t.on('team_knowledge.status', answer)));
      expect(line(target)).toBeNull();
      target.querySelector<HTMLButtonElement>('.screen-header [aria-haspopup="menu"]')?.click();
      await flush();
      expect(target.querySelector('.screen-header [role="menu"]')).not.toBeNull();
      expect(named('Share with your team…', target)).toBeUndefined();
    }
  });

  // Scenario: Error path — the place is used by another register
  // spec: ordin-desktop/components/ScreensModule#SM-RG-73
  it('says why it cannot be shared, and a refusal can be tried again', async () => {
    const tr = transport((t) => {
      t.on('team_knowledge.status', team());
      t.on('register.look_at_folder', err('RGS_SHARED_UNREACHABLE', 'Not reached.', { action: 'try_again' }));
    });
    const { target } = await open(tr);
    await press('Share with your team…', line(target) as HTMLElement);
    expect(target.querySelector('.planning-form .error-line')).not.toBeNull();
    expect(named('Share', target)?.disabled).toBe(true);
    tr.on('register.look_at_folder', look({ used_by: { id: id(61), name: 'Risk' } }));
    await press('Try again', target);
    expect(words(target.querySelector('[data-testid="team-look"]')?.textContent)).toContain('Risk');
    expect(named('Share', target)?.disabled).toBe(true);
  });

  // Scenarios: Happy path — Ordin shares it; and the count of what the team cannot see
  // spec: ordin-desktop/components/ScreensModule#SM-RG-74
  it('asks nothing while Ordin connects it, and then counts what is not published', async () => {
    const tr = transport((t) => {
      t.on('team_knowledge.status', team({ register_waits: true }));
      t.on('register.status', statusOf(null, { changes: 3 }));
    });
    const { target } = await open(tr);
    expect(words(line(target)?.textContent)).toBe('Only on this computer for now. Ordin is connecting it to your team’s repository.');
    expect(line(target)?.querySelector('button')).toBeNull();
    target.querySelector<HTMLButtonElement>('.screen-header [aria-haspopup="menu"]')?.click();
    await flush();
    expect(named('Share with your team…', target)).toBeUndefined();

    tr.on('register.status', statusOf({ as_of: null }, { changes: 3 }));
    const later = await open(tr);
    expect(line(later.target)).toBeNull();
    const unseen = later.target.querySelector('[data-testid="unseen"]') as HTMLElement;
    expect(words(unseen.textContent)).toBe('3 changes your team can’t see yet. Publish…');
    await press('Publish…', unseen);
    expect(later.target.querySelector('[data-testid="unseen"]')).toBeNull();
    expect(tr.sentOf('register.publish')).toHaveLength(0);
  });

  // Scenario: Edge case — another workspace uses it too
  // spec: ordin-desktop/components/ScreensModule#SM-RG-74
  it('says which other workspaces use it before it is shared', async () => {
    const tr = transport((t) => {
      t.on('team_knowledge.status', team());
      t.on('register.list', ok([{ ...MINE, main_of: [WORKSPACE, id(77)] }]));
      t.on('register.look_at_folder', look());
    });
    const { target } = await open(tr);
    await press('Share with your team…', line(target) as HTMLElement);
    expect(words(target.querySelector('.planning-form')?.textContent)).toContain('It is also used in 1 workspace that is archived or in the bin. Your team will see everything in it');
  });

  // Scenarios: the share window says whether the architecture goes with the workspace
  // spec: ordin-desktop/components/ScreensModule#SM-RG-74
  it('the controller says whether the architecture goes with the workspace', async () => {
    const goes = async (main_of: string[], shown = true, used = true) => {
      const tr = transport((t) => {
        t.on('workspaces.functions', ok([{ function: 'architecture', shown, in_use: false }]));
        t.on('register.workspace', ok({ main: used ? { id: MINE.id, name: MINE.name } : null }));
        t.on('register.list', ok([{ ...MINE, shared: undefined, team: null, main_of }]));
      });
      const app = await startApp(tr, { document: null, storage: { getItem: () => null, setItem: () => undefined }, i18n });
      return new TeamController(app.local.handle, WORKSPACE).architectureGoes();
    };
    expect(await goes([WORKSPACE])).toBe(true);
    expect(await goes([WORKSPACE, id(77)])).toBe(false);
    expect(await goes([WORKSPACE], false)).toBeNull();
    expect(await goes([WORKSPACE], true, false)).toBeNull();
  });
});
