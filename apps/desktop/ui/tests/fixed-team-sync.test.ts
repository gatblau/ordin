// @vitest-environment happy-dom
// A team workspace stays in step by itself (ScreensModule.md SM-TW-SY-1 to SM-TW-SY-8, VisualDesign.md VD-SY-1,
// ADR-141): the sync button and its status line, Pause syncing and Resume syncing, the share dialog's local
// folders, a folder offered later, and the problems and activity words.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import WorkspaceTree from '../src/lib/shell/WorkspaceTree.svelte';
import { folderSize, syncAgo, syncLine, TeamController, teamErrorMessage } from '../src/lib/views/fixed/team.svelte';
import { activityLine, changeVerb, teamWorkspaceProblem } from '../src/lib/views/fixed/team-workspace.svelte';
import TeamPanel from '../src/lib/views/fixed/TeamPanel.svelte';
import TeamWorkspaceShareDialog from '../src/lib/views/fixed/TeamWorkspaceShareDialog.svelte';
import type { FakeTransport } from './support/fake-backend';
import { hello, LOCAL, ok, err, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';
import { backendWith, WS } from './fixed-support';
import { entry, status, TEAM_GROUPS, teamWs } from './team-workspace-support';

beforeAll(loadWindowCatalogue);
const t = (id: string, args?: Record<string, string | number>) => stripIsolates(rawT(id, args));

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
const buttons = (): HTMLButtonElement[] => [...document.querySelectorAll('button')];
const named = (label: string): HTMLButtonElement | undefined => buttons().find((b) => clean(b.textContent) === label || b.getAttribute('aria-label') === label);
const menuItems = (): string[] => [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));
async function press(label: string): Promise<void> {
  const b = named(label);
  expect(b, `a button named ${label}`).toBeDefined();
  b?.click();
  await flush();
}
function draw(component: unknown, props: Record<string, unknown>, context?: Map<unknown, unknown>): HTMLElement {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(component as never, { target, props: props as never, ...(context === undefined ? {} : { context }) });
  return target;
}

/** Two minutes before "now" of the tests. */
const NOW = Date.parse('2026-01-20T10:12:00.000Z');
const TWO_MIN_AGO = '2026-01-20T10:10:00.000Z';

async function panel(ws: Record<string, unknown>, setup: (t: FakeTransport) => void = () => {}) {
  const b = await backendWith({
    groups: TEAM_GROUPS,
    setup: (t) => {
      t.on('team_knowledge.status', ok(status({ team_workspace: teamWs(ws) })));
      setup(t);
    },
  });
  draw(TeamPanel, { backend: b.state, workspaceId: WS });
  await flush();
  return b;
}

describe('the status line (SM-TW-SY-2)', () => {
  it('each sync state reads its own line', () => {
    const line = (state: string, extra: Record<string, unknown> = {}) => {
      const l = syncLine({ state, ...extra } as never, false, NOW);
      return t(l.id, l.args);
    };
    expect(line('in_step', { last_synced_at: TWO_MIN_AGO })).toBe('In step with your team, 2 min ago');
    expect(line('in_step')).toBe('Not synced with your team yet');
    expect(line('syncing')).toBe('Syncing…');
    expect(line('waiting_for_network')).toBe('Waiting for the network');
    expect(line('paused')).toBe('Paused');
    expect(line('waiting_for_review')).toBe("Your team's repository asks for a review before changes arrive");
    expect(line('read_only')).toBe('You can read this workspace; your changes stay on this computer');
    expect(line('needs_approval')).toBe("This workspace isn't kept in step with your team yet.");
    expect(line('sign_in_needed')).toBe('Sign in again to keep this workspace in step with your team');
    const sent = syncLine({ state: 'needs_approval' } as never, true, NOW);
    expect(t(sent.id)).toBe('Waiting for your approval in Needs you');
  });

  it('the relative time counts minutes, hours and days', () => {
    expect(syncAgo(TWO_MIN_AGO, NOW)).toBe('2 min ago');
    expect(syncAgo('2026-01-20T07:12:00.000Z', NOW)).toBe('3 hr ago');
    expect(syncAgo('2026-01-18T10:12:00.000Z', NOW)).toBe('2 days ago');
  });
});

describe('the sync button (SM-TW-SY-1)', () => {
  // Scenario: Happy path — the sync button replaces the word buttons (SM-TW-SY-1)
  it('Happy path — a team workspace shows Sync with the team now and its line, and no Share or Get button', async () => {
    await panel({ sync: { state: 'in_step', last_synced_at: new Date(Date.now() - 120_000).toISOString() } }, (t) => t.on('team_knowledge.status', ok(status({ team_workspace: teamWs({ sync: { state: 'in_step', last_synced_at: new Date(Date.now() - 120_000).toISOString() } }), available: { counts: { new_facts: 1, new_pages: 0 }, from: ['sam'] } }))));
    const sync = document.querySelector<HTMLButtonElement>('[data-testid="team-sync-now"]');
    expect(sync?.getAttribute('aria-label')).toBe('Sync with the team now');
    expect(sync?.querySelector('use')?.getAttribute('href')).toBe('#i-sync');
    expect(page()).toContain('In step with your team, 2 min ago');
    expect(document.querySelector('.sync-line')?.getAttribute('role')).toBe('status');
    expect(page()).not.toContain("Share Ordin's memory and knowledge pages with your team");
    expect(page()).not.toContain("Get your team's memory and knowledge pages");
  });

  // Scenario: Happy path — pressing the sync button (SM-TW-SY-1)
  it('Happy path — pressing it sends sync_now and the line reads Syncing…', async () => {
    const { transport } = await panel({}, (t) => t.on('team_knowledge.sync_now', ok(status({ busy: 'syncing', team_workspace: teamWs({ sync: { state: 'syncing' } }) }))));
    document.querySelector<HTMLButtonElement>('[data-testid="team-sync-now"]')?.click();
    await flush();
    expect(transport.sentOf('team_knowledge.sync_now')[0]?.input).toEqual({ ws: WS });
    expect(page()).toContain('Syncing…');
    expect(page()).not.toContain('Preparing your share…');
  });

  it('the ⋯ menu lists it first, in words with its icon', async () => {
    await panel({});
    document.querySelector<HTMLButtonElement>('[data-testid="team-more"]')?.click();
    await flush();
    expect(menuItems()[0]).toBe('Sync with the team now');
    expect(menuItems()).toEqual(['Sync with the team now', 'Pause syncing', 'Leave the team workspace']);
  });

  it('Edge — a backend that does not answer the team knowledge group draws no sync button', async () => {
    const b = await backendWith({ groups: TEAM_GROUPS.filter((g) => g !== 'team_knowledge') });
    draw(TeamPanel, { backend: b.state, workspaceId: WS, initialStatus: status({ team_workspace: teamWs() }) });
    await flush();
    expect(document.querySelector('[data-testid="team-sync-now"]')).toBeNull();
  });

  it('a workspace whose first card waits keeps team-ws-proposed and draws no sync button (SM-TW-SY-6)', async () => {
    await panel({ state: 'proposed' });
    expect(page()).toContain('Waiting for your approval to share');
    expect(document.querySelector('[data-testid="team-sync-now"]')).toBeNull();
  });
});

describe('Pause syncing and Resume syncing (SM-TW-SY-3)', () => {
  // Scenario: Edge case — paused (SM-TW-SY-2, SM-TW-SY-3)
  it('Edge — paused: the menu holds Resume syncing and the sync button is disabled with the line Paused', async () => {
    const { transport } = await panel({ sync: { state: 'paused' } }, (t) => t.on('team_knowledge.resume_sync', ok(status({ team_workspace: teamWs() }))));
    expect(document.querySelector<HTMLButtonElement>('[data-testid="team-sync-now"]')?.disabled).toBe(true);
    expect(page()).toContain('Paused');
    document.querySelector<HTMLButtonElement>('[data-testid="team-more"]')?.click();
    await flush();
    expect(menuItems()).toContain('Resume syncing');
    expect(menuItems()).not.toContain('Pause syncing');
    expect(menuItems().indexOf('Resume syncing')).toBeLessThan(menuItems().indexOf('Leave the team workspace'));
    await press('Resume syncing');
    expect(transport.sentOf('team_knowledge.resume_sync')[0]?.input).toEqual({ ws: WS });
    // No confirmation.
    expect(document.querySelector('[role=dialog]')).toBeNull();
  });

  it('the workspace\'s ⋯ menu on its tree row holds Pause syncing after Shared with your team', async () => {
    const { app, transport } = await appWith((t) =>
      t
        .on('service.hello', ok(hello(LOCAL, TEAM_GROUPS)))
        .on('workspaces.list', ok([{ id: WS, name: 'Q3 supplier review', created_at: '2026-01-20T09:30:02.114Z', own_folder_place_id: uid('p'), state: 'active' }]))
        .on('team_knowledge.status', ok(status({ team_workspace: teamWs() })))
        .on('team_knowledge.pause_sync', ok(status({ team_workspace: teamWs({ sync: { state: 'paused' } }) }))),
    );
    const { APP_KEY } = await import('../src/lib/shell/context');
    const target = draw(WorkspaceTree, { backends: [app.local] }, new Map<unknown, unknown>([[APP_KEY, app]]));
    await flush();
    (target.querySelector('.tree-toggle') as HTMLButtonElement).click();
    await flush();
    (target.querySelector('.tree-node .tree-action') as HTMLButtonElement).click();
    await flush();
    const items = menuItems();
    expect(items.indexOf('Pause syncing')).toBe(items.indexOf('Shared with your team') + 1);
    ([...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === 'Pause syncing') as HTMLButtonElement).click();
    await flush();
    expect(transport.sentOf('team_knowledge.pause_sync')[0]?.input).toEqual({ ws: WS });
  });
});

describe('the lines with an action (SM-TW-SY-2)', () => {
  it('needs_approval offers Keep in step with the team…, and once sent the line says the approval waits', async () => {
    const { transport } = await panel({ sync: { state: 'needs_approval' } }, (t) => t.on('team_knowledge.keep_in_step', ok(status({ team_workspace: teamWs({ sync: { state: 'needs_approval' } }) }))));
    expect(page()).toContain("This workspace isn't kept in step with your team yet.");
    await press('Keep in step with the team…');
    expect(transport.sentOf('team_knowledge.keep_in_step')[0]?.input).toEqual({ ws: WS });
    expect(page()).toContain('Waiting for your approval in Needs you');
    expect(named('Keep in step with the team…')).toBeUndefined();
  });

  it('sign_in_needed offers Sign in again', async () => {
    await panel({ sync: { state: 'sign_in_needed' } });
    expect(page()).toContain('Sign in again to keep this workspace in step with your team');
    expect(named('Sign in again')).toBeDefined();
  });
});

describe('a folder linked later is offered once (SM-TW-SY-5)', () => {
  const offer = (over: Record<string, unknown> = {}) => ({ source_link_id: uid('sl-docs'), display_name: 'Contracts folder', files: 3, total_bytes: 12_400_000, folder_too_large: false, too_large_count: 0, too_large_files: [], ...over });

  it('Copy to the team folder and Keep on this computer send copy_folder with copy true or false', async () => {
    const { transport } = await panel({ folders_offered: [offer({ too_large_count: 1, too_large_files: ['big.mov'] })] }, (t) => t.on('team_knowledge.copy_folder', ok(status({ team_workspace: teamWs() }))));
    expect(page()).toContain('Contracts folder is on this computer only. Copy it for your team?');
    expect(page()).toContain('3 files, 12.4 MB');
    expect(page()).toContain('1 files are larger than 50 MB and stay on this computer.');
    await press('Copy to the team folder');
    expect(transport.sentOf('team_knowledge.copy_folder')[0]?.input).toEqual({ ws: WS, source_link_id: uid('sl-docs'), copy: true });
  });

  it('a folder over 500 MB offers Keep on this computer only', async () => {
    const { transport } = await panel({ folders_offered: [offer({ folder_too_large: true })] }, (t) => t.on('team_knowledge.copy_folder', ok(status({ team_workspace: teamWs() }))));
    expect(page()).toContain('Contracts folder is larger than 500 MB, so it stays on this computer.');
    expect(named('Copy to the team folder')).toBeUndefined();
    await press('Keep on this computer');
    expect(transport.sentOf('team_knowledge.copy_folder')[0]?.input).toEqual({ ws: WS, source_link_id: uid('sl-docs'), copy: false });
  });

  it('Error — a refusal is drawn under the line with its sentence', async () => {
    await panel({ folders_offered: [offer()] }, (t) => t.on('team_knowledge.copy_folder', err('TEAM_WS_FOLDER_TOO_LARGE', 'This folder is too large to copy for your team, so it stays on this computer.')));
    await press('Copy to the team folder');
    expect(page()).toContain('This folder is too large to copy for your team, so it stays on this computer.');
    expect(page()).not.toContain('TEAM_WS_FOLDER_TOO_LARGE');
  });
});

describe('the share dialog offers local folders (SM-TW-SY-4)', () => {
  it('each local folder is an unchecked box; Share sends the checked ids as copy_folders', async () => {
    const preview = {
      folder_name: 'acme/supplier-team › knowledge',
      places: [],
      stays_here: [],
      local_folders: [
        { source_link_id: uid('sl-a'), display_name: 'Contracts folder', files: 3, total_bytes: 2_500_000, folder_too_large: false, too_large_count: 0, too_large_files: [] },
        { source_link_id: uid('sl-b'), display_name: 'Archive', files: 900, total_bytes: 700_000_000, folder_too_large: true, too_large_count: 0, too_large_files: [] },
      ],
      agents: [],
      knowledge: { new_facts: 0, new_pages: 0, changed_facts: 0, changed_pages: 0, removed_facts: 0, removed_pages: 0 },
      results_choices: [{ choice: { kind: 'team_folder' }, name: 'acme/supplier-team › knowledge › results' }],
    };
    const b = await backendWith({ groups: TEAM_GROUPS, setup: (t) => t.on('team_knowledge.workspace_share_preview', ok(preview)).on('team_knowledge.share_workspace', ok(status({ busy: 'sharing' }))) });
    const controller = new TeamController(b.handle, WS);
    controller.status = status() as never;
    draw(TeamWorkspaceShareDialog, { controller, workspaceName: 'Q3 supplier review', onclose: () => {} });
    await flush();
    const boxes = [...document.querySelectorAll<HTMLInputElement>('input[type=checkbox]')];
    expect(boxes).toHaveLength(1);
    expect(boxes[0]?.checked).toBe(false);
    expect(clean(boxes[0]?.parentElement?.textContent)).toBe('Copy Contracts folder for your team · 3 files, 2.5 MB');
    expect(page()).toContain('Archive is larger than 500 MB, so it stays on this computer.');
    boxes[0]?.click();
    await flush();
    await press('Share');
    expect((b.transport.sentOf('team_knowledge.share_workspace')[0]?.input as { copy_folders: unknown }).copy_folders).toEqual([uid('sl-a')]);
  });
});

describe('problems and activity words (SM-TW-SY-7, SM-TW-SY-8)', () => {
  it('a document too large and a workflow not taken read their sentences', () => {
    expect(teamWorkspaceProblem({ code: 'TEAM_WS_DOCUMENT_TOO_LARGE', path: 'documents/rates.xlsx' })).toBe(rawT('team-ws-problem-document-too-large', { file: 'documents/rates.xlsx' }));
    expect(t('team-ws-problem-workflow-not-taken', { name: 'Weekly report' })).toBe("The workflow Weekly report couldn't be brought here; it's unchanged on this computer.");
    expect(teamWorkspaceProblem({ code: 'TEAM_WS_WORKFLOW_NOT_TAKEN', path: 'workflows/Weekly report.json' })).toBe(rawT('team-ws-problem-workflow-not-taken', { name: 'Weekly report' }));
  });

  it('TEAM_WS_SYNC_PAUSED and TEAM_WS_FOLDER_TOO_LARGE are drawn with their owner\'s sentence', () => {
    expect(t(teamErrorMessage('TEAM_WS_SYNC_PAUSED').id)).toBe("Syncing is paused. Resume syncing to bring in your team's changes.");
    expect(t(teamErrorMessage('TEAM_WS_FOLDER_TOO_LARGE').id)).toBe('This folder is too large to copy for your team, so it stays on this computer.');
  });

  it('a replaced entry is drawn with team-ws-activity-replaced; its change selects its verb', () => {
    expect(changeVerb('workflow_changed')).toBe(rawT('team-ws-change-workflow-changed'));
    expect(changeVerb('document_removed')).toBe(rawT('team-ws-change-document-removed'));
    expect(changeVerb('place_added')).toBeNull();
    const line = stripIsolates(activityLine(entry({ kind: 'replaced', by: 'sam', replaced_by: 'priya', replaced_by_confirmed: true, subject: 'Weekly report', change: 'workflow_changed' })));
    expect(line).toBe("sam's change to Weekly report was replaced by priya's later share");
  });

  it('a folder size is drawn in the person\'s locale', () => {
    expect(folderSize(12_400_000)).toBe('12.4 MB');
    expect(folderSize(1_500_000_000)).toBe('1.5 GB');
  });
});
