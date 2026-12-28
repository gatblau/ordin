// @vitest-environment happy-dom
// Documents as one filing tree (ScreensModule.md SM-LF-1 to SM-LF-10): one test per Gherkin scenario of the
// amendment, plus the grouping rule of SM-LF-2 and the folder Add to workspace sends (SM-LF-6).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import DocumentsTreeGroup from '../src/lib/shell/DocumentsTreeGroup.svelte';
import { endLinkDrag, linksIn } from '../src/lib/shell/filing.svelte';
import { documentsFolder, unfolded } from '../src/lib/shell/folders.svelte';
import { endDrag } from '../src/lib/shell/move.svelte';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import type { SourceLink } from '../src/lib/service-api/types.gen';
import { AddToWorkspaceModel } from '../src/lib/views/add/add-model.svelte';
import { event, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  endDrag();
  endLinkDrag();
  unfolded.clear();
  documentsFolder.clear();
  document.body.innerHTML = '';
});

const WS = uid('ws');
const OWN = uid('place');
const SCOPE = ScreenAreaState.scope(LOCAL, WS);
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const entry = (name: string, path: string, is_folder: boolean) =>
  ({ name, path, is_folder, kind: is_folder ? '' : 'md', place_id: OWN, size_bytes: 1, changed_at: '2026-12-01T10:00:00Z', has_versions: false });
const link = (name: string, filed_in: string, kind = 'confluence_location'): SourceLink =>
  ({ id: uid(name), workspace_id: WS, kind, origin_location: `https://acme.atlassian.net/wiki/${name}`, display_name: name, state: 'active', added_at: '2026-12-01T10:00:00.000Z', filed_in }) as SourceLink;

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

const DISK: Record<string, ReturnType<typeof entry>[]> = {
  '': [entry('designs', 'designs/', true), entry('knowledge', 'knowledge/', true), entry('plans', 'plans/', true), entry('notes.md', 'notes.md', false)],
  'designs/': [entry('a.md', 'designs/a.md', false)],
  'plans/': [],
  'knowledge/': [entry('k.md', 'knowledge/k.md', false)],
};

/** The groups with no folder on disk, by parent; a test that makes one puts it back. */
let GROUPS: Record<string, { path: string; name: string; has_folder: boolean }[]> = {};

async function draw(links: SourceLink[]) {
  GROUPS = {};
  let current = links;
  const { app, transport } = await appWith((t) =>
    t
      .on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('files.list_folder', (input) => ok({ items: DISK[(input as { folder: string }).folder] ?? [], next_cursor: null }))
      .on('workspaces.links', () => ok(current))
      .on('workspaces.working_copy_items', ok([]))
      .on('workspaces.file_link', (input) => {
        const i = input as { source_link_id: string; folder: string };
        current = current.map((l) => (l.id === i.source_link_id ? { ...l, filed_in: i.folder } : l));
        return ok(current.find((l) => l.id === i.source_link_id));
      })
      // SM-GR-2, SM-GR-3: the own folder's folder rows are groups.
      .on('workspaces.groups', (input) => ok(GROUPS[(input as { parent: string }).parent] ?? []))
      .on('workspaces.create_group', (input) => {
        const i = input as { parent: string; name: string };
        const made = { path: i.parent === '' ? i.name : `${i.parent}/${i.name}`, name: i.name, has_folder: false };
        GROUPS[i.parent] = [...(GROUPS[i.parent] ?? []), made];
        return ok(made);
      })
      .on('workspaces.bin_group', ok({ workspace_id: WS, path: 'designs', folder_ticket: { place_id: OWN, path: 'designs/', files: [{ place_id: OWN, path: 'designs/a.md', file_version_id: uid('v') }], folders: ['designs/'] } })),
  );
  app.local.trees.set(WS, { places: [{ id: OWN, friendly_name: 'Pay', kind: 'workspace_folder', path: '/pay', added_at: '2026-12-01T10:00:00.000Z' }] } as never);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(DocumentsTreeGroup as never, { target, props: { backend: app.local, workspaceId: WS, initiallyOpen: true } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  transport.sent.length = 0;
  const setLinks = (next: SourceLink[]): void => {
    current = next;
  };
  return { app, transport, target, setLinks };
}

const rowOf = (target: HTMLElement, name: string): HTMLElement =>
  [...target.querySelectorAll<HTMLElement>('.tree-line')].find((l) => clean(l.querySelector('.tree-row')?.textContent) === name) as HTMLElement;
const names = (target: HTMLElement): string[] => [...target.querySelectorAll('.tree-row')].map((b) => clean(b.textContent));
async function openMenu(target: HTMLElement, name: string): Promise<void> {
  (rowOf(target, name).querySelector('.tree-action[aria-haspopup]') as HTMLButtonElement).click();
  await flush();
}
async function pick(label: string): Promise<void> {
  ([...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === label) as HTMLButtonElement).click();
  await flush();
}
const inDialog = (label: string): HTMLButtonElement =>
  [...document.querySelectorAll<HTMLButtonElement>('[role=dialog] button')].find((b) => (clean(b.textContent) || clean(b.getAttribute('aria-label'))) === label) as HTMLButtonElement;
async function press(target: HTMLElement, name: string): Promise<void> {
  (rowOf(target, name).querySelector('.tree-row') as HTMLButtonElement).click();
  await flush();
}
function drag(row: HTMLElement, kind: string): void {
  row.dispatchEvent(new Event(kind, { bubbles: true, cancelable: true }));
}

describe('Documents as one filing tree (SM-LF)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-CG-5
  it('Edge — a code repository is not drawn in Documents (SM-CG-5.4)', async () => {
    const { target } = await draw([link('Top page', ''), { ...link('rates-service', ''), kind: 'git_repository_folder', place_id: uid('repo') } as SourceLink]);
    expect(names(target)).toContain('Top page');
    expect(names(target)).not.toContain('rates-service');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LF-1
  // spec: ordin-desktop/components/ScreensModule#SM-LF-2
  it('Happy path — a link inside a folder', async () => {
    const c = link('Contracts', 'designs');
    const { target } = await draw([c, link('Top page', '')]);
    expect(names(target)).not.toContain('Workspace folder');
    // The top: folders by name, then the links filed there, then files.
    expect(names(target).slice(1)).toEqual(['designs', 'plans', 'Top page', 'notes.md']);
    await press(target, 'designs');
    const order = names(target);
    expect(order.indexOf('Contracts')).toBeGreaterThan(order.indexOf('designs'));
    expect(order.indexOf('Contracts')).toBeLessThan(order.indexOf('a.md'));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LF-5
  it('Happy path — drag a link onto a folder', async () => {
    const c = link('Contracts', '');
    const { target, transport } = await draw([c]);
    drag(rowOf(target, 'Contracts').querySelector('.tree-row') as HTMLElement, 'dragstart');
    const plans = rowOf(target, 'plans').querySelector('.tree-row') as HTMLElement;
    drag(plans, 'dragover');
    drag(plans, 'drop');
    await flush();
    expect(transport.sentOf('workspaces.file_link')[0]?.input).toEqual({ source_link_id: c.id, folder: 'plans' });
  });

  it('Edge — a link dropped on a file or a link sends nothing', async () => {
    const c = link('Contracts', '');
    const { target, transport } = await draw([c, link('Other', '')]);
    drag(rowOf(target, 'Contracts').querySelector('.tree-row') as HTMLElement, 'dragstart');
    for (const name of ['notes.md', 'Other']) {
      const row = rowOf(target, name).querySelector('.tree-row') as HTMLElement;
      const over = new Event('dragover', { bubbles: true, cancelable: true });
      row.dispatchEvent(over);
      expect(over.defaultPrevented).toBe(false);
      drag(row, 'drop');
    }
    await flush();
    expect(transport.sentOf('workspaces.file_link')).toHaveLength(0);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LF-4
  it('Happy path — Move to… on a link', async () => {
    const c = link('Contracts', '');
    const { target, transport } = await draw([c]);
    await openMenu(target, 'Contracts');
    const menu = [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));
    expect(menu.indexOf('Move to…')).toBeLessThan(menu.indexOf('Remove from this workspace…'));
    await pick('Move to…');
    const folders = [...document.querySelectorAll('[role=dialog] .pick-folder')].map((b) => clean(b.textContent));
    expect(folders).toEqual(['Documents', 'designs', 'plans']);
    ([...document.querySelectorAll<HTMLButtonElement>('[role=dialog] .pick-folder')].find((b) => clean(b.textContent) === 'plans') as HTMLButtonElement).click();
    await flush();
    inDialog('Move here').click();
    await flush();
    expect(transport.sentOf('workspaces.file_link')[0]?.input).toEqual({ source_link_id: c.id, folder: 'plans' });
    expect(document.querySelector('[role=dialog]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LF-7
  // spec: ordin-desktop/components/ScreensModule#SM-LF-9
  it('Happy path — bin a folder holding links', async () => {
    const c = link('Contracts', 'designs');
    const j = link('KAN-7', 'designs', 'jira_issue');
    const { app, target, transport, setLinks } = await draw([c, j]);
    await press(target, 'designs');
    await openMenu(target, 'designs');
    await pick('Move to Bin…');
    expect(clean(document.querySelector('[role=dialog] h2')?.textContent)).toBe('Move designs and everything in it to the Bin? Its 2 links move to Documents.');
    inDialog('Move to Bin').click();
    await flush();
    expect(transport.sentOf('workspaces.bin_group')).toHaveLength(1);
    // The backend refiles the links and says the workspace changed; the tree reads them again.
    setLinks([{ ...c, filed_in: '' }, { ...j, filed_in: '' }]);
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'workspace_changed', workspace_id: WS }));
    await flush();
    const top = [...target.querySelectorAll(':scope > [role=treeitem] > .tree-group > [role=treeitem] > .tree-line .tree-row')].map((b) => clean(b.textContent));
    expect(top).toContain('Contracts');
    expect(top).toContain('KAN-7');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LF-6
  it('Happy path — add a link from a folder', async () => {
    const { app, target } = await draw([]);
    await openMenu(target, 'designs');
    await pick('Add link…');
    expect(app.screens.tabs(SCOPE).map((t) => t.key)).toEqual(['add-to-workspace:designs']);

    const sent: unknown[] = [];
    const handle = { call: async (command: string, input: unknown) => (sent.push({ command, input }), command === 'app.pick_folder' ? { kind: 'ok', result: { folder: '/Users/me/x' } } : { kind: 'ok', result: link('x', '') }) };
    const inFolder = new AddToWorkspaceModel(handle as never, WS, 'designs');
    inFolder.choose('local');
    await inFolder.chooseFolder();
    expect(sent.at(-1)).toEqual({ command: 'workspaces.add_link', input: { workspace_id: WS, location: { kind: 'local_folder', path: '/Users/me/x' }, folder: 'designs' } });
    const atTop = new AddToWorkspaceModel(handle as never, WS);
    atTop.choose('local');
    await atTop.chooseFolder();
    expect(sent.at(-1)).toEqual({ command: 'workspaces.add_link', input: { workspace_id: WS, location: { kind: 'local_folder', path: '/Users/me/x' } } });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-LF-8
  it('Edge — knowledge stays out of the tree and the picker', async () => {
    const c = link('Contracts', '');
    const { target } = await draw([c]);
    expect(names(target)).not.toContain('knowledge');
    await openMenu(target, 'Contracts');
    await pick('Move to…');
    const folders = [...document.querySelectorAll('[role=dialog] .pick-folder')].map((b) => clean(b.textContent));
    expect(folders).not.toContain('knowledge');
  });
});

describe('New folder… from the Documents row (SM-FO-3, SM-LF-1)', () => {
  it('Happy path — the new top folder is drawn at once', async () => {
    const before = [...DISK['']!];
    try {
      const { target } = await draw([]);
      await openMenu(target, 'Documents');
      await pick('New folder…');
      const field = document.querySelector<HTMLInputElement>('[role=dialog] input') as HTMLInputElement;
      field.value = 'confluence';
      field.dispatchEvent(new Event('input', { bubbles: true }));
      await flush();
      inDialog('Create').click();
      await flush();
      expect(document.querySelector('[role=dialog]')).toBeNull();
      expect(names(target)).toContain('confluence');
    } finally {
      DISK[''] = before;
    }
  });
});

describe('The grouping rule (SM-LF-2, SA-SM-LF-01)', () => {
  it('a link filed in a folder the tree knows is not there, or under knowledge, is drawn at the top', () => {
    const gone = link('Gone', 'old');
    const kept = link('Kept', 'designs');
    const knowledge = link('K', 'knowledge/x');
    const listed = new Map([['', ['designs']]]);
    expect(linksIn([gone, kept, knowledge], '', listed).map((l) => l.display_name)).toEqual(['Gone', 'K']);
    expect(linksIn([gone, kept, knowledge], 'designs', listed).map((l) => l.display_name)).toEqual(['Kept']);
    expect(linksIn([gone, kept], 'old', listed)).toEqual([]);
  });
});
