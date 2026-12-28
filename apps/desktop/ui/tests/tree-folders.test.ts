// @vitest-environment happy-dom
// Folders as first-class rows under Documents (ScreensModule.md SM-FO-1 to SM-FO-7, SM-FO-11, SM-FO-12): one
// test per scenario of the amendment for these rows, plus the rules the dialogs share. In the own folder a
// folder row is a group, so New folder…, Rename…, Move to Bin… and Undo send the group commands (SM-GR-2,
// SM-GR-3); the group scenarios themselves are in `groups-tree.test.ts`.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import DocumentsTreeGroup from '../src/lib/shell/DocumentsTreeGroup.svelte';
import { documentsFolder, newDocument, openToEdit, unfolded } from '../src/lib/shell/folders.svelte';
import { endDrag } from '../src/lib/shell/move.svelte';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import TreeFolder from '../src/lib/shell/TreeFolder.svelte';
import { err, event, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  endDrag();
  unfolded.clear();
  newDocument.at = null;
  openToEdit.clear();
  documentsFolder.clear();
  document.body.innerHTML = '';
});

const WS = uid('ws');
const OWN = uid('place');
const SCOPE = ScreenAreaState.scope(LOCAL, WS);
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const entry = (name: string, path: string, is_folder: boolean) =>
  ({ name, path, is_folder, kind: is_folder ? '' : 'md', place_id: OWN, size_bytes: 1, changed_at: '2026-12-01T10:00:00Z', has_versions: false });

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

type Reply = Parameters<Awaited<ReturnType<typeof appWith>>['transport']['on']>[1];

/** The folders on disk, by folder; a test changes them to stand for another app's writes. */
let disk: Record<string, ReturnType<typeof entry>[]> = {};
/** The groups with no folder on disk, by parent (no trailing `/`). */
let groups: Record<string, { path: string; name: string; has_folder: boolean }[]> = {};

async function draw(options: { replies?: Record<string, Reply>; movable?: boolean; group?: boolean } = {}) {
  disk = {
    '': [entry('designs', 'designs/', true), entry('inbox', 'inbox/', true), entry('knowledge', 'knowledge/', true), entry('notes.md', 'notes.md', false)],
    'designs/': [entry('a.md', 'designs/a.md', false)],
    'inbox/': [],
    'knowledge/': [entry('a.md', 'knowledge/a.md', false)],
  };
  groups = {};
  const { app, transport } = await appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('files.list_folder', (input) => ok({ items: disk[(input as { folder: string }).folder] ?? [], next_cursor: null }))
      .on('workspaces.links', ok([]))
      .on('files.create_folder', (input) => {
        const i = input as { parent: string; name: string };
        const made = entry(i.name, `${i.parent}${i.name}/`, true);
        disk[i.parent] = [...(disk[i.parent] ?? []), made];
        disk[`${i.parent}${i.name}/`] = [];
        return ok(made);
      })
      .on('workspaces.groups', (input) => ok(groups[(input as { parent: string }).parent] ?? []))
      .on('workspaces.create_group', (input) => {
        const i = input as { parent: string; name: string };
        const made = { path: i.parent === '' ? i.name : `${i.parent}/${i.name}`, name: i.name, has_folder: false };
        groups[i.parent] = [...(groups[i.parent] ?? []), made];
        return ok(made);
      })
      .on('workspaces.rename_group', (input) => ok({ path: (input as { new_name: string }).new_name, name: (input as { new_name: string }).new_name, has_folder: true }))
      .on('workspaces.bin_group', ok({ workspace_id: WS, path: 'designs', folder_ticket: { place_id: OWN, path: 'designs/', files: [{ place_id: OWN, path: 'designs/a.md', file_version_id: uid('v') }, { place_id: OWN, path: 'designs/b.md', file_version_id: uid('v') }, { place_id: OWN, path: 'designs/c.md', file_version_id: uid('v') }], folders: ['designs/'] } }))
      .on('workspaces.restore_group', ok({ path: 'designs', name: 'designs', has_folder: true }))
      .on('files.rename', (input) => ok({ place_id: OWN, path: `${(input as { new_name: string }).new_name}/` }))
      .on('files.move_folder_to_bin', ok({ place_id: OWN, path: 'designs/', files: [{ place_id: OWN, path: 'designs/a.md', file_version_id: uid('v') }, { place_id: OWN, path: 'designs/b.md', file_version_id: uid('v') }, { place_id: OWN, path: 'designs/c.md', file_version_id: uid('v') }], folders: ['designs/'] }))
      .on('files.restore_folder_from_bin', ok(entry('designs', 'designs/', true)))
      .on('app.pick_files', ok({ files: ['/Users/me/x.pdf', '/Users/me/y.pdf'] }))
      .on('files.create_document', (input) => {
        const i = input as { folder: string; name: string };
        const name = /\.[a-z]+$/i.test(i.name) ? i.name : `${i.name}.md`;
        const made = entry(name, `${i.folder}${name}`, false);
        disk[i.folder] = [...(disk[i.folder] ?? []), made];
        return ok(made);
      })
      .on('files.import', ok([]))
      .on('files.show_in_folder', ok({}));
    for (const [command, reply] of Object.entries(options.replies ?? {})) t.on(command as never, reply);
    return t;
  });
  app.local.trees.set(WS, { places: [{ id: OWN, friendly_name: 'Pay', kind: 'workspace_folder', path: '/pay', added_at: '2026-12-01T10:00:00.000Z' }] } as never);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = options.group
    ? mount(DocumentsTreeGroup as never, { target, props: { backend: app.local, workspaceId: WS, initiallyOpen: true } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) })
    : mount(TreeFolder as never, { target, props: { backend: app.local, workspaceId: WS, placeId: OWN, movable: options.movable ?? true } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  transport.sent.length = 0;
  return { app, transport, target };
}

const rowOf = (target: HTMLElement, name: string): HTMLElement =>
  [...target.querySelectorAll<HTMLElement>('.tree-line')].find((l) => clean(l.querySelector('.tree-row')?.textContent) === name) as HTMLElement;
const names = (target: HTMLElement): string[] => [...target.querySelectorAll('.tree-row')].map((b) => clean(b.textContent));
const items = (): string[] => [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));
const inDialog = (label: string): HTMLButtonElement =>
  [...document.querySelectorAll<HTMLButtonElement>('[role=dialog] button')].find((b) => (clean(b.textContent) || clean(b.getAttribute('aria-label'))) === label) as HTMLButtonElement;
async function openMenu(target: HTMLElement, name: string): Promise<void> {
  const row = rowOf(target, name);
  ((row.querySelector('.tree-action[aria-haspopup]') ?? row.querySelector('.tree-action')) as HTMLButtonElement).click();
  await flush();
}
async function pick(label: string): Promise<void> {
  ([...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === label) as HTMLButtonElement).click();
  await flush();
}
async function typeName(text: string): Promise<void> {
  const field = document.querySelector<HTMLInputElement>('[role=dialog] input') as HTMLInputElement;
  field.value = text;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  await flush();
}
async function press(label: string): Promise<void> {
  inDialog(label).click();
  await flush();
}

describe('The menus (SM-FO-1)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-1
  it('a folder row of the own folder holds Open, New folder…, Add files…, the existing items, Rename… and Move to Bin…, in that order', async () => {
    const { target } = await draw();
    await openMenu(target, 'designs');
    expect(items()).toEqual(['Open', 'New document…', 'New folder…', 'Add files…', 'Add to the wiki', 'Show in folder', 'Move to…', 'Rename…', 'Move to Bin…']);
    expect([...document.querySelectorAll('[role=menuitem]')].at(-1)?.classList.contains('danger')).toBe(true);
  });

  it('Edge — not offered on a place that may not be changed', async () => {
    const { target } = await draw({ movable: false });
    await openMenu(target, 'designs');
    for (const item of ['Open', 'New document…', 'New folder…', 'Add files…', 'Rename…', 'Move to Bin…']) expect(items()).not.toContain(item);
  });

  // SM-LF-1: the own folder's root items are on the Documents row.
  // spec: ordin-desktop/components/ScreensModule#SM-LF-1
  it('the Documents row has a ⋯ menu with Open, New folder…, Add files… and Show in folder', async () => {
    const { target } = await draw({ group: true });
    await openMenu(target, 'Documents');
    expect(items()).toEqual(['Open', 'New document…', 'New folder…', 'Add files…', 'Show in folder']);
  });
});

describe('Open (SM-FO-2)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-2
  it('Happy path — Open shows the folder in the documents screen of its place', async () => {
    const { app, target } = await draw();
    await openMenu(target, 'designs');
    await pick('Open');
    expect(app.screens.tabs(SCOPE).map((t) => t.key)).toEqual([`documents:${OWN}`]);
    expect(documentsFolder.get(`${LOCAL}:${OWN}`)?.folder).toBe('designs');
  });
});

describe('New folder… (SM-FO-3)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-3
  // SM-GR-2: in the own folder the new folder is a group.
  // spec: ordin-desktop/components/ScreensModule#SM-GR-2
  it('Happy path — a nested folder: sent with its parent, the parent unfolds and the new row takes focus', async () => {
    const { target, transport } = await draw();
    await openMenu(target, 'designs');
    await pick('New folder…');
    expect(clean(document.querySelector('[role=dialog] h2')?.textContent)).toBe('New folder in designs');
    expect(inDialog('Create').disabled).toBe(true);
    await typeName('2026');
    await press('Create');
    expect(transport.sentOf('workspaces.create_group')[0]?.input).toEqual({ workspace_id: WS, parent: 'designs', name: '2026' });
    expect(transport.sentOf('files.create_folder')).toHaveLength(0);
    expect(document.querySelector('[role=dialog]')).toBeNull();
    expect(names(target)).toContain('2026');
    expect(document.activeElement?.getAttribute('data-row-key')).toBe(`${OWN}:designs/2026`);
  });

  it('Error — a name already there keeps the dialog open with the sentence', async () => {
    const { target } = await draw({ replies: { 'workspaces.create_group': err('WS_GROUP_EXISTS', "There's already a folder called { $name } here.") } });
    await openMenu(target, 'designs');
    await pick('New folder…');
    await typeName('2026');
    await press('Create');
    expect(document.querySelector('[role=dialog]')).not.toBeNull();
    // The backend's sentence names no one; the dialog names what was typed.
    expect(clean(document.querySelector('[role=dialog]')?.textContent)).toContain("There's already a folder called 2026 here.");
    expect(document.querySelector('[role=dialog]')?.textContent).not.toContain('$name');
  });

  it('Cancel sends nothing', async () => {
    const { target, transport } = await draw();
    await openMenu(target, 'designs');
    await pick('New folder…');
    await typeName('x');
    await press('Cancel');
    expect(transport.sentOf('workspaces.create_group')).toHaveLength(0);
    expect(document.querySelector('[role=dialog]')).toBeNull();
  });
});

describe('Rename… (SM-FO-4)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-4
  it('Happy path — rename follows open tabs', async () => {
    const { app, target, transport } = await draw();
    app.screens.open(SCOPE, `document:${OWN}:designs/a.md`);
    await openMenu(target, 'designs');
    await pick('Rename…');
    expect(clean(document.querySelector('[role=dialog] h2')?.textContent)).toBe('Rename designs');
    expect(document.querySelector<HTMLInputElement>('[role=dialog] input')?.value).toBe('designs');
    await typeName('plans');
    await press('Rename');
    // SM-GR-3: in the own folder the rename is the group's.
    expect(transport.sentOf('workspaces.rename_group')[0]?.input).toEqual({ workspace_id: WS, path: 'designs', new_name: 'plans' });
    expect(app.screens.tabs(SCOPE).map((t) => t.key)).toEqual([`document:${OWN}:plans/a.md`]);
  });
});

describe('Move to Bin… (SM-FO-5)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-5
  it('Happy path — bin and undo', async () => {
    const { app, target, transport } = await draw();
    app.screens.open(SCOPE, `document:${OWN}:designs/a.md`);
    await openMenu(target, 'designs');
    await pick('Move to Bin…');
    expect(clean(document.querySelector('[role=dialog] h2')?.textContent)).toBe('Move designs and everything in it to the Bin?');
    await press('Move to Bin');
    // SM-GR-3: in the own folder the group goes to the Bin, its folder with it.
    expect(transport.sentOf('workspaces.bin_group')[0]?.input).toEqual({ workspace_id: WS, path: 'designs' });
    expect(clean(target.textContent)).toContain('Moved designs and 3 files to the Bin.');
    expect(app.screens.tabs(SCOPE)).toHaveLength(0);
    const undo = [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Undo') as HTMLButtonElement;
    undo.click();
    await flush();
    expect(transport.sentOf('workspaces.restore_group')[0]?.input).toEqual({ ticket: expect.objectContaining({ path: 'designs' }) });
    expect(clean(target.textContent)).not.toContain('Moved designs and 3 files to the Bin.');
  });

  it('Error — a refusal is drawn in the question, which stays open', async () => {
    const { target } = await draw({ replies: { 'workspaces.bin_group': err('FILE_FOLDER_TOO_LARGE', 'That folder holds 5001 files, too many to move to the Bin from here.') } });
    await openMenu(target, 'designs');
    await pick('Move to Bin…');
    await press('Move to Bin');
    expect(clean(document.querySelector('[role=dialog]')?.textContent)).toContain('too many to move to the Bin');
  });
});

describe('Add files… and the folder picker (SM-FO-6, SM-FO-7)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-6
  // spec: ordin-desktop/components/ScreensModule#SM-FO-7
  it('Happy path — add files into a new folder made in the picker', async () => {
    const { target, transport } = await draw();
    await openMenu(target, 'inbox');
    await pick('Add files…');
    expect(clean(document.querySelector('[role=dialog] h2')?.textContent)).toBe('Choose a folder');
    // The picker opens on the row's folder, already chosen; New folder… makes "2026" in it and chooses it.
    await press('New folder…');
    await typeName('2026');
    await press('Create');
    await press('Add here');
    expect(transport.sentOf('workspaces.create_group')[0]?.input).toEqual({ workspace_id: WS, parent: 'inbox', name: '2026' });
    expect(transport.sentOf('files.import')[0]?.input).toEqual({ place_id: OWN, folder: 'inbox/2026/', sources: ['/Users/me/x.pdf', '/Users/me/y.pdf'] });
    expect(document.querySelector('[role=dialog]')).toBeNull();
  });

  it('Edge — no files chosen: no dialog opens and nothing else is sent', async () => {
    const { target, transport } = await draw({ replies: { 'app.pick_files': ok({ files: [] }) } });
    await openMenu(target, 'inbox');
    await pick('Add files…');
    expect(document.querySelector('[role=dialog]')).toBeNull();
    expect(transport.sent.map((s) => s.command)).toEqual(['app.pick_files']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FO-12
  it('Edge — the picker leaves out the own folder\'s knowledge folder', async () => {
    const { target } = await draw();
    await openMenu(target, 'inbox');
    await pick('Add files…');
    // The picker opens unfolded down to the row's folder.
    const shown = [...document.querySelectorAll('.pick-folder')].map((b) => clean(b.textContent));
    expect(shown).toContain('designs');
    expect(shown).not.toContain('knowledge');
  });
});

describe('The tree follows the disk (SM-FO-11)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-11
  it('Happy path — a file added by another app appears', async () => {
    const { app, target } = await draw();
    (rowOf(target, 'inbox').querySelector('.tree-row') as HTMLButtonElement).click();
    await flush();
    expect(names(target)).not.toContain('new.pdf');
    disk['inbox/'] = [entry('new.pdf', 'inbox/new.pdf', false)];
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'place_changed', place_id: OWN, folders: ['inbox/'] }));
    await flush();
    expect(names(target)).toContain('new.pdf');
  });

  it('["*"] reads every unfolded level of that place; another place changes nothing', async () => {
    const { app, target, transport } = await draw();
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'place_changed', place_id: uid('other'), folders: ['*'] }));
    await flush();
    expect(transport.sentOf('files.list_folder')).toHaveLength(0);
    disk[''] = [...(disk[''] ?? []), entry('b.md', 'b.md', false)];
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'place_changed', place_id: OWN, folders: ['*'] }));
    await flush();
    expect(names(target)).toContain('b.md');
  });
});

describe('Knowledge stays out of Documents (SM-FO-12)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-12
  it('Edge — the tree lists notes.md and nothing under knowledge/', async () => {
    const { target } = await draw();
    expect(names(target)).toContain('notes.md');
    expect(names(target)).not.toContain('knowledge');
  });
});

describe('New document… (SM-ND-1 to SM-ND-3)', () => {
  const field = (): HTMLInputElement | null => document.querySelector<HTMLInputElement>('.new-document input');
  const typeIn = async (text: string): Promise<void> => {
    const f = field() as HTMLInputElement;
    f.value = text;
    f.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
  };
  const key = async (k: string): Promise<void> => {
    field()?.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));
    await flush();
  };
  const begin = async (row: string, options: Parameters<typeof draw>[0] = {}) => {
    const made = await draw(options);
    await openMenu(made.target, row);
    await pick('New document…');
    return made;
  };

  // Scenario: Happy path — a note
  // spec: ordin-desktop/components/ScreensModule#SM-ND-2
  // spec: ordin-desktop/components/ScreensModule#SM-ND-3
  it('types the name in the folder, makes the document, and opens it ready to edit', async () => {
    const { app, transport, target } = await begin('designs');
    expect(document.activeElement).toBe(field());
    expect(clean(field()?.getAttribute('aria-label'))).toBe('Name of the new document in designs');
    // At the top of the folder's files.
    expect(field()?.closest('.tree-group')?.querySelector('.new-document ~ .tree-leaf')?.textContent).toContain('a.md');
    await typeIn(' monday ');
    expect(clean(document.querySelector('.creates')?.textContent)).toBe('Creates monday.md');
    await key('Enter');
    expect(transport.sentOf('files.create_document').map((e) => e.input)).toEqual([{ workspace_id: WS, place_id: OWN, folder: 'designs/', name: 'monday' }]);
    expect(field()).toBeNull();
    expect(names(target)).toContain('monday.md');
    expect(app.screens.front(SCOPE)).toBe(`document:${OWN}:designs/monday.md`);
    expect(openToEdit.has(`${OWN}:designs/monday.md`)).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ND-1
  it('is on a file’s row for its folder, and on the Documents row for the top', async () => {
    await begin('notes.md');
    await typeIn('prices.csv');
    expect(document.querySelector('.creates')).toBeNull();
    expect(clean(field()?.getAttribute('aria-label'))).toBe('Name of the new document in Documents');
    void unmount(drawn as never);
    drawn = null;
    expect(newDocument.at).toBeNull();
    const { transport } = await begin('Documents', { group: true });
    await typeIn('Plan 1.2');
    expect(clean(document.querySelector('.creates')?.textContent)).toBe('Creates Plan 1.2.md');
    await key('Enter');
    expect(transport.sentOf('files.create_document')[0]?.input).toMatchObject({ folder: '', name: 'Plan 1.2' });
  });

  // Scenario: Edge case — Escape
  // spec: ordin-desktop/components/ScreensModule#SM-ND-2
  it('Escape and an empty field make nothing, and Escape gives the focus back to the folder', async () => {
    const { transport, target } = await begin('designs');
    await typeIn('mon');
    await key('Escape');
    expect([field(), transport.sentOf('files.create_document').length]).toEqual([null, 0]);
    expect(document.activeElement).toBe(rowOf(target, 'designs').querySelector('.tree-row'));
    await openMenu(target, 'designs');
    await pick('New document…');
    field()?.blur();
    await flush();
    expect([field(), transport.sentOf('files.create_document').length]).toEqual([null, 0]);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ND-2
  it('leaving the field with a name in it makes the document once', async () => {
    const { transport } = await begin('designs');
    await typeIn('monday');
    field()?.blur();
    await flush();
    expect([field(), transport.sentOf('files.create_document').length]).toEqual([null, 1]);
  });

  // Scenario: Error path — the name is taken
  // spec: ordin-desktop/components/ScreensModule#SM-ND-2
  it('a refusal keeps the field with its name, and leaving it does not send the name again', async () => {
    const { app, transport } = await begin('designs', { replies: { 'files.create_document': err('FILE_MOVE_NAME_TAKEN', 'taken') } });
    await typeIn('A.md');
    await key('Enter');
    expect(clean(document.querySelector('.new-document .error-line')?.textContent)).toContain("There's already something called A.md there.");
    expect([field()?.value, document.activeElement === field()]).toEqual(['A.md', true]);
    field()?.blur();
    await flush();
    expect([field(), transport.sentOf('files.create_document').length, app.screens.front(SCOPE)]).toEqual([null, 1, null]);
  });
});
