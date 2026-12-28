// @vitest-environment happy-dom
// The Documents screen in the real window (App mounted over startApp, so the screen has the app context, as
// in the program): with no place it lists the recently changed documents of every place (SM-DS-4, SM-DS-2); with a
// place, a folder row opens the folder and a file row, a PDF among them, opens its document page (SM-DS-3).
// In test.1 the screen with no place sent `files.list_folder` with an empty place, and a PDF row did nothing.
import { mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import App from '../src/App.svelte';
import { startApp } from '../src/lib/app/bootstrap';
import type { AppContext } from '../src/lib/shell/context';
import '../src/lib/shell/load-registrations';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import { documentsFolder } from '../src/lib/shell/folders.svelte';
import { makeKey, SCREEN_IDS } from '../src/lib/shell/screens';
import { FakeTransport, LOCAL, ok, settle } from './support/fake-backend';
import { uid } from './support/ids';

const WS = uid('ws');
const P1 = uid('p1');
const P2 = uid('p2');
const AT = '2026-01-10T10:43:58.120Z';

const link = (id: string, kind: string, name: string, place: string | null, state = 'active') => ({
  added_at: AT,
  display_name: name,
  id: uid(id),
  kind,
  origin_location: `/Users/sam/${name}`,
  place_id: place,
  state,
  workspace_id: WS,
});
const entry = (path: string, folder: boolean) => ({
  changed_at: AT,
  has_versions: false,
  is_folder: folder,
  kind: folder ? '' : (path.split('.').pop() ?? ''),
  name: path.replace(/\/$/, '').split('/').pop() ?? path,
  path,
  place_id: P1,
  size_bytes: 10,
});

let mounted: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (mounted !== null) unmount(mounted);
  mounted = null;
  documentsFolder.clear();
  document.body.innerHTML = '';
});

async function open(transport: FakeTransport, key: string): Promise<{ app: AppContext; target: HTMLElement }> {
  const app = await startApp(transport, { storage: null });
  const target = document.createElement('div');
  document.body.appendChild(target);
  mounted = mount(App, { target, props: { app } });
  await settle(20);
  app.shell.openWorkspaceTab(LOCAL, WS);
  app.screens.open(ScreenAreaState.scope(LOCAL, WS), key);
  await settle(30);
  return { app, target };
}

const panel = (target: HTMLElement): HTMLElement => target.querySelector('#screen-panel') as HTMLElement;
const button = (target: HTMLElement, text: string): HTMLButtonElement | undefined =>
  Array.from(panel(target).querySelectorAll('button')).find((b) => b.textContent?.trim() === text);

describe('Documents screen', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-DS-4
  it('Happy path — Documents from the tree lists the recently changed documents of every place (SM-DS-4)', async () => {
    const transport = new FakeTransport();
    transport.on('workspaces.links', ok([
      link('l1', 'local_folder', 'Quotes', P1),
      link('l2', 'confluence_location', 'Rates', P2),
      link('l3', 'sharepoint_location', 'Not copied yet', null),
      link('l4', 'local_folder', 'Proposed', uid('p4'), 'proposed'),
    ]));
    transport.on('files.list_folder', (input) =>
      (input as { place_id: string }).place_id === P1
        ? ok({ items: [{ ...entry('Q3 plan.pdf', false), changed_by: 'you' }, entry('Old/', true)], next_cursor: null })
        : ok({ items: [{ ...entry('rates.md', false), place_id: P2, changed_at: '2026-01-11T09:00:00.000Z' }], next_cursor: null }),
    );
    const { app, target } = await open(transport, SCREEN_IDS.documents);
    const sent = transport.sentOf('files.list_folder').map((e) => e.input as { place_id: string; sort: string });
    expect(sent.map((i) => i.place_id).sort()).toEqual([P1, P2].sort());
    expect(sent.every((i) => i.sort === 'changed_desc')).toBe(true);
    const text = (panel(target).textContent ?? '').replace(/[⁨⁩]/g, '');
    expect(text.indexOf('rates.md')).toBeLessThan(text.indexOf('Q3 plan.pdf'));
    expect(text).toContain('Quotes');
    expect(text).toContain('by you');
    expect(text).not.toContain('Old');
    const row = Array.from(panel(target).querySelectorAll('li button')).find((b) => b.textContent?.includes('Q3 plan.pdf')) as HTMLButtonElement;
    row.click();
    await settle(10);
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, WS))).toBe(makeKey(SCREEN_IDS.document, `${P1}:Q3 plan.pdf`));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DS-2
  it('Edge case — no documents linked yet (SM-DS-2)', async () => {
    const transport = new FakeTransport();
    transport.on('workspaces.links', ok([]));
    const { target } = await open(transport, SCREEN_IDS.documents);
    expect(panel(target).textContent).toContain('No documents are linked to this workspace yet. Use Add to this workspace to link a folder, a site or a space.');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-DS-3
  it('a folder row opens the folder, and a PDF row opens its document page (SM-DS-3, SM-NS-4)', async () => {
    const transport = new FakeTransport();
    transport.on('files.list_folder', (input) => {
      const folder = (input as { folder: string }).folder;
      return ok({ items: folder === '' ? [entry('Q3/', true)] : [entry('Q3/Quarterly plan.pdf', false)], next_cursor: null });
    });
    const { app, target } = await open(transport, makeKey(SCREEN_IDS.documents, P1));
    expect(transport.sentOf('files.list_folder').map((e) => e.input)).toEqual([{ place_id: P1, folder: '', sort: 'name_asc' }]);

    button(target, 'Q3')?.click();
    await settle(20);
    expect(transport.sentOf('files.list_folder').map((e) => (e.input as { folder: string }).folder)).toEqual(['', 'Q3/']);

    button(target, 'Quarterly plan.pdf')?.click();
    await settle(10);
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, WS))).toBe(makeKey(SCREEN_IDS.document, `${P1}:Q3/Quarterly plan.pdf`));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ND-1
  it('the ⋯ menu makes a new document in the folder shown, and it opens in the plain text field', async () => {
    const transport = new FakeTransport();
    transport.on('workspaces.links', ok([link('l1', 'local_folder', 'Quotes', P1)]));
    transport.on('files.list_folder', ok({ items: [entry('a.md', false)], next_cursor: null }));
    transport.on('files.create_document', ok(entry('prices.csv', false)));
    transport.on('files.preview', ok({ kind: 'text', markdown: false, text: '', truncated: false }));
    transport.on('files.versions', ok([]));
    transport.on('home.document_opened', ok({}));
    const { app, target } = await open(transport, makeKey(SCREEN_IDS.documents, P1));
    panel(target).querySelector<HTMLButtonElement>('.heading [aria-haspopup="menu"]')?.click();
    await settle(5);
    button(target, 'New document…')?.click();
    await settle(5);
    const field = panel(target).querySelector<HTMLInputElement>('ul .new-document input') as HTMLInputElement;
    expect(field.getAttribute('aria-label')?.replace(/[⁨⁩]/g, '')).toBe('Name of the new document in Quotes');
    field.value = 'prices.csv';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
    await settle(30);
    expect(app.screens.front(ScreenAreaState.scope(LOCAL, WS))).toBe(makeKey(SCREEN_IDS.document, `${P1}:prices.csv`));
    expect(document.activeElement).toBe(panel(target).querySelector('textarea.plain'));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-FO-2
  it('Open at a folder: the screen shows that folder, and switches when Open is asked for another', async () => {
    const transport = new FakeTransport();
    transport.on('files.list_folder', (input) => {
      const folder = (input as { folder: string }).folder;
      return ok({ items: folder === 'designs/2026' ? [entry('designs/2026/plan.pdf', false)] : folder === 'other' ? [entry('other/x.md', false)] : [entry('designs/', true)], next_cursor: null });
    });
    documentsFolder.set(`${LOCAL}:${P1}`, { folder: 'designs/2026', asked: 1 });
    const { target } = await open(transport, makeKey(SCREEN_IDS.documents, P1));
    expect(transport.sentOf('files.list_folder').map((e) => (e.input as { folder: string }).folder)).toContain('designs/2026');
    expect(panel(target).textContent).toContain('plan.pdf');
    documentsFolder.set(`${LOCAL}:${P1}`, { folder: 'other', asked: 2 });
    await settle(20);
    expect(panel(target).textContent).toContain('x.md');
    expect(panel(target).textContent).not.toContain('plan.pdf');
  });
});
