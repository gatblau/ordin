// @vitest-environment happy-dom
// The folders of the Documents tree are groups (ScreensModule.md SM-GR-1 to SM-GR-8): one test per Gherkin
// scenario of the amendment, plus the pickers (SM-GR-5), following changes (SM-GR-7) and the name already
// there (SM-GR-2).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import DocumentsTreeGroup from '../src/lib/shell/DocumentsTreeGroup.svelte';
import { endLinkDrag } from '../src/lib/shell/filing.svelte';
import { documentsFolder, unfolded } from '../src/lib/shell/folders.svelte';
import { endDrag } from '../src/lib/shell/move.svelte';
import type { SourceLink } from '../src/lib/service-api/types.gen';
import { err, event, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';
import { loadFolder } from '../src/lib/views/fixed/lists.svelte';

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
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const entry = (name: string, path: string, is_folder: boolean) =>
  ({ name, path, is_folder, kind: is_folder ? '' : 'md', place_id: OWN, size_bytes: 1, changed_at: '2026-02-28T10:00:00Z', has_versions: false });
const link = (name: string, filed_in: string): SourceLink =>
  ({ id: uid(name), workspace_id: WS, kind: 'confluence_location', origin_location: `https://acme.atlassian.net/wiki/${name}`, display_name: name, state: 'active', added_at: '2026-02-28T10:00:00.000Z', filed_in }) as SourceLink;
const PLACE = { id: OWN, friendly_name: 'Pay', kind: 'workspace_folder', path: '/pay', added_at: '2026-02-28T10:00:00.000Z' };
type Group = { path: string; name: string; has_folder: boolean };

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

type Reply = Parameters<Awaited<ReturnType<typeof appWith>>['transport']['on']>[1];

/** The folders on disk; a folder not listed here is not on disk (`FILE_NOT_FOUND`), as for a group with no folder. */
let disk: Record<string, ReturnType<typeof entry>[]> = {};
/** The groups with no folder on disk, by parent (`workspaces.groups`). */
let groups: Record<string, Group[]> = {};

async function draw(options: { links?: SourceLink[]; groups?: Record<string, Group[]>; replies?: Record<string, Reply> } = {}) {
  disk = {
    '': [entry('.ordin', '.ordin/', true), entry('designs', 'designs/', true), entry('knowledge', 'knowledge/', true), entry('notes.md', 'notes.md', false)],
    '.ordin/': [entry('groups.md', '.ordin/groups.md', false)],
    'designs/': [entry('a.md', 'designs/a.md', false)],
    'knowledge/': [],
  };
  groups = options.groups ?? {};
  let current = options.links ?? [];
  const { app, transport } = await appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('files.list_folder', (input) => {
        const items = disk[(input as { folder: string }).folder];
        return items === undefined ? err('FILE_NOT_FOUND', 'That file or folder is no longer there.') : ok({ items, next_cursor: null });
      })
      .on('workspaces.links', () => ok(current))
      .on('workspaces.working_copy_items', ok([]))
      // workspace_changed reads the tree again; it keeps the own folder.
      .on('workspaces.tree', ok({ places: [PLACE] }))
      .on('workspaces.file_link', (input) => {
        const i = input as { source_link_id: string; folder: string };
        current = current.map((l) => (l.id === i.source_link_id ? { ...l, filed_in: i.folder } : l));
        return ok(current.find((l) => l.id === i.source_link_id));
      })
      .on('workspaces.groups', (input) => ok(groups[(input as { parent: string }).parent] ?? []))
      .on('workspaces.create_group', (input) => {
        const i = input as { parent: string; name: string };
        const made = { path: i.parent === '' ? i.name : `${i.parent}/${i.name}`, name: i.name, has_folder: false };
        groups[i.parent] = [...(groups[i.parent] ?? []), made];
        return ok(made);
      })
      .on('workspaces.bin_group', (input) => {
        const path = (input as { path: string }).path;
        groups[''] = (groups[''] ?? []).filter((g) => g.path !== path);
        return ok({ workspace_id: WS, path });
      })
      .on('workspaces.restore_group', (input) => {
        const path = (input as { ticket: { path: string } }).ticket.path;
        const back = { path, name: path, has_folder: false };
        groups[''] = [...(groups[''] ?? []), back];
        return ok(back);
      })
      .on('files.show_in_folder', ok({}));
    for (const [command, reply] of Object.entries(options.replies ?? {})) t.on(command as never, reply);
    return t;
  });
  app.local.trees.set(WS, { places: [PLACE] } as never);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(DocumentsTreeGroup as never, { target, props: { backend: app.local, workspaceId: WS, initiallyOpen: true } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  transport.sent.length = 0;
  return { app, transport, target };
}

const rowOf = (target: HTMLElement, name: string): HTMLElement =>
  [...target.querySelectorAll<HTMLElement>('.tree-line')].find((l) => clean(l.querySelector('.tree-row')?.textContent) === name) as HTMLElement;
const names = (target: HTMLElement): string[] => [...target.querySelectorAll('.tree-row')].map((b) => clean(b.textContent));
const items = (): string[] => [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));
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
async function typeName(text: string): Promise<void> {
  const field = document.querySelector<HTMLInputElement>('[role=dialog] input') as HTMLInputElement;
  field.value = text;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  await flush();
}
function drag(row: HTMLElement, kind: string): void {
  row.dispatchEvent(new Event(kind, { bubbles: true, cancelable: true }));
}
const CONFLUENCE: Group = { path: 'confluence', name: 'confluence', has_folder: false };

describe('Groups in the tree (SM-GR)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-GR-1
  // spec: ordin-desktop/components/ScreensModule#SM-GR-2
  it('Happy path — a group for Confluence pages', async () => {
    const c = link('C', '');
    const { app, target, transport } = await draw({ links: [c] });
    await openMenu(target, 'Documents');
    await pick('New folder…');
    await typeName('confluence');
    inDialog('Create').click();
    await flush();
    expect(transport.sentOf('workspaces.create_group')[0]?.input).toEqual({ workspace_id: WS, parent: '', name: 'confluence' });
    expect(transport.sentOf('files.create_folder')).toHaveLength(0);
    expect(document.querySelector('[role=dialog]')).toBeNull();
    // Drawn at once among the folders, sorted with them by name.
    const order = names(target);
    expect(order.indexOf('confluence')).toBeGreaterThan(-1);
    expect(order.indexOf('confluence')).toBeLessThan(order.indexOf('designs'));

    drag(rowOf(target, 'C').querySelector('.tree-row') as HTMLElement, 'dragstart');
    const row = rowOf(target, 'confluence').querySelector('.tree-row') as HTMLElement;
    drag(row, 'dragover');
    drag(row, 'drop');
    await flush();
    expect(transport.sentOf('workspaces.file_link')[0]?.input).toEqual({ source_link_id: c.id, folder: 'confluence' });
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'workspace_changed', workspace_id: WS }));
    await flush();
    // The group has no folder on disk: inside it, the link and no refusal.
    if (!names(target).slice(names(target).indexOf('confluence') + 1).includes('C')) await press(target, 'confluence');
    const after = names(target);
    expect(after.indexOf('C')).toBeGreaterThan(after.indexOf('confluence'));
    expect(clean(target.textContent)).not.toContain('no longer there');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-GR-2
  it('Error — a group name already there keeps the dialog open with the sentence', async () => {
    const { target } = await draw({ replies: { 'workspaces.create_group': err('WS_GROUP_EXISTS', "There's already a folder called { $name } here.") } });
    await openMenu(target, 'Documents');
    await pick('New folder…');
    await typeName('designs');
    inDialog('Create').click();
    await flush();
    expect(document.querySelector('[role=dialog]')).not.toBeNull();
    expect(clean(document.querySelector('[role=dialog]')?.textContent)).toContain("There's already a folder called designs here.");
  });

  // spec: ordin-desktop/components/ScreensModule#SM-GR-4
  it('A group without a folder has no Show in Finder', async () => {
    const { target } = await draw({ groups: { '': [CONFLUENCE] } });
    await openMenu(target, 'confluence');
    expect(items()).not.toContain('Show in folder');
    // User decision 2026-02-28: no Move to…, Publish this folder automatically… or dragging either.
    expect(items()).not.toContain('Move to…');
    expect(items().some((i) => i.startsWith('Publish this folder'))).toBe(false);
    expect((rowOf(target, 'confluence').closest('[role=treeitem]') as HTMLElement).getAttribute('draggable')).toBe('false');
    expect(items()).toContain('Open');
    expect(items()).toContain('Add files…');
    // A group whose folder is on disk keeps it.
    await openMenu(target, 'designs');
    expect(items()).toContain('Show in folder');
    expect(items()).toContain('Move to…');
    expect((rowOf(target, 'designs').closest('[role=treeitem]') as HTMLElement).getAttribute('draggable')).toBe('true');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-GR-3
  it('Bin and Undo a group', async () => {
    const { target, transport } = await draw({ groups: { '': [CONFLUENCE] } });
    await openMenu(target, 'confluence');
    await pick('Move to Bin…');
    inDialog('Move to Bin').click();
    await flush();
    expect(transport.sentOf('workspaces.bin_group')[0]?.input).toEqual({ workspace_id: WS, path: 'confluence' });
    expect(clean(target.textContent)).toContain('Moved confluence to the Bin.');
    expect(names(target)).not.toContain('confluence');
    const undo = [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Undo') as HTMLButtonElement;
    undo.click();
    await flush();
    expect(transport.sentOf('workspaces.restore_group')[0]?.input).toEqual({ ticket: { workspace_id: WS, path: 'confluence' } });
    expect(names(target)).toContain('confluence');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-GR-6
  it('The listing stays out of sight', async () => {
    const c = link('C', '');
    const { target } = await draw({ links: [c] });
    expect(names(target)).not.toContain('.ordin');
    expect(names(target)).not.toContain('groups.md');
    await openMenu(target, 'C');
    await pick('Move to…');
    const folders = [...document.querySelectorAll('[role=dialog] .pick-folder')].map((b) => clean(b.textContent));
    expect(folders).not.toContain('.ordin');
  });
});

describe('Pickers and following changes (SM-GR-5, SM-GR-7)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-GR-5
  it('Happy path — the folder picker lists the groups under Documents with the folders', async () => {
    const c = link('C', '');
    const { target, transport } = await draw({ links: [c], groups: { '': [CONFLUENCE] } });
    await openMenu(target, 'C');
    await pick('Move to…');
    const folders = [...document.querySelectorAll('[role=dialog] .pick-folder')].map((b) => clean(b.textContent));
    expect(folders).toEqual(['Documents', 'confluence', 'designs']);
    expect(transport.sentOf('workspaces.groups').map((s) => s.input)).toContainEqual({ workspace_id: WS, parent: '' });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-GR-7
  it('Happy path — a group made elsewhere appears on workspace_changed', async () => {
    const { app, target } = await draw();
    expect(names(target)).not.toContain('confluence');
    groups[''] = [CONFLUENCE];
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'workspace_changed', workspace_id: WS }));
    await flush();
    expect(names(target)).toContain('confluence');
  });
});

describe('The Documents screen at a group (SM-GR-4)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-GR-4
  it('Edge — a group with no folder shows no files and no refusal', async () => {
    const handle = { call: async () => ({ kind: 'error', error: { code: 'FILE_NOT_FOUND', message: 'gone' } }) };
    expect(await loadFolder(handle as never, OWN, 'confluence/', true)).toEqual({ error: null, rows: [] });
    // Outside the own folder the refusal stays.
    expect((await loadFolder(handle as never, OWN, 'confluence/', false)).error?.code).toBe('FILE_NOT_FOUND');
  });
});
