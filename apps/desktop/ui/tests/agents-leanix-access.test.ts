// @vitest-environment happy-dom
// An agent's LeanIX access (ScreensModule.md SM-LX-2; ADR-148), drawn in a DOM on the agent's page, where
// **LeanIX access…** is an item of the page's ⋯ menu (SM-AG-8), offered only while LeanIX is connected.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import Agents from '../src/lib/views/fixed/Agents.svelte';
import { LeanixAccessModel } from '../src/lib/views/fixed/leanix-access.svelte';
import { backendWith } from './fixed-support';
import { hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const GROUPS = [...R1_GROUPS, 'leanix'];
const WS = '0192f0a1-7c3e-7b2a-9d41-5e6f7a8b9c0d';
const AGENT = '0192f400-0000-7000-8000-0000000000a1';
const ACME = { host: 'xx-1.leanix.net', workspace: 'AcmeWs' };
const NOT_CONNECTED = ok({ needs_sign_in: false, workspace: null });
const CONNECTED = ok({ needs_sign_in: false, workspace: ACME });

describe("An agent's LeanIX access (SM-LX-2)", () => {
  async function agentPage(status: unknown, grants: unknown[] = []) {
    const { app, transport } = await appWith((tr) => {
      tr.on('service.hello', ok(hello(LOCAL, GROUPS)));
      tr.on('agents.get', ok({ instance: { id: AGENT, display_name: 'Quote checker' }, tasks: [], uses: [], workspaces: [] }));
      tr.on('agents.made_of', ok({ display_name: 'Quote checker', what_it_does: 'Checks supplier quotes.' }));
      tr.on('workspaces.links', ok([]));
      tr.on('leanix.status', status as never);
      tr.on('leanix.access', ok(grants));
    });
    const target = document.createElement('div');
    document.body.appendChild(target);
    const part = mount(Agents, { target, props: { backend: app.local, workspaceId: WS, instance: AGENT }, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
    for (let i = 0; i < 4; i++) {
      await settle();
      flushSync();
    }
    (target.querySelector('button[aria-haspopup="menu"]') as HTMLButtonElement | null)?.click();
    flushSync();
    return { target, transport, done: () => { void unmount(part); target.remove(); } };
  }

  let close: (() => void) | null = null;
  afterEach(() => {
    close?.();
    close = null;
  });

  it('Edge case — access is offered only when connected', async () => {
    const page = await agentPage(NOT_CONNECTED);
    close = page.done;
    expect(page.target.textContent).not.toContain('LeanIX access…');
  });

  it('when connected the menu offers LeanIX access… and the page shows the agent\'s permission', async () => {
    const page = await agentPage(CONNECTED, [{ agent_instance_id: AGENT, access: 'read_and_change', granted_at: '2026-12-22T10:00:00.000Z' }]);
    close = page.done;
    expect(page.target.textContent).toContain('LeanIX access…');
    expect(page.target.textContent).toContain('LeanIX: read and ask to change');
    expect(page.transport.sentOf('leanix.access')[0]?.input).toEqual({ workspace_id: WS });
  });

  it('the choice sends leanix.set_access; No access sends null', async () => {
    const t = await backendWith({ groups: GROUPS, setup: (tr) => tr.on('leanix.status', CONNECTED).on('leanix.access', ok([])).on('leanix.set_access', ok({})) });
    const model = new LeanixAccessModel(t.handle, WS, AGENT);
    await model.load();
    expect(model.connected).toBe(true);
    model.open();
    expect(model.choice).toBe('none');
    model.choice = 'read';
    expect(await model.save()).toBe(true);
    expect(model.access).toBe('read');
    model.open();
    model.choice = 'none';
    await model.save();
    expect(t.transport.sentOf('leanix.set_access').map((e) => e.input)).toEqual([
      { workspace_id: WS, agent_instance_id: AGENT, access: 'read' },
      { workspace_id: WS, agent_instance_id: AGENT, access: null },
    ]);
    expect(model.access).toBeNull();
  });
});
