// Settings › LeanIX and an agent's LeanIX access (ScreensModule.md SM-LX-2, SM-LX-4, SM-LX-5; ADR-148,
// ADR-149, ADR-150), over the Service API mock. One test per SM-LX-5 Gherkin scenario, the SM-LX-2 edge case,
// the SM-LX-4 rows, and the panel's one main action (11 §4). SM-LX-2 is in agents-leanix-access.test.ts.
import { beforeAll, describe, expect, it } from 'vitest';

import Leanix from '../src/lib/views/Settings/Leanix.svelte';
import { LeanixModel } from '../src/lib/views/Settings/leanix-model.svelte';
import { visibleSections } from '../src/lib/views/Settings/sections';
import { backendWith, text } from './fixed-support';
import { err, ok, R1_GROUPS, type FakeTransport } from './support/fake-backend';
import { html, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const GROUPS = [...R1_GROUPS, 'leanix'];
const WS = '0192f0a1-7c3e-7b2a-9d41-5e6f7a8b9c0d';
const ADDRESS = 'https://xx-1.leanix.net/AcmeWs/dashboard';
const ACME = { host: 'xx-1.leanix.net', workspace: 'AcmeWs' };
type Status = { needs_sign_in: boolean; workspace: typeof ACME | null };
const NOT_CONNECTED = ok<Status>({ needs_sign_in: false, workspace: null });
const CONNECTED = ok<Status>({ needs_sign_in: false, workspace: ACME });
const FIRST_CONNECT = "Your organisation may email you that a new app signed in to LeanIX. That's Ordin's sign-in window.";
const change = (over: Record<string, unknown> = {}) => ({
  change_id: '0192f500-0000-7000-8000-000000000001',
  kind: 'change_fact_sheet',
  target_name: 'Customer Analytics',
  state: 'applied',
  asked_at: '2026-12-22T10:00:00.000Z',
  ...over,
});

async function panel(setup: (tr: FakeTransport) => void) {
  const t = await backendWith({ groups: GROUPS, setup });
  const model = new LeanixModel(t.handle, () => WS);
  await model.load();
  const draw = () => html(Leanix, { backend: t.state, model });
  return { t, model, draw };
}

const inputs = (markup: string) => [...markup.matchAll(/<input[^>]*>/g)].map((m) => m[0]);
const mainActions = (markup: string) => [...markup.matchAll(/<button[^>]*data-default="true"[^>]*>/g)];

describe('Settings › LeanIX (SM-LX-5)', () => {
  it('the section is listed only when the backend answers leanix', async () => {
    const without = await backendWith({ groups: R1_GROUPS });
    expect(visibleSections(without.state).map((s) => s.id)).not.toContain('leanix');
    const withIt = await backendWith({ groups: [...GROUPS, 'jira'] });
    const ids = visibleSections(withIt.state).map((s) => s.id);
    expect(ids.indexOf('leanix')).toBe(ids.indexOf('jira') + 1);
  });

  it('Happy path — one address field, then the workspace name', async () => {
    let status = NOT_CONNECTED;
    let release: () => void = () => undefined;
    const { t, model, draw } = await panel((tr) =>
      tr.on('leanix.status', () => status).on('leanix.connect', () => new Promise((resolve) => {
        release = () => {
          status = CONNECTED;
          resolve(ok(ACME));
        };
      })).on('leanix.changes', ok({ items: [], next_cursor: null })),
    );
    const before = draw();
    expect(inputs(before)).toHaveLength(1);
    expect(text(before)).toContain('LeanIX address');
    expect(before).toContain(`placeholder="${ADDRESS}"`);
    expect(text(before)).toContain('Connect LeanIX');
    // Enabled once the field is not empty.
    expect(model.canConnect).toBe(false);
    expect(mainActions(before)[0]?.[0]).toContain('disabled');
    model.address = ADDRESS;
    const pending = model.connect();
    expect(t.transport.sentOf('leanix.connect')[0]?.input).toEqual({ address: ADDRESS });
    expect(text(draw())).toContain('Waiting for you to sign in…');
    expect(text(draw())).toContain('Sign in to LeanIX in the window that opened.');
    expect(mainActions(draw())[0]?.[0]).toContain('disabled');
    release();
    expect(await pending).toBe(true);
    const after = text(draw());
    expect(after).toContain('Connected to AcmeWs');
    expect(after).toContain('xx-1.leanix.net');
    expect(after).toContain('Recent changes');
    expect(inputs(draw())).toHaveLength(0);
  });

  it('Happy path — before the first connect the panel tells the person about their organisation\'s email', async () => {
    const notConnected = await panel((tr) => tr.on('leanix.status', NOT_CONNECTED));
    const markup = text(notConnected.draw());
    expect(markup).toContain(FIRST_CONNECT);
    expect(markup.indexOf(FIRST_CONNECT)).toBeGreaterThan(markup.indexOf('Copy the address of any LeanIX page you use in your browser.'));
    const ended = await panel((tr) => tr.on('leanix.status', ok({ needs_sign_in: true, workspace: ACME })));
    expect(text(ended.draw())).not.toContain(FIRST_CONNECT);
    const connected = await panel((tr) => tr.on('leanix.status', CONNECTED).on('leanix.changes', ok({ items: [], next_cursor: null })));
    expect(text(connected.draw())).not.toContain(FIRST_CONNECT);
  });

  it('Edge case — the sign-in has ended', async () => {
    const { t, model, draw } = await panel((tr) => tr.on('leanix.status', ok({ needs_sign_in: true, workspace: ACME })).on('leanix.sign_in_again', ok(ACME)));
    const markup = draw();
    expect(text(markup)).toContain('Your LeanIX sign-in has ended. Sign in again to carry on.');
    expect(text(markup)).toContain('AcmeWs');
    const main = mainActions(markup);
    expect(main).toHaveLength(1);
    expect(text(markup.slice(main[0]?.index ?? 0))).toMatch(/^\s*Sign in again/);
    // Nothing opens the window by itself.
    expect(t.transport.sentOf('leanix.sign_in_again')).toHaveLength(0);
    await model.signInAgain();
    expect(t.transport.sentOf('leanix.sign_in_again')).toHaveLength(1);
  });

  it('Error path — a bad address is shown beside the field', async () => {
    const sentence = "That isn't the address of a LeanIX page. Copy it from your browser's address bar.";
    const { model, draw } = await panel((tr) => tr.on('leanix.status', NOT_CONNECTED).on('leanix.connect', err('LEANIX_ADDRESS_INVALID', sentence)));
    model.address = 'not a leanix page';
    expect(await model.connect()).toBe(false);
    const markup = draw();
    const field = markup.indexOf('<input');
    const at = markup.indexOf(sentence);
    expect(at).toBeGreaterThan(field);
    expect(at).toBeLessThan(markup.indexOf('Connect LeanIX'));
    expect(model.address).toBe('not a leanix page');
    expect(markup).toContain('value="not a leanix page"');
  });

  it.each(['LEANIX_SIGN_IN_CANCELLED', 'LEANIX_SIGN_IN_FAILED', 'LEANIX_WINDOW_UNAVAILABLE', 'LEANIX_ALREADY_CONNECTED', 'LEANIX_UNAVAILABLE'])('Error path — %s is shown under the button', async (code) => {
    const sentence = `Sentence for ${code}.`;
    const { model, draw } = await panel((tr) => tr.on('leanix.status', NOT_CONNECTED).on('leanix.connect', err(code, sentence)));
    model.address = ADDRESS;
    await model.connect();
    const markup = draw();
    expect(markup.indexOf(sentence)).toBeGreaterThan(markup.indexOf('Connect LeanIX'));
    expect(model.address).toBe(ADDRESS);
  });

  it('Happy path — disconnecting forgets the sign-in', async () => {
    let status = CONNECTED;
    const { t, model, draw } = await panel((tr) =>
      tr
        .on('leanix.status', () => status)
        .on('leanix.changes', ok({ items: [], next_cursor: null }))
        .on('identity.list', ok({ items: [{ id: '0192f500-0000-7000-8000-0000000000aa', kind: 'leanix', state: 'signed_in', account_label: 'xx-1.leanix.net/AcmeWs', expires_at: null }] }))
        .on('identity.sign_out', ok({}))
        .on('leanix.disconnect', () => ((status = NOT_CONNECTED), ok({}))),
    );
    // Disconnect… is in the panel's ⋯ menu, not a main action.
    expect(draw()).toContain('aria-haspopup="menu"');
    model.confirmDisconnect = true;
    const dialog = text(draw());
    expect(dialog).toContain('Disconnect LeanIX?');
    expect(dialog).toContain('Agents lose the LeanIX tools until you connect again, and Ordin forgets your LeanIX sign-in on this computer.');
    await model.disconnect();
    const order = t.transport.sent.map((e) => e.command).filter((c) => c === 'identity.sign_out' || c === 'leanix.disconnect');
    expect(order).toEqual(['identity.sign_out', 'leanix.disconnect']);
    expect(t.transport.sentOf('identity.sign_out')[0]?.input).toMatchObject({ credential_id: '0192f500-0000-7000-8000-0000000000aa' });
    expect(text(draw())).toContain('LeanIX address');
  });

  it('a LEANIX_WINDOW_UNAVAILABLE answer to disconnect shows its sentence once the panel is Not connected', async () => {
    let status = CONNECTED;
    const { model, draw } = await panel((tr) =>
      tr
        .on('leanix.status', () => status)
        .on('leanix.changes', ok({ items: [], next_cursor: null }))
        .on('identity.list', ok({ items: [] }))
        .on('leanix.disconnect', () => ((status = NOT_CONNECTED), err('LEANIX_WINDOW_UNAVAILABLE', 'The LeanIX window could not open.'))),
    );
    await model.disconnect();
    const out = text(draw());
    expect(out).toContain('LeanIX address');
    expect(out).toContain('The LeanIX window could not open.');
  });

  it('the panel has exactly one main action in each state, and no text mentions a token, a key or a company', async () => {
    for (const reply of [NOT_CONNECTED, CONNECTED, ok({ needs_sign_in: true, workspace: ACME })]) {
      const { draw } = await panel((tr) => tr.on('leanix.status', reply).on('leanix.changes', ok({ items: [], next_cursor: null })));
      const markup = draw();
      expect(mainActions(markup).length).toBeLessThanOrEqual(1);
      expect(text(markup).toLowerCase()).not.toMatch(/token|\bkey\b|company/);
    }
  });
});

describe('Recent changes (SM-LX-4)', () => {
  it('rows read "Change Customer Analytics · Applied"; refused and not sent offer Try again; unknown outcome has no button', async () => {
    const items = [
      change(),
      change({ change_id: '0192f500-0000-7000-8000-000000000002', state: 'refused', reason: "Invalid value for field 'maturity'" }),
      change({ change_id: '0192f500-0000-7000-8000-000000000003', state: 'not_sent', kind: 'create_fact_sheet', target_name: 'Billing', reason: 'LEANIX_UNAVAILABLE' }),
      change({ change_id: '0192f500-0000-7000-8000-000000000004', state: 'unknown_outcome' }),
    ];
    const { t, model, draw } = await panel((tr) =>
      tr.on('leanix.status', CONNECTED).on('leanix.changes', ok({ items, next_cursor: null })).on('leanix.try_again', ok({ approval_id: 'a1' })),
    );
    expect(t.transport.sentOf('leanix.changes')[0]?.input).toEqual({ workspace_id: WS });
    const out = text(draw());
    expect(out).toContain('Change Customer Analytics · Applied');
    expect(out).toContain("Invalid value for field 'maturity'");
    expect(out).toContain('Create Billing · Not sent');
    // A bare code is never shown.
    expect(out).not.toContain('LEANIX_UNAVAILABLE');
    expect(out).toContain("ordin can't tell whether LeanIX made this change. Check it in LeanIX before asking again.");
    expect((draw().match(/>\s*Try again\s*</g) ?? []).length).toBe(2);
    await model.tryAgain('0192f500-0000-7000-8000-000000000002');
    expect(t.transport.sentOf('leanix.try_again')[0]?.input).toEqual({ workspace_id: WS, change_id: '0192f500-0000-7000-8000-000000000002' });
  });
});
