// @vitest-environment happy-dom
// Knowledge folders in the tree (ScreensModule.md SM-FO-8 to SM-FO-10): the own pages by folder, empty folders,
// New page… with its folder, the knowledge folder actions, and dragging kept inside `knowledge/`.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import type { PageListing, PageSummary } from '../src/lib/service-api/types.gen';
import { APP_KEY } from '../src/lib/shell/context';
import { editOnOpen, knowledgeTree, ownTree } from '../src/lib/shell/knowledge-tree';
import KnowledgeTreeGroup from '../src/lib/shell/KnowledgeTreeGroup.svelte';
import { dragging, dragOver, endDrag } from '../src/lib/shell/move.svelte';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import { err, event, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  endDrag();
  editOnOpen.clear();
  document.body.innerHTML = '';
});

const WS = uid('ws');
const OWN = uid('own');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();

let n = 0;
const page = (title: string, own_folder = '', extra: Partial<PageSummary> = {}): PageSummary =>
  ({ id: uid(`page-${n++}`), workspace_id: WS, title, state: 'current', tags: [], last_changed_at: '2026-02-01T10:00:00Z', own_folder, ...extra }) as PageSummary;
const listing = (own: PageSummary[]): PageListing => ({ this_workspace: own, from_other_teams: [], from_agents: [], not_adopted: [] }) as PageListing;
const folderEntry = (path: string) => ({ name: path.replace(/\/$/, '').split('/').pop(), path, is_folder: true, kind: '', place_id: OWN, size_bytes: 0, changed_at: '2026-02-01T10:00:00Z', has_versions: false });

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

type Reply = Parameters<Awaited<ReturnType<typeof appWith>>['transport']['on']>[1];

async function draw(pages: PageSummary[], options: { disk?: Record<string, string[]>; replies?: Record<string, Reply> } = {}) {
  const disk = options.disk ?? { 'knowledge/': [] };
  const { app, transport } = await appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('knowledge.list', ok(listing(pages)))
      .on('files.list_folder', (input) => ok({ items: (disk[(input as { folder: string }).folder] ?? []).map(folderEntry), next_cursor: null }))
      .on('knowledge.write', ok({ page_id: uid('new-page') }))
      .on('knowledge.get', (input) => ok({ relative_path: `knowledge/${(input as { page_id: string }).page_id}.md` }))
      .on('files.move', ok({ place_id: OWN, path: 'knowledge/vendors/x.md' }))
      .on('files.create_folder', (input) => ok({ ...folderEntry(`${(input as { parent: string }).parent}${(input as { name: string }).name}/`) }));
    for (const [command, reply] of Object.entries(options.replies ?? {})) t.on(command as never, reply);
    return t;
  });
  app.local.trees.set(WS, { places: [{ id: OWN, friendly_name: 'Pay', kind: 'workspace_folder', path: '/pay', added_at: '2026-02-01T10:00:00.000Z' }] } as never);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(KnowledgeTreeGroup as never, { target, props: { backend: app.local, workspaceId: WS } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  target.querySelector<HTMLElement>('[data-testid="knowledge-tree-toggle"]')!.click();
  await flush();
  transport.sent.length = 0;
  return { app, target, transport };
}

const rowButton = (target: HTMLElement, name: string): HTMLButtonElement =>
  [...target.querySelectorAll<HTMLButtonElement>('.tree-row')].find((b) => clean(b.textContent) === name) as HTMLButtonElement;
const rows = (target: HTMLElement): string[] => [...target.querySelectorAll('.tree-row')].map((b) => clean(b.textContent));
const items = (): string[] => [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));
async function openMenu(target: HTMLElement, name: string): Promise<void> {
  (rowButton(target, name).closest('.tree-line')?.querySelector('.tree-action') as HTMLButtonElement).click();
  await flush();
}
async function pick(label: string): Promise<void> {
  ([...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === label) as HTMLButtonElement).click();
  await flush();
}
const inDialog = (label: string): HTMLButtonElement =>
  [...document.querySelectorAll<HTMLButtonElement>('[role=dialog] button')].find((b) => (clean(b.textContent) || clean(b.getAttribute('aria-label'))) === label) as HTMLButtonElement;
async function typeInto(selector: string, value: string): Promise<void> {
  const field = document.querySelector<HTMLInputElement>(selector) as HTMLInputElement;
  field.value = value;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  await flush();
}

describe('Knowledge folders in the tree (SM-FO-8)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-8
  it('Happy path — nested knowledge pages: "suppliers" holds "rates" and their pages', async () => {
    const { target } = await draw([page('Glossary'), page('Terms', 'suppliers'), page('Rates', 'suppliers/rates')]);
    expect(rows(target)).toEqual(['Wiki', 'suppliers', 'Glossary']);
    rowButton(target, 'suppliers').click();
    await flush();
    expect(rows(target)).toEqual(['Wiki', 'suppliers', 'rates', 'Terms', 'Glossary']);
    rowButton(target, 'rates').click();
    await flush();
    expect(rows(target)).toEqual(['Wiki', 'suppliers', 'rates', 'Rates', 'Terms', 'Glossary']);
  });

  it('an empty folder under knowledge/ is drawn too', async () => {
    const { target } = await draw([page('Glossary')], { disk: { 'knowledge/': ['knowledge/empty/'] } });
    expect(rows(target)).toContain('empty');
  });

  it('folders by name before the pages of their level, ignoring case', () => {
    const tree = ownTree([page('b', 'Zeta'), page('a', 'alpha'), page('Top')], ['beta']);
    expect(tree.folders.map((f) => f.name)).toEqual(['alpha', 'beta', 'Zeta']);
    expect(tree.pages.map((p) => p.title)).toEqual(['Top']);
    expect(knowledgeTree(listing([page('Top'), page('x', 'f')])).pages.map((p) => p.title)).toEqual(['Top']);
  });

  it('each own folder level shows the 10 most recently changed first, with Show all…', async () => {
    const many = Array.from({ length: 12 }, (_, i) => page(`p${String(i).padStart(2, '0')}`, 'big', { last_changed_at: `2026-02-${String(i + 1).padStart(2, '0')}T10:00:00Z` }));
    const { target } = await draw(many);
    rowButton(target, 'big').click();
    await flush();
    expect(target.querySelectorAll('[data-testid="knowledge-tree-page"]')).toHaveLength(10);
    (target.querySelector('[data-testid="knowledge-tree-show-all"]') as HTMLButtonElement).click();
    await flush();
    expect(target.querySelectorAll('[data-testid="knowledge-tree-page"]')).toHaveLength(12);
  });
});

describe('New page… (SM-FO-9)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-9
  it('Happy path — a new page in a knowledge folder opens for editing', async () => {
    const { app, target, transport } = await draw([page('Terms', 'suppliers')]);
    await openMenu(target, 'suppliers');
    await pick('New page…');
    expect(clean(document.querySelector('[role=dialog] h2')?.textContent)).toBe('New wiki page');
    expect(clean(document.querySelector('[data-testid="new-page-folder"]')?.textContent)).toBe('suppliers');
    await typeInto('[role=dialog] input', 'Rates');
    inDialog('Create page').click();
    await flush();
    expect(transport.sentOf('knowledge.write')[0]?.input).toEqual({ workspace_id: WS, title: 'Rates', body_markdown: '# Rates\n', folder: 'suppliers' });
    const id = uid('new-page');
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, WS))).toBe(`knowledge:${id}`);
    expect(editOnOpen.has(id)).toBe(true);
    expect(document.querySelector('[role=dialog]')).toBeNull();
  });

  it('from the Knowledge row the page goes at the top, with no folder sent', async () => {
    const { target, transport } = await draw([]);
    await openMenu(target, 'Wiki');
    expect(items()).toEqual(['New page…', 'New folder…']);
    await pick('New page…');
    expect(clean(document.querySelector('[data-testid="new-page-folder"]')?.textContent)).toBe('Top level');
    await typeInto('[role=dialog] input', 'Glossary');
    inDialog('Create page').click();
    await flush();
    expect(transport.sentOf('knowledge.write')[0]?.input).toEqual({ workspace_id: WS, title: 'Glossary', body_markdown: '# Glossary\n' });
  });

  it('Error — a knowledge folder refused keeps the dialog open with the sentence', async () => {
    const sentence = "That folder can't hold knowledge pages. Use at most 4 folder levels with names that have no / \\ : * ? \" < > | and don't start with a dot.";
    const { target } = await draw([page('Terms', 'suppliers')], { replies: { 'knowledge.write': err('KNOW_FOLDER_INVALID', sentence) } });
    await openMenu(target, 'suppliers');
    await pick('New page…');
    await typeInto('[role=dialog] input', 'X');
    inDialog('Create page').click();
    await flush();
    expect(document.querySelector('[role=dialog]')).not.toBeNull();
    expect(clean(document.querySelector('[role=dialog]')?.textContent)).toContain("That folder can't hold knowledge pages.");
  });

  it('Change… chooses another folder below knowledge/', async () => {
    const { target, transport } = await draw([page('Terms', 'suppliers')], { disk: { 'knowledge/': ['knowledge/suppliers/', 'knowledge/vendors/'] } });
    await openMenu(target, 'Wiki');
    await pick('New page…');
    inDialog('Change…').click();
    await flush();
    const vendors = [...document.querySelectorAll<HTMLButtonElement>('.pick-folder')].find((b) => clean(b.textContent) === 'vendors') as HTMLButtonElement;
    vendors.click();
    await flush();
    inDialog('Choose').click();
    await flush();
    expect(clean(document.querySelector('[data-testid="new-page-folder"]')?.textContent)).toBe('vendors');
    await typeInto('[role=dialog] input', 'Rates');
    inDialog('Create page').click();
    await flush();
    expect(transport.sentOf('knowledge.write')[0]?.input).toMatchObject({ folder: 'vendors' });
  });
});

describe('Knowledge folder actions (SM-FO-10)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-FO-10
  it('an own knowledge folder\'s menu holds New page…, New folder…, Show in folder, Rename… and Move to Bin…', async () => {
    const { target } = await draw([page('Terms', 'suppliers')]);
    await openMenu(target, 'suppliers');
    expect(items()).toEqual(['New page…', 'New folder…', 'Show in folder', 'Rename…', 'Move to Bin…']);
  });

  it('New folder… is not offered on a folder 4 levels below knowledge/', async () => {
    const { target } = await draw([page('Deep', 'a/b/c/d')]);
    for (const name of ['a', 'b', 'c']) {
      rowButton(target, name).click();
      await flush();
    }
    await openMenu(target, 'd');
    expect(items()).not.toContain('New folder…');
    expect(items()).toContain('New page…');
  });

  it('New folder… on a knowledge folder sends files.create_folder under knowledge/', async () => {
    const { target, transport } = await draw([page('Terms', 'suppliers')]);
    await openMenu(target, 'suppliers');
    await pick('New folder…');
    await typeInto('[role=dialog] input', 'rates');
    inDialog('Create').click();
    await flush();
    expect(transport.sentOf('files.create_folder')[0]?.input).toEqual({ workspace_id: WS, place_id: OWN, parent: 'knowledge/suppliers/', name: 'rates' });
  });

  it('Edge — a page cannot be dropped into Documents', () => {
    dragging.source = { placeId: OWN, path: '', name: 'Rates', isFolder: false, knowledge: true, pageId: uid('p') };
    const e = new Event('dragover', { cancelable: true }) as DragEvent;
    Object.defineProperty(e, 'dataTransfer', { value: null });
    expect(dragOver(e, { placeId: OWN, folder: '', name: 'Workspace folder' })).toBe(false);
    expect(dragOver(e, { placeId: OWN, folder: 'designs', name: 'designs' })).toBe(false);
    expect(dragOver(e, { placeId: OWN, folder: 'knowledge/vendors', name: 'vendors' })).toBe(true);
  });

  it('a page dropped on another knowledge folder sends files.move into it', async () => {
    const rates = page('Rates', 'suppliers');
    const { target, transport } = await draw([rates, page('Terms', 'vendors')]);
    rowButton(target, 'suppliers').click();
    await flush();
    const data = { setData: () => undefined, effectAllowed: '', dropEffect: '' };
    const start = new Event('dragstart', { bubbles: true }) as DragEvent;
    Object.defineProperty(start, 'dataTransfer', { value: data });
    rowButton(target, 'Rates').dispatchEvent(start);
    const drop = new Event('drop', { bubbles: true, cancelable: true }) as DragEvent;
    Object.defineProperty(drop, 'dataTransfer', { value: data });
    rowButton(target, 'vendors').dispatchEvent(drop);
    await flush();
    expect(transport.sentOf('knowledge.get')[0]?.input).toEqual({ page_id: rates.id });
    expect(transport.sentOf('files.move')[0]?.input).toEqual({ workspace_id: WS, from_place: OWN, from: `knowledge/${rates.id}.md`, to_place: OWN, to_folder: 'knowledge/vendors/', on_clash: 'ask' });
  });

  it('the tree is read again on place_changed under knowledge/', async () => {
    const { app, transport } = await draw([page('Terms', 'suppliers')]);
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'place_changed', place_id: OWN, folders: ['designs/'] }));
    await flush();
    expect(transport.sentOf('knowledge.list')).toHaveLength(0);
    await app.local.apply(event(LOCAL, app.local.lastSeq + 1, { kind: 'place_changed', place_id: OWN, folders: ['knowledge/suppliers/'] }));
    await flush();
    expect(transport.sentOf('knowledge.list')).toHaveLength(1);
  });
});

describe('Dragging that works on macOS (SM-DND-1 to SM-DND-5)', () => {
  const data = { setData: () => undefined, effectAllowed: '', dropEffect: '' };
  function fire(node: Element, type: 'dragstart' | 'dragover' | 'drop'): DragEvent {
    const e = new Event(type, { bubbles: true, cancelable: true }) as DragEvent;
    Object.defineProperty(e, 'dataTransfer', { value: data });
    node.dispatchEvent(e);
    return e;
  }
  const row = (target: HTMLElement, name: string): HTMLElement => rowButton(target, name).closest('[role=treeitem]') as HTMLElement;
  const knowledgeRow = (target: HTMLElement): HTMLButtonElement =>
    target.querySelector('[data-testid="knowledge-tree"] > .tree-line > .tree-row') as HTMLButtonElement;

  // spec: ordin-desktop/components/ScreensModule#SM-DND-1
  // spec: ordin-desktop/components/ScreensModule#SM-DND-5
  it('Happy path — a page dragged from its row onto a knowledge folder is moved there', async () => {
    const rates = page('Rates');
    const { target, transport } = await draw([rates, page('Terms', 'suppliers')]);
    const ratesRow = row(target, 'Rates');
    expect(ratesRow.getAttribute('draggable')).toBe('true');
    expect(rowButton(target, 'Rates').hasAttribute('draggable')).toBe(false);
    fire(ratesRow, 'dragstart');
    expect(fire(rowButton(target, 'suppliers'), 'dragover').defaultPrevented).toBe(true);
    fire(rowButton(target, 'suppliers'), 'drop');
    await flush();
    expect(transport.sentOf('files.move')[0]?.input).toMatchObject({ from: `knowledge/${rates.id}.md`, to_folder: 'knowledge/suppliers/' });
  });

  it('Happy path — a folder dragged from its row onto the Knowledge row is moved to the top', async () => {
    const { target, transport } = await draw([page('Terms', 'suppliers')]);
    fire(row(target, 'suppliers'), 'dragstart');
    expect(dragging.source?.path).toBe('knowledge/suppliers');
    // A top-level folder dropped on the Knowledge row is where it already is.
    expect(fire(knowledgeRow(target), 'dragover').defaultPrevented).toBe(false);
    // A folder from deeper down is taken by the Knowledge row.
    dragging.source = { placeId: OWN, path: 'knowledge/suppliers/acme', name: 'acme', isFolder: true, knowledge: true };
    expect(fire(knowledgeRow(target), 'dragover').defaultPrevented).toBe(true);
    fire(knowledgeRow(target), 'drop');
    await flush();
    expect(transport.sentOf('files.move')[0]?.input).toMatchObject({ from: 'knowledge/suppliers/acme/', to_folder: 'knowledge/' });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DND-2
  it('Edge — a page cannot be dropped on the folder it is already in', async () => {
    const { target } = await draw([page('Rates', 'suppliers'), page('Terms', 'vendors')]);
    rowButton(target, 'suppliers').click();
    await flush();
    fire(row(target, 'Rates'), 'dragstart');
    const over = fire(rowButton(target, 'suppliers'), 'dragover');
    await flush();
    expect(over.defaultPrevented).toBe(false);
    expect(rowButton(target, 'suppliers').classList.contains('drop-target')).toBe(false);
    expect(fire(rowButton(target, 'vendors'), 'dragover').defaultPrevented).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DND-3
  it('Edge — with no own folder place known, no own row can be dragged', async () => {
    const { app, target } = await draw([page('Rates', 'suppliers')]);
    app.local.trees.set(WS, { places: [] } as never);
    await flush();
    expect(row(target, 'suppliers').getAttribute('draggable')).toBe('false');
    fire(row(target, 'suppliers'), 'dragstart');
    expect(dragging.source).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DND-4
  it('Error — a refused drop is said under the row dropped on, and announced', async () => {
    const sentence = 'Ordin could not move it there.';
    const { target } = await draw([page('Rates'), page('Terms', 'suppliers')], { replies: { 'files.move': err('FILE_MOVE_FAILED', sentence) } });
    fire(row(target, 'Rates'), 'dragstart');
    fire(rowButton(target, 'suppliers'), 'drop');
    await flush();
    const alert = row(target, 'suppliers').querySelector('[role=alert]');
    expect(alert).not.toBeNull();
  });
});
