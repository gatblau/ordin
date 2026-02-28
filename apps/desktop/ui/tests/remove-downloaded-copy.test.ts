// Removing the link of a copy Ordin downloaded (SM-CL-7, SM-CL-9): keep it or move it to the bin.
import { beforeAll, describe, expect, it } from 'vitest';

import DocumentsTreeGroup from '../src/lib/shell/DocumentsTreeGroup.svelte';
import { DocumentLinksModel } from '../src/lib/views/add/links-model.svelte';
import { err, R1_GROUPS, ok } from './support/fake-backend';
import { html, loadWindowCatalogue } from './support/ssr';
import { backendWith, text, WS } from './fixed-support';
import { uid } from './support/ids';

beforeAll(loadWindowCatalogue);

const GROUPS = [...R1_GROUPS];
const PATH = '/Users/sam/ordin/code/portal';
const PORTAL = { id: uid('l-portal'), kind: 'git_repository_folder', display_name: 'portal', state: 'active', workspace_id: WS, added_at: '2026-02-28T09:00:00.000Z', origin_location: PATH, place_id: uid('p-portal') } as never;
const facts = (over: Record<string, unknown> = {}) => ok({ downloaded_by_ordin: true, uncommitted_files: 0, unpushed_commits: 0, stashes: 0, ...over });
const tree = (state: unknown, model: DocumentLinksModel) => html(DocumentsTreeGroup, { backend: state, workspaceId: WS, model, initiallyOpen: true });

/** Waits until the facts read has answered. */
async function asked(model: DocumentLinksModel): Promise<void> {
  model.askRemove(PORTAL);
  for (let i = 0; i < 20 && model.copyFacts === null; i++) await Promise.resolve();
}

describe('Removing a downloaded copy’s link (SM-CL-7)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-CL-7
  it('Removing a downloaded copy’s link keeps the copy by default', async () => {
    const { handle, transport, state } = await backendWith({ groups: GROUPS, setup: (tr) => tr.on('projects.clone_removal_facts', facts()).on('workspaces.remove_link', ok({})) });
    const model = new DocumentLinksModel(handle, WS);
    await asked(model);
    expect(transport.sentOf('projects.clone_removal_facts')[0]?.input).toEqual({ source_link_id: uid('l-portal') });
    const out = tree(state, model);
    expect(out).toContain('<fieldset');
    expect(text(out)).toContain('The copy Ordin downloaded');
    expect(text(out)).toContain('Keep the copy on this computer');
    expect(model.deleteCopy).toBe(false);
    expect(await model.confirmRemove()).toBe('portal');
    expect(transport.sentOf('workspaces.remove_link')).toHaveLength(1);
    expect(transport.sentOf('projects.delete_downloaded_copy')).toHaveLength(0);
    expect(model.copyOutcome).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CL-7
  // spec: ordin-desktop/components/ScreensModule#SM-CL-9
  it('Removing and deleting a copy with unsaved work', async () => {
    const { handle, transport, state } = await backendWith({
      groups: GROUPS,
      setup: (tr) =>
        tr
          .on('projects.clone_removal_facts', facts({ uncommitted_files: 2, unpushed_commits: 1 }))
          .on('workspaces.remove_link', ok({}))
          .on('projects.delete_downloaded_copy', ok({})),
    });
    const model = new DocumentLinksModel(handle, WS);
    await asked(model);
    model.deleteCopy = true;
    const out = tree(state, model);
    expect(text(out)).toContain('The copy has 2 changed files, 1 commits not on GitHub and 0 stashes. They go to the bin with it.');
    expect(out).toContain('aria-describedby="remove-copy-unsaved"');
    expect(await model.confirmRemove()).toBe('portal');
    expect(transport.sent.map((e) => e.command).filter((c) => c === 'workspaces.remove_link' || c === 'projects.delete_downloaded_copy')).toEqual(['workspaces.remove_link', 'projects.delete_downloaded_copy']);
    expect(transport.sentOf('projects.delete_downloaded_copy')[0]?.input).toEqual({ path: PATH });
    expect(model.copyOutcome).toEqual({ kind: 'deleted' });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CL-7
  it('A folder the person linked themselves', async () => {
    const { handle, state } = await backendWith({ groups: GROUPS, setup: (tr) => tr.on('projects.clone_removal_facts', facts({ downloaded_by_ordin: false })) });
    const model = new DocumentLinksModel(handle, WS);
    model.askRemove(PORTAL);
    for (let i = 0; i < 20; i++) await Promise.resolve();
    expect(model.copyFacts).toBeNull();
    expect(text(tree(state, model))).not.toContain('Move the copy to the bin');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CL-7
  it('Error — the copy is still used elsewhere', async () => {
    const { handle, state } = await backendWith({
      groups: GROUPS,
      setup: (tr) =>
        tr
          .on('projects.clone_removal_facts', facts())
          .on('workspaces.remove_link', ok({}))
          .on('projects.delete_downloaded_copy', err('PROJ_CLONE_STILL_LINKED', 'Another workspace still uses this folder, so it was kept.')),
    });
    const model = new DocumentLinksModel(handle, WS);
    await asked(model);
    model.deleteCopy = true;
    expect(await model.confirmRemove()).toBe('portal');
    expect(model.copyOutcome).toEqual({ kind: 'kept', error: expect.objectContaining({ code: 'PROJ_CLONE_STILL_LINKED' }) });
    expect(model.removing).toBeNull();
    void state;
  });
});
