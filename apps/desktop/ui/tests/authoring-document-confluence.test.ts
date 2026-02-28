// @vitest-environment happy-dom
// SM-CE: a linked Confluence page on the document page. A file of its own because the exactness check
// (SM-CE-3) reads the page through the editor's schema, which needs a DOM; the SSR rendering in
// authoring-document.test.ts needs none.
import { beforeAll, describe, expect, it } from 'vitest';

import { stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import { DocumentController } from '../src/lib/views/authoring/document.svelte';
import { err, ok } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';
import { backendWith, WS } from './fixed-support';
import { uid } from './support/ids';

beforeAll(loadWindowCatalogue);
const t = (id: string, args?: Record<string, string | number>) => stripIsolates(rawT(id, args));

const PLACE = '0192f200-0000-7000-8000-000000000001';
const version = (n: number) => ({ id: uid(`v${n}`), version: n, created_at: `2026-10-0${n}T10:00:00Z`, hash: 'h', path: 'Rates/Rates.confluence.xhtml', place_id: PLACE, origin: { kind: 'person' } });
// SM-CE: a linked Confluence page edited in its own format, on the document page.
// spec: ordin-desktop/components/ScreensModule#SM-CE-1
// spec: ordin-desktop/components/ScreensModule#SM-CE-5
describe('SM-CE — a linked Confluence page on the document page', () => {
  const CF_PATH = 'Rates/Rates.confluence.xhtml';
  const SOURCE = '<h1>Rates</h1>\n<p>Old line</p>\n<ac:structured-macro ac:name="status"><ac:parameter ac:name="title">OK</ac:parameter></ac:structured-macro>';
  const cfPreview = (over: Record<string, unknown> = {}) => ({ kind: 'page', html: '<h1>Rates</h1>', source: SOURCE, truncated: false, ...over });

  async function cfPage(preview: unknown, extra?: (t: import('./support/fake-backend').FakeTransport) => void) {
    const made = await backendWith({
      setup: (tr) => {
        tr.on('files.preview', ok(preview)).on('files.versions', ok([version(1)])).on('home.document_opened', ok({}));
        extra?.(tr);
      },
    });
    const c = new DocumentController(made.handle, PLACE, CF_PATH, WS);
    await c.load();
    return { ...made, c };
  }

  it('Edit is offered on a linked page that comes back exactly, and opens the Confluence editor with its source', async () => {
    const { c } = await cfPage(cfPreview());
    expect(c.canEdit).toBe(true);
    expect(c.notExact).toBe(false);
    c.startEdit();
    expect(c.editing).toBe(true);
    expect(c.editsStorage).toBe(true);
    expect(c.draft).toBe(SOURCE);
  });

  it('Error path — a page that does not split offers no Edit and draws its sentence', async () => {
    const { c } = await cfPage(cfPreview({ source: '<p>open' }));
    expect(c.canEdit).toBe(false);
    expect(c.notExact).toBe(true);
    c.startEdit();
    expect(c.editing).toBe(false);
    expect(t('doc-edit-not-exact')).toBe("This page can't be edited here without changing parts of it. Edit it in Confluence.");
  });

  it('Edge case — a cut page offers no Edit and no sentence; a .confluence.xhtml name in capitals still counts', async () => {
    const cut = await cfPage(cfPreview({ truncated: true }));
    expect(cut.c.canEdit || cut.c.notExact).toBe(false);
    const made = await backendWith({ setup: (tr) => tr.on('files.preview', ok(cfPreview())).on('files.versions', ok([])).on('home.document_opened', ok({})) });
    const upper = new DocumentController(made.handle, PLACE, 'Rates/Rates.CONFLUENCE.XHTML', WS);
    await upper.load();
    expect(upper.canEdit).toBe(true);
  });

  it('Done sends the storage text with files.save_edit', async () => {
    const { c, transport } = await cfPage(cfPreview(), (tr) => tr.on('files.save_edit', ok(version(2))));
    c.startEdit();
    const changed = SOURCE.replace('Old line', 'New line');
    c.draft = changed;
    expect(await c.save()).toBe(true);
    expect(transport.sentOf('files.save_edit')[0]?.input).toEqual({ place_id: PLACE, path: CF_PATH, text: changed });
    expect(c.savedNotSent).toBe(true);
  });

  it('Error path — a page that is not well-formed is not saved; the editor stays open with its sentence', async () => {
    const { c, transport } = await cfPage(cfPreview(), (tr) => tr.on('files.save_edit', ok(version(2))));
    c.startEdit();
    c.draft = '<p>broken';
    expect(await c.save()).toBe(false);
    expect(transport.sentOf('files.save_edit')).toHaveLength(0);
    expect(c.notSavedFormat).toBe(true);
    expect(c.editing).toBe(true);
    expect(c.draft).toBe('<p>broken');
    expect(t('edit-not-saved-format')).toBe("This page couldn't be saved as a Confluence page. Nothing was saved — undo the last change and try again.");
  });

  it('Error path — FILE_CHANGED_MEANWHILE keeps the editor open with the text typed', async () => {
    const { c } = await cfPage(cfPreview(), (tr) => tr.on('files.save_edit', err('FILE_CHANGED_MEANWHILE', 'This document changed somewhere else while you were editing it.')));
    c.startEdit();
    c.draft = SOURCE.replace('Old line', 'Typed');
    expect(await c.save()).toBe(false);
    expect(c.saveError?.message).toBe('This document changed somewhere else while you were editing it.');
    expect(c.editing).toBe(true);
    expect(c.draft).toBe(SOURCE.replace('Old line', 'Typed'));
  });
});

// SM-SB: Send back… on a linked page the person has changed.
// spec: ordin-desktop/components/ScreensModule#SM-SB-1
// spec: ordin-desktop/components/ScreensModule#SM-SB-2
describe('SM-SB — Send back… on a linked page', () => {
  const CF_PATH = 'Rates/Rates.confluence.xhtml';
  const SOURCE = '<h1>Rates</h1>\n<p>Old line</p>';
  const preview = { kind: 'page', html: '<h1>Rates</h1>', source: SOURCE, truncated: false };
  const item = (state: string) => ({
    id: uid('item'),
    local_version: 2,
    origin_path: CF_PATH,
    origin_version_read: '2',
    read_at: '2026-10-01T10:00:00Z',
    source_link_id: uid('link'),
    state,
  });

  async function page(state: string | null, extra?: (t: import('./support/fake-backend').FakeTransport) => void) {
    const made = await backendWith({
      setup: (tr) => {
        tr.on('files.preview', ok(preview))
          .on('files.versions', ok([version(1)]))
          .on('home.document_opened', ok({}))
          .on('workspaces.working_copy_item_at', ok(state === null ? null : item(state)));
        extra?.(tr);
      },
    });
    const c = new DocumentController(made.handle, PLACE, CF_PATH, WS);
    await c.load();
    return { ...made, c };
  }

  it('Send back… is drawn only when the item is changed and the editor is closed', async () => {
    const changed = await page('changed');
    expect(changed.transport.sentOf('workspaces.working_copy_item_at')[0]?.input).toEqual({ place_id: PLACE, path: CF_PATH });
    expect(changed.c.canSendBack).toBe(true);
    changed.c.startEdit();
    expect(changed.c.canSendBack).toBe(false);
    for (const state of ['read', 'awaiting_push', 'pushed', 'origin_changed']) {
      expect((await page(state)).c.canSendBack, state).toBe(false);
    }
    expect((await page(null)).c.canSendBack).toBe(false);
  });

  it('Edge case — a failed read draws no Send back… and no sentence', async () => {
    const made = await backendWith({
      setup: (tr) =>
        tr.on('files.preview', ok(preview)).on('files.versions', ok([])).on('home.document_opened', ok({})).on('workspaces.working_copy_item_at', err('WS_DATASTORE_UNAVAILABLE', 'refused')),
    });
    const c = new DocumentController(made.handle, PLACE, CF_PATH, WS);
    await c.load();
    expect(c.canSendBack).toBe(false);
    expect(c.error).toBeNull();
    expect(c.sendBackError).toBeNull();
  });

  it('Edge case — a document that is not a linked page reads no item', async () => {
    const made = await backendWith({
      setup: (tr) => tr.on('files.preview', ok({ kind: 'text', text: '# Hi', markdown: true, truncated: false })).on('files.versions', ok([])).on('home.document_opened', ok({})).on('files.published_copies', ok([])),
    });
    const c = new DocumentController(made.handle, PLACE, 'note.md', WS);
    await c.load();
    expect(made.transport.sentOf('workspaces.working_copy_item_at')).toHaveLength(0);
    expect(c.canSendBack).toBe(false);
  });

  it('Happy path — Send sends push.send_back with the summary and the button goes', async () => {
    const { c, transport } = await page('changed', (tr) => tr.on('push.send_back', ok({})));
    c.openSendBack();
    expect(c.sendingBack).toBe(true);
    expect(c.summaryValid).toBe(false);
    c.summary = 'Rates for 2026';
    expect(c.summaryValid).toBe(true);
    expect(await c.sendBack()).toBe(true);
    expect(transport.sentOf('push.send_back')[0]?.input).toEqual({ place_id: PLACE, path: CF_PATH, summary: 'Rates for 2026' });
    expect(c.sendingBack).toBe(false);
    expect(c.canSendBack).toBe(false);
    expect(c.sentBack).toBe(true);
    expect(t('doc-send-back-sent')).toBe('Waiting for your approval to send it back.');
    expect(t('doc-send-back')).toBe('Send back…');
  });

  it('Edge case — Send is enabled only for 1–120 characters on one line', async () => {
    const { c, transport } = await page('changed', (tr) => tr.on('push.send_back', ok({})));
    c.openSendBack();
    for (const summary of ['', 'x'.repeat(121), 'two\nlines']) {
      c.summary = summary;
      expect(c.summaryValid, JSON.stringify(summary)).toBe(false);
      expect(await c.sendBack()).toBe(false);
    }
    c.summary = 'x'.repeat(120);
    expect(c.summaryValid).toBe(true);
    expect(transport.sentOf('push.send_back')).toHaveLength(0);
  });

  it('Error path — already waiting: the sentence is shown and the field closes', async () => {
    const { c } = await page('changed', (tr) => tr.on('push.send_back', err('PUSH_ITEM_ALREADY_PENDING', 'refused')));
    c.openSendBack();
    c.summary = 'Rates for 2026';
    expect(await c.sendBack()).toBe(false);
    expect(c.sendBackError?.code).toBe('PUSH_ITEM_ALREADY_PENDING');
    expect(c.sendingBack).toBe(false);
  });

  it('Error path — a refused summary keeps the field open with the text', async () => {
    const { c } = await page('changed', (tr) => tr.on('push.send_back', err('PUSH_SUMMARY_INVALID', 'refused')));
    c.openSendBack();
    c.summary = 'Rates for 2026';
    expect(await c.sendBack()).toBe(false);
    expect(c.sendingBack).toBe(true);
    expect(c.summary).toBe('Rates for 2026');
  });

  it('Error path — no longer a changed item: the field closes and the item is read again', async () => {
    const { c, transport } = await page('changed', (tr) => tr.on('push.send_back', err('PUSH_ITEM_NOT_CHANGED', 'refused')));
    transport.on('workspaces.working_copy_item_at', ok(item('read')));
    c.openSendBack();
    c.summary = 'Rates for 2026';
    expect(await c.sendBack()).toBe(false);
    expect(c.sendingBack).toBe(false);
    expect(transport.sentOf('workspaces.working_copy_item_at')).toHaveLength(2);
    expect(c.canSendBack).toBe(false);
  });
});
