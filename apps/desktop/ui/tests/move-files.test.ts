// @vitest-environment happy-dom
// Move to…, dragging in the tree and Show in Finder (ScreensModule.md SM-MV-1 to SM-MV-8): one test per
// scenario of the amendment, plus the rules the dialog and the drop share.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import DocumentsTreeGroup from '../src/lib/shell/DocumentsTreeGroup.svelte';
import { canMoveInto, dragging, endDrag } from '../src/lib/shell/move.svelte';
import TreeFolder from '../src/lib/shell/TreeFolder.svelte';
import { err, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  endDrag();
  document.body.innerHTML = '';
});

const WS = uid('ws');
const OWN = uid('place');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const entry = (name: string, path: string, is_folder: boolean) =>
  ({ name, path, is_folder, kind: is_folder ? '' : 'md', place_id: OWN, size_bytes: 1, changed_at: '2026-12-01T10:00:00Z', has_versions: false });
const DOC = entry('a.md', 'a.md', false);
const DESIGNS = entry('designs', 'designs/', true);

async function flush(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    await settle();
    flushSync();
  }
}

type MoveReply = Parameters<Awaited<ReturnType<typeof appWith>>['transport']['on']>[1];

async function draw(options: { move?: MoveReply; show?: MoveReply; movable?: boolean } = {}) {
  const { app, transport } = await appWith((t) =>
    t
      .on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('files.list_folder', (input) => ok({ items: (input as { folder: string }).folder === '' ? [DESIGNS, DOC] : [], next_cursor: null }))
      .on('workspaces.links', ok([]))
      .on('files.move', options.move ?? ok({ place_id: OWN, path: 'designs/a.md' }))
      .on('files.show_in_folder', options.show ?? ok({})),
  );
  app.local.trees.set(WS, { places: [{ id: OWN, friendly_name: 'Pay', kind: 'workspace_folder', path: '/pay', added_at: '2026-12-01T10:00:00.000Z' }] } as never);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(TreeFolder as never, {
    target,
    props: { backend: app.local, workspaceId: WS, placeId: OWN, movable: options.movable ?? true } as never,
    context: new Map<unknown, unknown>([[APP_KEY, app]]),
  });
  await flush();
  transport.sent.length = 0;
  return { app, transport, target };
}

const rowOf = (target: HTMLElement, name: string): HTMLElement =>
  [...target.querySelectorAll<HTMLElement>('.tree-line')].find((l) => clean(l.querySelector('.tree-row')?.textContent) === name) as HTMLElement;
const items = (): string[] => [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));
/** By its words; a button without words by its name. */
const byLabel = (label: string, within = 'button'): HTMLButtonElement => {
  const all = [...document.querySelectorAll<HTMLButtonElement>(within)];
  return (all.find((b) => clean(b.textContent) === label) ?? all.find((b) => clean(b.getAttribute('aria-label')) === label)) as HTMLButtonElement;
};
const button = (label: string): HTMLButtonElement => byLabel(label);
async function openMenu(target: HTMLElement, name: string): Promise<void> {
  (rowOf(target, name).querySelector('.tree-action') as HTMLButtonElement).click();
  await flush();
}
async function pick(label: string): Promise<void> {
  ([...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === label) as HTMLButtonElement).click();
  await flush();
}
async function chooseDesignsAndMove(): Promise<void> {
  // The own folder's twisty opens it; "designs" is chosen; Move here sends.
  (document.querySelector('.move-twisty') as HTMLButtonElement).click();
  await flush();
  const inDialog = (label: string) => byLabel(label, '[role=dialog] button');
  inDialog('designs').click();
  await flush();
  inDialog('Move here').click();
  await flush();
}
function drag(row: HTMLElement, type: 'dragstart' | 'dragover' | 'drop'): DragEvent {
  const event = new Event(type, { bubbles: true, cancelable: true }) as DragEvent;
  Object.defineProperty(event, 'dataTransfer', { value: { setData: () => undefined, effectAllowed: '', dropEffect: '' } });
  row.dispatchEvent(event);
  return event;
}

describe('Where the items sit (SM-MV-1, SM-MV-7)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MV-1
  it('a document menu holds Show in folder and Move to… between Open in its app and Move to Bin…', async () => {
    const { target } = await draw();
    await openMenu(target, 'a.md');
    expect(items()).toEqual(['Ask Ordin about this', 'Add to the wiki', 'Add to memory', 'New document…', 'Show in folder', 'Move to…', 'Move to Bin…']);
  });

  // SM-FO-1 (amended 2026-02-28): Rename… and Move to Bin… follow Move to… on a folder of such a place.
  // spec: ordin-desktop/components/ScreensModule#SM-FO-1
  it('a folder menu holds Show in folder and Move to…, then Rename… and Move to Bin…', async () => {
    const { target } = await draw();
    await openMenu(target, 'designs');
    expect(items().slice(-4)).toEqual(['Show in folder', 'Move to…', 'Rename…', 'Move to Bin…']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MV-1
  it('Edge — not offered on a place that may not be moved into, and its rows cannot be dragged', async () => {
    const { target } = await draw({ movable: false });
    await openMenu(target, 'a.md');
    expect(items()).not.toContain('Move to…');
    expect(rowOf(target, 'a.md').closest('[role=treeitem]')?.getAttribute('draggable')).toBe('false');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MV-7
  it('Happy path — on macOS the item reads Show in Finder', async () => {
    const platform = Object.getOwnPropertyDescriptor(Navigator.prototype, 'platform');
    Object.defineProperty(navigator, 'platform', { value: 'MacIntel', configurable: true });
    try {
      const { target } = await draw();
      await openMenu(target, 'a.md');
      expect(items()).toContain('Show in Finder');
    } finally {
      delete (navigator as unknown as Record<string, unknown>).platform;
      if (platform !== undefined) Object.defineProperty(Navigator.prototype, 'platform', platform);
    }
  });
});

describe('Show in Finder (SM-MV-2)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MV-2
  it('Happy path — sends files.show_in_folder with the row’s place and path, and draws nothing', async () => {
    const { target, transport } = await draw();
    await openMenu(target, 'a.md');
    await pick('Show in folder');
    expect(transport.sentOf('files.show_in_folder')[0]?.input).toEqual({ place_id: OWN, path: 'a.md' });
    expect(target.querySelector('[role=alert]')).toBeNull();
  });

  it('a refusal is drawn under the row, and Try again sends it again', async () => {
    const { target, transport } = await draw({ show: err('FILE_REVEAL_FAILED', "Ordin couldn't open the folder. Try again.", { action: 'try_again' }) });
    await openMenu(target, 'designs');
    await pick('Show in folder');
    expect(clean(target.textContent)).toContain("Ordin couldn't open the folder.");
    expect(transport.sentOf('files.show_in_folder')[0]?.input).toEqual({ place_id: OWN, path: 'designs' });
    button('Try again').click();
    await flush();
    expect(transport.sentOf('files.show_in_folder')).toHaveLength(2);
  });
});

describe('Move to… (SM-MV-3, SM-MV-6)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MV-3
  it('Happy path — choosing "designs" and Move here sends files.move with to_folder "designs/" and on_clash "ask"', async () => {
    const { app, target, transport } = await draw();
    app.screens.open(`${WS}`, `document:${OWN}:a.md`);
    await openMenu(target, 'a.md');
    await pick('Move to…');
    expect(clean(document.querySelector('[role=dialog] h2')?.textContent)).toBe('Move a.md');
    expect(button('Move here').disabled).toBe(true);
    await chooseDesignsAndMove();
    expect(transport.sentOf('files.move')[0]?.input).toEqual({ workspace_id: WS, from_place: OWN, from: 'a.md', to_place: OWN, to_folder: 'designs/', on_clash: 'ask' });
    expect(document.querySelector('[role=dialog]')).toBeNull();
    expect(clean(target.textContent)).toContain('Moved a.md to designs.');
    // spec: ordin-desktop/components/ScreensModule#SM-MV-6
    expect(app.screens.tabs(`${WS}`).map((t) => t.key)).toEqual([`document:${OWN}:designs/a.md`]);
  });

  it('the folder the item is in cannot be chosen', async () => {
    const { target } = await draw();
    await openMenu(target, 'a.md');
    await pick('Move to…');
    // SM-LF-8: the own folder's root row is "Documents".
    expect(button('Documents').disabled).toBe(true);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MV-6
  it('Error — the move is refused: the dialog stays open and shows the sentence', async () => {
    const { target } = await draw({ move: err('FILE_MOVE_IN_USE', 'An agent is working on it. Try again when its task ends.') });
    await openMenu(target, 'a.md');
    await pick('Move to…');
    await chooseDesignsAndMove();
    expect(document.querySelector('[role=dialog]')).not.toBeNull();
    expect(clean(document.querySelector('[role=dialog]')?.textContent)).toContain('An agent is working on it. Try again when its task ends.');
  });
});

describe('A name already there (SM-MV-5)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MV-5
  it('Edge — the question offers Keep both and Cancel, and Keep both resends with on_clash "keep_both"', async () => {
    const move = (input: unknown) =>
      (input as { on_clash: string }).on_clash === 'ask'
        ? err('FILE_MOVE_NAME_TAKEN', "There's already something called a.md there.")
        : ok({ place_id: OWN, path: 'designs/a (2).md' });
    const { target, transport } = await draw({ move });
    await openMenu(target, 'a.md');
    await pick('Move to…');
    await chooseDesignsAndMove();
    const question = [...document.querySelectorAll('[role=dialog]')].at(-1) as HTMLElement;
    expect(clean(question.querySelector('h2')?.textContent)).toBe("There's already something called a.md there.");
    expect([...question.querySelectorAll('.dialog-buttons button')].map((b) => clean(b.textContent))).toEqual(['Keep both', 'Cancel']);
    button('Keep both').click();
    await flush();
    expect(transport.sentOf('files.move').map((s) => (s.input as { on_clash: string }).on_clash)).toEqual(['ask', 'keep_both']);
    expect(document.querySelector('[role=dialog]')).toBeNull();
  });
});

describe('Dragging (SM-MV-4)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MV-4
  it('Happy path — dragging "a.md" onto the "designs" row sends the same files.move', async () => {
    const { target, transport } = await draw();
    drag(rowOf(target, 'a.md').querySelector('.tree-row') as HTMLElement, 'dragstart');
    expect(dragging.source?.path).toBe('a.md');
    const designs = rowOf(target, 'designs').querySelector('.tree-row') as HTMLElement;
    const over = drag(designs, 'dragover');
    expect(over.defaultPrevented).toBe(true);
    await flush();
    expect(designs.classList.contains('drop-target')).toBe(true);
    drag(designs, 'drop');
    await flush();
    expect(transport.sentOf('files.move')[0]?.input).toEqual({ workspace_id: WS, from_place: OWN, from: 'a.md', to_place: OWN, to_folder: 'designs/', on_clash: 'ask' });
    expect(clean(target.textContent)).toContain('Moved a.md to designs.');
  });

  it('a folder dragged onto itself is not taken, and a drag from outside Ordin is left to the import', async () => {
    const { target, transport } = await draw();
    const designs = rowOf(target, 'designs').querySelector('.tree-row') as HTMLElement;
    drag(designs, 'dragstart');
    expect(drag(designs, 'dragover').defaultPrevented).toBe(false);
    endDrag();
    expect(drag(designs, 'dragover').defaultPrevented).toBe(false);
    drag(designs, 'drop');
    await flush();
    expect(transport.sentOf('files.move')).toHaveLength(0);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MV-1
  it('Edge — rows under a linked page or a code repository cannot be dragged and take no drop', async () => {
    const { app } = await appWith((t) =>
      t
        .on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
        .on('workspaces.links', ok([
          { id: 'l1', kind: 'confluence_location', display_name: 'Runbook', place_id: uid('place'), state: 'active', workspace_id: WS, origin_location: 'x', added_at: '2026-12-01T10:00:00Z' },
          { id: 'l2', kind: 'git_repository_folder', display_name: 'pay-api', place_id: uid('place'), state: 'active', workspace_id: WS, origin_location: 'y', added_at: '2026-12-01T10:00:00Z' },
        ]))
        .on('files.list_folder', ok({ items: [DOC], next_cursor: null })),
    );
    const target = document.createElement('div');
    document.body.appendChild(target);
    drawn = mount(DocumentsTreeGroup as never, { target, props: { backend: app.local, workspaceId: WS, initiallyOpen: true } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
    await flush();
    dragging.source = { placeId: OWN, path: 'a.md', name: 'a.md', isFolder: false };
    const row = [...target.querySelectorAll<HTMLElement>('.tree-row')].find((r) => clean(r.textContent) === 'Runbook') as HTMLElement;
    expect(drag(row, 'dragover').defaultPrevented).toBe(false);
    // SM-CG-5.4 (amended 2026-12-06): a code repository is drawn under Code only, so Documents has no row for it.
    expect([...target.querySelectorAll<HTMLElement>('.tree-row')].some((r) => clean(r.textContent) === 'pay-api')).toBe(false);
  });
});

describe('The rule the dialog and the drop share (SM-MV-3)', () => {
  it.each([
    [{ placeId: 'p', path: 'a.md', isFolder: false }, { placeId: 'p', folder: '' }, false],
    [{ placeId: 'p', path: 'a.md', isFolder: false }, { placeId: 'p', folder: 'designs' }, true],
    [{ placeId: 'p', path: 'a.md', isFolder: false }, { placeId: 'q', folder: '' }, true],
    [{ placeId: 'p', path: 'old', isFolder: true }, { placeId: 'p', folder: 'old' }, false],
    [{ placeId: 'p', path: 'old', isFolder: true }, { placeId: 'p', folder: 'old/sub' }, false],
    [{ placeId: 'p', path: 'old', isFolder: true }, { placeId: 'p', folder: 'older' }, true],
  ])('%o into %o: %s', (source, target, want) => {
    expect(canMoveInto({ ...source, name: 'x' }, { ...target, name: 'y' })).toBe(want);
  });
});

describe('Dragging from the row (SM-DND-1, SM-DND-5)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-DND-1
  // spec: ordin-desktop/components/ScreensModule#SM-DND-5
  it('a Documents file dragged from its row, not its button, onto a folder sends files.move', async () => {
    const { target, transport } = await draw();
    const fileRow = rowOf(target, 'a.md').closest('[role=treeitem]') as HTMLElement;
    expect(fileRow.getAttribute('draggable')).toBe('true');
    expect(rowOf(target, 'a.md').querySelector('.tree-row')?.hasAttribute('draggable')).toBe(false);
    drag(fileRow, 'dragstart');
    const designs = rowOf(target, 'designs').querySelector('.tree-row') as HTMLElement;
    expect(drag(designs, 'dragover').defaultPrevented).toBe(true);
    drag(designs, 'drop');
    await flush();
    expect(transport.sentOf('files.move')[0]?.input).toMatchObject({ from: 'a.md', to_folder: 'designs/' });
  });
});
