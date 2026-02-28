// @vitest-environment happy-dom
// Undo the changes a task made, from its card (ScreensModule.md SM-UR-1 to SM-UR-6), mounted so its
// reads and its undo run.
import { mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import Result from '../src/lib/blocks/kinds/Result.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import { WS } from './fixed-support';
import { err, hello, LOCAL, ok, R1_GROUPS, settle, type FakeTransport } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const RUN = uid('run');
const AGENT = uid('agent');
const PLACE = uid('place');
const text = (el: Element): string => (el.textContent ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ');
const item = (path: string) => ({ kind: 'place_file' as const, place_id: PLACE, relative_path: path });
const change = (path: string, kind: string, extra: Record<string, unknown> = {}) => ({ place_id: PLACE, path, kind, undone: false, ...extra });

async function draw(setup: (t: FakeTransport) => void, groups: string[] = [...R1_GROUPS, 'runs']): Promise<{ target: HTMLElement; transport: FakeTransport }> {
  const { app, transport } = await appWith((tr) => {
    tr.on('service.hello', ok(hello(LOCAL, groups)));
    tr.on('runs.get', ok({ workspace_id: WS, run: { id: RUN, state: 'completed', agent: { kind: 'agent_instance', agent_instance_id: AGENT } } }));
    tr.on('agents.get', ok({ instance: { display_name: 'Designer' }, tasks: [], uses: [], workspaces: [WS] }));
    setup(tr);
  });
  transport.sent.length = 0;
  const target = document.createElement('div');
  document.body.appendChild(target);
  const block = { kind: 'result', of: 'produced', run_id: RUN, summary: 'Done.', items: [item('a.md'), item('b.md')] };
  drawn = mount(Result as never, { target, props: { backend: app.local, workspaceId: WS, blockId: 'b1', block } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await settle(30);
  return { target, transport };
}

const button = (target: HTMLElement, words: string): HTMLButtonElement | undefined =>
  [...target.querySelectorAll('button')].find((b) => text(b).trim() === words) as HTMLButtonElement | undefined;
const sent = (transport: FakeTransport, command: string) => transport.sent.filter((e) => e.command === command);

describe('Undo the changes a task made (SM-UR)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-UR-5
  it('Happy path — kinds, confirmation, result', async () => {
    let undone = false;
    const { target, transport } = await draw((t) =>
      t
        .on('files.run_changes', () =>
          ok({ changes: [change('a.md', 'changed', { undone }), change('b.md', 'created', { undone })], total: 2, too_many: false }),
        )
        .on('runs.undo_changes', () => {
          undone = true;
          return ok({ restored: 1, binned: 1, brought_back: 0, skipped: [] });
        }),
    );
    expect(sent(transport, 'files.run_changes')[0]?.input).toEqual({ run_id: RUN, limit: 200 });
    const lines = [...target.querySelectorAll('li')].map((li) => text(li));
    expect(lines.find((l) => l.includes('a.md'))).toMatch(/\bchanged\b/);
    expect(lines.find((l) => l.includes('b.md'))).toMatch(/\bnew\b/);
    button(target, 'Undo these changes…')!.click();
    await settle(30);
    const dialog = target.ownerDocument.querySelector('[role="dialog"]')!;
    expect(text(dialog)).toContain('Undo the changes Designer made to 2 files?');
    expect(button(dialog as HTMLElement, 'Cancel')).toBeDefined();
    button(dialog as HTMLElement, 'Undo changes')!.click();
    await settle(30);
    expect(sent(transport, 'runs.undo_changes')[0]?.input).toEqual({ workspace_id: WS, run_id: RUN });
    // The list is read again after the reply.
    await settle(60);
    expect(sent(transport, 'files.run_changes')).toHaveLength(2);
    expect(text(target.querySelector('[aria-live="polite"]')!)).toContain('Put back 2 files.');
    expect(text(target)).toContain('These changes were undone.');
    expect(button(target, 'Undo these changes…')).toBeUndefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-UR-5
  it('Edge case — some files left as they were', async () => {
    const { target } = await draw((t) =>
      t
        .on('files.run_changes', ok({ changes: [change('a.md', 'changed')], total: 1, too_many: false }))
        .on('runs.undo_changes', ok({ restored: 1, binned: 0, brought_back: 0, skipped: [{ place_id: PLACE, path: 'notes/c.md', code: 'FILE_CHANGED_SINCE_RUN' }] })),
    );
    button(target, 'Undo these changes…')!.click();
    await settle(30);
    button(target.ownerDocument.querySelector('[role="dialog"]') as HTMLElement, 'Undo changes')!.click();
    await settle(30);
    const live = text(target.querySelector('[aria-live="polite"]')!);
    expect(live).toContain('Put back 1 file.');
    expect(live).toContain('1 left as they were:');
    expect(live).toContain('c.md: It was changed after the agent finished, so it was left as it is.');
    expect(live).not.toContain('notes/');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-UR-2
  it('Edge case — nothing undoable draws no action', async () => {
    const { target } = await draw((t) => t.on('files.run_changes', ok({ changes: [change('a.md', 'changed', { not_undoable: 'FILE_NOT_KEPT_BEFORE_RUN' })], total: 1, too_many: false })));
    expect(button(target, 'Undo these changes…')).toBeUndefined();
    expect(text(target)).toContain("Ordin didn't keep a copy of it from before the agent changed it.");
  });

  // spec: ordin-desktop/components/ScreensModule#SM-UR-1
  it('Edge case — an older backend', async () => {
    const { target, transport } = await draw(() => undefined, [...R1_GROUPS]);
    expect(sent(transport, 'files.run_changes')).toHaveLength(0);
    expect(text(target)).toContain('a.md');
    expect(button(target, 'Undo these changes…')).toBeUndefined();
  });

  it('Edge case — a refused read is not shown', async () => {
    const { target } = await draw((t) => t.on('files.run_changes', err('FILE_DATASTORE_UNAVAILABLE', 'Something went wrong.')));
    expect(target.querySelector('[role="alert"]')).toBeNull();
    expect(button(target, 'Undo these changes…')).toBeUndefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-UR-3
  it('Edge case — too many changes', async () => {
    const { target } = await draw((t) => t.on('files.run_changes', ok({ changes: [change('a.md', 'created')], total: 1, too_many: true })));
    expect(text(target)).toContain('The agent changed too many files to undo them here.');
    expect(button(target, 'Undo these changes…')).toBeUndefined();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-UR-4
  it('Error path — Cancel sends nothing', async () => {
    const { target, transport } = await draw((t) => t.on('files.run_changes', ok({ changes: [change('a.md', 'changed')], total: 1, too_many: false })));
    button(target, 'Undo these changes…')!.click();
    await settle(30);
    button(target.ownerDocument.querySelector('[role="dialog"]') as HTMLElement, 'Cancel')!.click();
    await settle(30);
    expect(sent(transport, 'runs.undo_changes')).toHaveLength(0);
    expect(target.ownerDocument.querySelector('[role="dialog"]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-UR-5
  it('Error path — the agent is still writing', async () => {
    const { target } = await draw((t) =>
      t
        .on('files.run_changes', ok({ changes: [change('a.md', 'changed')], total: 1, too_many: false }))
        .on('runs.undo_changes', err('FILE_RUN_STILL_WRITING', 'The agent is still working. Undo its changes when its task has ended.')),
    );
    button(target, 'Undo these changes…')!.click();
    await settle(30);
    button(target.ownerDocument.querySelector('[role="dialog"]') as HTMLElement, 'Undo changes')!.click();
    await settle(30);
    expect(text(target.querySelector('[role="alert"]')!)).toContain('The agent is still working. Undo its changes when its task has ended.');
    expect(button(target, 'Undo these changes…')!.disabled).toBe(false);
  });
});
