// @vitest-environment happy-dom
// Team workspaces through a team server (ScreensModule.md, *Team workspaces through a team server*, SM-TSV-1
// to SM-TSV-3): the share choice, the workspace's details and its move, and where team servers are listed.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import type { CommandEnvelope } from '../src/lib/backend/backend';
import { APP_KEY, type AppContext } from '../src/lib/shell/context';
import SideRail from '../src/lib/shell/SideRail.svelte';
import WorkspaceTree from '../src/lib/shell/WorkspaceTree.svelte';
import { moveOffer, repositoryCarrier, type TeamOnServer } from '../src/lib/views/fixed/team-servers.svelte';
import Servers from '../src/lib/views/Settings/Servers.svelte';
import type { FakeTransport } from './support/fake-backend';
import { err, hello, LOCAL, ok, SERVER, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';
import { WS } from './fixed-support';
import { status, TEAM_GROUPS, teamWs } from './team-workspace-support';

beforeAll(loadWindowCatalogue);
let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const page = (): string => clean(document.body.textContent);
async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}
const named = (label: string): HTMLButtonElement | undefined => [...document.querySelectorAll('button')].filter((b) => (clean(b.textContent) || clean(b.getAttribute('aria-label'))) === label).pop();
async function press(label: string): Promise<void> {
  expect(named(label), `a button named ${label}`).toBeDefined();
  named(label)?.click();
  await flush();
}
async function choose(select: HTMLSelectElement, label: string): Promise<void> {
  const option = [...select.options].find((o) => clean(o.textContent) === label);
  expect(option, `an option named ${label}`).toBeDefined();
  select.value = (option as HTMLOptionElement).value;
  select.dispatchEvent(new Event('change', { bubbles: true }));
  await flush();
}

const PAYMENTS = uid('t-pay');
const PLATFORM = uid('t-plat');
const CARRIED = uid('ws-there');
const mine = (role: string) => [
  { team_id: PAYMENTS, name: 'Payments', role, functions: ['workspace', 'memory'], revision: 4 },
  { team_id: PLATFORM, name: 'Platform', role: 'reader', functions: ['workspace'], revision: 1 },
];
const SHOWN = { server_connection_id: uid('sc'), display_name: 'Northwind server', address: 'ordin.northwind-group.com', state: 'connected', backend: SERVER };
const git = { kind: 'git_folder', repository: 'https://github.com/acme/supplier-team.git', folder: 'knowledge' };
const onServer = { kind: 'team_server', backend: SERVER, team_id: PAYMENTS, server_name: 'Northwind server' };
const preview = {
  folder_name: 'Payments', places: [], stays_here: [], local_folders: [], agents: [],
  knowledge: { new_facts: 1, new_pages: 1, changed_facts: 0, changed_pages: 0, removed_facts: 0, removed_pages: 0 },
  results_choices: [{ choice: { kind: 'team_folder' }, name: 'Payments › results' }],
};

interface Options {
  role?: string;
  shared?: boolean;
  carrier?: unknown;
  /** The desktop's build has the `team-workspace` switch. */
  built?: boolean;
  server?: boolean;
  setup?: (t: FakeTransport) => void;
}
async function app(o: Options = {}): Promise<{ app: AppContext; transport: FakeTransport }> {
  const local = o.built === false ? TEAM_GROUPS : [...TEAM_GROUPS, 'team', 'team_sync', 'team_memory'];
  const made = await appWith((t) => {
    t.on('service.hello', (_: unknown, e: CommandEnvelope<unknown>) => ok(e.backend === SERVER ? hello(SERVER, ['service', 'team', 'team_sync', 'team_memory'], 0, 'personal_server') : hello(LOCAL, local)))
      .on('servers.list', ok(o.server === false ? [] : [SHOWN]))
      .on('workspaces.list', (_: unknown, e: CommandEnvelope<unknown>) => ok(e.backend === SERVER ? [] : [{ id: WS, name: 'Q3 supplier review', created_at: '2026-01-20T09:30:02.114Z', own_folder_place_id: uid('p'), state: 'active' }]))
      .on('team_knowledge.status', ok(status(o.shared ? { team_workspace: teamWs() } : { binding: null, header_line: null })))
      .on('team_knowledge.candidate_links', ok([]))
      .on('team_knowledge.workspace_share_preview', ok(preview))
      .on('team_knowledge.share_workspace', ok(status({ busy: 'sharing' })))
      .on('team.mine', ok(mine(o.role ?? 'owner')))
      .on('team.carrier', ok(o.carrier ?? git))
      .on('team_sync.workspaces', (input: unknown) =>
        ok((input as { team_id: string }).team_id === PAYMENTS
          ? [{ workspace_id: CARRIED, name: 'Card payments', carrier_state: 'active' }, { workspace_id: uid('ws-gone'), name: 'Old one', carrier_state: 'moved' }]
          : []));
    o.setup?.(t);
  });
  await settle(30);
  return made;
}
function draw(component: unknown, props: Record<string, unknown>, a: AppContext): void {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(component as never, { target, props: props as never, context: new Map<unknown, unknown>([[APP_KEY, a]]) });
}
/** The workspace row's ⋯ menu. */
async function menu(o: Options): Promise<{ app: AppContext; transport: FakeTransport }> {
  const made = await app(o);
  draw(WorkspaceTree, { backends: [made.app.local] }, made.app);
  await flush();
  document.querySelector<HTMLButtonElement>('.tree-action[aria-haspopup="menu"]')?.click();
  await flush();
  return made;
}

describe('Share through (SM-TSV-1)', () => {
  it('Happy path — a team server is offered, and the workspace is shared through it', async () => {
    const { transport } = await menu({});
    await press('Share with your team…');
    expect(page()).toContain('Share through');
    const radio = [...document.querySelectorAll<HTMLInputElement>('input[type=radio]')].find((r) => clean(r.parentElement?.textContent) === 'A team server');
    radio?.click();
    await flush();
    // One team can take a workspace (the other is read only), so it is chosen.
    expect(transport.sentOf('team_knowledge.workspace_share_preview')[0]?.input).toEqual({ ws: WS, choice: { kind: 'team_server', backend: SERVER, team_id: PAYMENTS } });
    expect(page()).toContain('Payments · Northwind server');
    expect(page()).not.toContain('Platform');
    expect(page()).toContain('Everyone in this team can open this workspace');
    expect(page()).not.toContain("repository's history");
    await press('Share');
    expect(transport.sentOf('team_knowledge.share_workspace')[0]?.input).toMatchObject({ choice: { kind: 'team_server', backend: SERVER, team_id: PAYMENTS } });
  });

  for (const [why, o] of [['no team server is connected', { server: false }], ['the build has no team servers', { built: false }]] as const) {
    it(`Edge case — ${why}: the dialogue is as before`, async () => {
      await menu(o);
      await press('Share with your team…');
      expect(page()).not.toContain('Share through');
      expect(page()).toContain('The address of a GitHub or GitLab repository');
    });
  }
});

describe('How a workspace is shared, and moving it (SM-TSV-2)', () => {
  it('Happy path — an owner moves a workspace to a team server', async () => {
    const { transport } = await menu({ shared: true, setup: (t) => t.on('team.move', ok({ copied_items: 12, new_carrier: onServer })) });
    await press('Shared with your team');
    expect(page()).toContain("Shared through the team's repository");
    document.querySelector<HTMLButtonElement>('.tree-action[aria-haspopup="menu"]')?.click();
    await flush();
    await press('Move to team server…');
    expect(clean(document.activeElement?.textContent)).toBe('Cancel');
    expect(page()).toContain('Move Q3 supplier review');
    transport.on('team.carrier', ok(onServer));
    await press('Move');
    expect(transport.sentOf('team.move')[0]?.input).toEqual({ workspace_id: WS, to: onServer });
    expect(document.querySelector('[role=dialog]')).toBeNull();
    expect(page()).toContain('Shared through the team server Northwind server');
    expect(page()).toContain('Moved.');
  });

  it('Happy path — an owner moves it back to a repository', async () => {
    const { transport } = await menu({ shared: true, carrier: onServer, setup: (t) => t.on('team.move', ok({ copied_items: 12, new_carrier: git })) });
    await press('Move to repository…');
    const input = document.querySelector('[role=dialog] input[type=text]') as HTMLInputElement;
    const type = async (value: string): Promise<void> => {
      input.value = value;
      input.dispatchEvent(new Event('input', { bubbles: true }));
      await flush();
    };
    await type('not an address');
    await press('Move');
    expect(transport.sentOf('team.move')).toHaveLength(0);
    expect(input.getAttribute('aria-invalid')).toBe('true');
    await type('https://github.com/acme/supplier-team');
    await press('Move');
    expect(transport.sentOf('team.move')[0]?.input).toEqual({ workspace_id: WS, to: { kind: 'git_folder', repository: 'https://github.com/acme/supplier-team', folder: '' } });
  });

  it('Error — a refusal stays in the dialog as its sentence', async () => {
    await menu({ shared: true, setup: (t) => t.on('team.move', err('TCAR_NOT_OWNER', 'Only an owner can move this workspace.')) });
    await press('Move to team server…');
    await press('Move');
    expect(document.querySelector('[role=dialog]')).not.toBeNull();
    expect(page()).toContain('Only an owner can move this workspace.');
    expect(page()).not.toContain('TCAR_NOT_OWNER');
  });

  it('Edge case — someone who is not an owner is offered no move', async () => {
    await menu({ shared: true, carrier: onServer, role: 'member' });
    expect(named('Leave the team workspace')).toBeDefined();
    expect(page()).not.toContain('Move to');
  });

  // Scenario: Edge case — a default build
  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  it('an owner is offered no move in a build without team servers', async () => {
    await menu({ shared: true, built: false });
    expect(named('Leave the team workspace')).toBeDefined();
    expect(page()).not.toContain('Move to');
  });

  it('the move offered follows the carrier and the role', () => {
    const team = (role: TeamOnServer['role']): TeamOnServer[] => [{ backend: SERVER, server: 'S', team_id: PAYMENTS, team: 'Payments', role }];
    expect(moveOffer(git as never, true, team('owner'))).toBe('to_server');
    expect(moveOffer(git as never, false, team('owner'))).toBeNull();
    expect(moveOffer(git as never, true, team('member'))).toBeNull();
    expect(moveOffer(onServer as never, true, team('owner'))).toBe('to_repository');
    expect(moveOffer(onServer as never, true, [])).toBeNull();
    expect(moveOffer(null, true, team('owner'))).toBeNull();
    expect(repositoryCarrier('https://github.com/acme/team/tree/main/shared')).toEqual({ kind: 'git_folder', repository: 'https://github.com/acme/team', folder: 'shared' });
  });
});

describe('Where team servers are listed (SM-TSV-3)', () => {
  it("Settings › Servers names each team with the person's role", async () => {
    const { app: a } = await app({});
    draw(Servers, { backend: a.local }, a);
    await flush();
    expect(page()).toContain('Payments: you are an owner');
    expect(page()).toContain('Platform: you can read');
  });

  // Scenario: Edge case — a default build
  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  it('Settings › Servers lists no team in a build without team servers', async () => {
    const made = await app({ built: false });
    draw(Servers, { backend: made.app.local }, made.app);
    await flush();
    expect(page()).not.toContain('Payments');
    expect(made.transport.sentOf('team.mine')).toHaveLength(0);
  });

  // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-8
  describe('Knowledge sources…', () => {
    const source = {
      id: uid('src'), spec: { kind: 'git', url: 'https://git.example.org/platform-docs.git', branch: 'main' }, readable_by_every_member: true,
      state: 'ready', documents: 900, left_out: 2, stated_by: 'ANA-MBP', stated_at: '2026-12-22T09:30:02.114Z',
    };
    async function openSources(team: string, setup: (t: FakeTransport) => void = () => {}) {
      const made = await app({
        setup: (t) => {
          t.on('service.hello', (_: unknown, e: CommandEnvelope<unknown>) => ok(e.backend === SERVER ? hello(SERVER, ['service', 'team', 'team_knowledge'], 0, 'personal_server') : hello(LOCAL, [...TEAM_GROUPS, 'team', 'team_sync'])))
            .on('team_knowledge.sources', ok([source]));
          setup(t);
        },
      });
      draw(Servers, { backend: made.app.local }, made.app);
      await flush();
      [...document.querySelectorAll<HTMLButtonElement>('.team button[aria-haspopup="menu"]')].find((b) => clean(b.getAttribute('aria-label')).includes(team))?.click();
      await flush();
      await press('Knowledge sources…');
      return made;
    }
    const tick = (): HTMLInputElement => document.querySelector('.knowledge-sources input[type="checkbox"]') as HTMLInputElement;
    async function fill(at: number, value: string): Promise<void> {
      const input = document.querySelectorAll<HTMLInputElement>('.knowledge-sources input[type="text"]')[at] as HTMLInputElement;
      input.value = value;
      input.dispatchEvent(new Event('input', { bubbles: true }));
      await flush();
    }

    it('an owner adds a source only once everyone may read it', async () => {
      const { transport } = await openSources('Payments', (t) => t.on('team_knowledge.add_source', ok({ ...source, state: 'reading' })));
      expect(page()).toContain('git.example.org/platform-docs.git');
      expect(page()).toContain('main · 900 documents');
      expect(page()).toContain('2 documents were left out');
      expect(page()).toContain('ANA-MBP said that everyone may read it');
      await press('Add a source…');
      await fill(0, ' https://git.example.org/runbooks.git ');
      await fill(1, 'main');
      expect(named('Add')?.disabled).toBe(true);
      tick().click();
      await flush();
      await press('Add');
      expect(transport.sentOf('team_knowledge.add_source')[0]?.input).toEqual({
        team_id: PAYMENTS, source: { kind: 'git', url: 'https://git.example.org/runbooks.git', branch: 'main' }, readable_by_every_member: true,
      });
      expect(tick()).toBeNull();
      expect(transport.sentOf('team_knowledge.sources')).toHaveLength(2);
    });

    it('a refusal stays in the form with what was typed', async () => {
      await openSources('Payments', (t) => t.on('team_knowledge.add_source', err('TKN_SOURCE_INVALID', "That address can't be read for the team.")));
      await press('Add a source…');
      await fill(0, 'https://127.0.0.1/repo.git');
      await fill(1, 'main');
      tick().click();
      await flush();
      await press('Add');
      expect(page()).toContain("That address can't be read for the team.");
      expect(tick().checked).toBe(true);
    });

    it('Remove… asks first', async () => {
      const { transport } = await openSources('Payments', (t) => t.on('team_knowledge.remove_source', ok({})));
      await press('Remove git.example.org/platform-docs.git…');
      expect(page()).toContain('Remove git.example.org/platform-docs.git?');
      expect(transport.sentOf('team_knowledge.remove_source')).toHaveLength(0);
      await press('Remove');
      expect(transport.sentOf('team_knowledge.remove_source')[0]?.input).toEqual({ team_id: PAYMENTS, source_id: source.id });
    });

    it('a member sees the same list without the actions', async () => {
      await openSources('Platform');
      expect(page()).toContain('git.example.org/platform-docs.git');
      expect(named('Add a source…')).toBeUndefined();
      expect(named('Remove git.example.org/platform-docs.git…')).toBeUndefined();
    });
  });

  async function openDialog(o: Options = {}) {
    const made = await app(o);
    draw(SideRail, {}, made.app);
    await flush();
    document.querySelector<HTMLButtonElement>('.workspaces-head button[aria-haspopup="menu"]')?.click();
    await flush();
    await press('Open a team workspace…');
    return made;
  }

  it("Open a team workspace… lists a team server's workspaces beside the address", async () => {
    const { transport } = await openDialog({ setup: (t) => t.on('team.open_from_server', ok({ id: uid('ws-new'), name: 'Card payments', created_at: '2026-01-20T09:30:02.114Z', own_folder_place_id: uid('p2'), state: 'active' })) });
    const select = document.querySelector('.team-ws-dialog select') as HTMLSelectElement;
    expect([...select.options].map((x) => clean(x.textContent))).toEqual(['', 'Card payments · Payments · Northwind server']);
    expect(page()).toContain("Or paste the address of the team's folder from GitHub or GitLab");
    await choose(select, 'Card payments · Payments · Northwind server');
    await press('Open');
    expect(transport.sentOf('team.open_from_server')[0]?.input).toEqual({ backend: SERVER, team_id: PAYMENTS, workspace_id: CARRIED });
    expect(document.querySelector('.team-ws-dialog')).toBeNull();
  });

  it('with no team server the dialogue asks for the address only', async () => {
    await openDialog({ server: false });
    expect(document.querySelector('.team-ws-dialog select')).toBeNull();
    expect(page()).toContain("Paste the address of the team's folder from GitHub or GitLab");
  });
});

