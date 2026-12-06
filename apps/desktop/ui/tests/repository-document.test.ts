// SM-CG-5.2 and SM-CG-5.3: a Markdown file of a linked code repository opened as a document saves through
// `projects.save_file`, never `files.save_edit`, and draws no send-back button.
import { beforeAll, describe, expect, it } from 'vitest';

import { DocumentController } from '../src/lib/views/authoring/document.svelte';
import { err, ok } from './support/fake-backend';
import { loadWindowCatalogue } from './support/ssr';
import { backendWith, WS } from './fixed-support';

beforeAll(loadWindowCatalogue);

const PLACE = '0192f200-0000-7000-8000-0000000000c1';
const PROJECT = '0192f200-0000-7000-8000-0000000000c2';
const PATH = 'docs/rates.md';
const markdown = { kind: 'text', markdown: true, text: '# Rates\n\nOld line', truncated: false };
const version = { id: '0192f200-0000-7000-8000-0000000000c3', version: 1, created_at: '2026-12-06T10:00:00Z', hash: 'a'.repeat(64), path: PATH, place_id: PLACE, origin: { kind: 'person' } };
const repoLink = { id: 'link', workspace_id: WS, kind: 'git_repository_folder', origin_location: '/code/supplier-portal', display_name: 'supplier-portal', state: 'active', added_at: '2026-12-06T10:00:00Z', place_id: PLACE, filed_in: '' };

async function repositoryDocument(save: unknown) {
  const made = await backendWith({
    setup: (tr) => {
      tr.on('files.preview', ok(markdown))
        .on('files.versions', ok([version]))
        .on('home.document_opened', ok({}))
        .on('files.published_copies', ok([]))
        .on('workspaces.working_copy_item_at', ok({ state: 'changed' }))
        .on('workspaces.links', ok([repoLink]))
        .on('projects.for_place', ok({ id: PROJECT, place_id: PLACE }))
        .on('projects.save_file', save as never);
    },
  });
  const c = new DocumentController(made.handle, PLACE, PATH, WS);
  await c.load();
  await c.loadPlaceName();
  return { ...made, c };
}

describe('A repository document (SM-CG-5)', () => {
  // Scenario: Happy path — rates.md edited as a document (SM-CG-5.2)
  // spec: ordin-desktop/components/ScreensModule#SM-CG-5
  it('saves through projects.save_file and never files.save_edit', async () => {
    const { c, transport } = await repositoryDocument(ok('0192f200-0000-7000-8000-0000000000c4'));
    expect(c.repositoryProjectId).toBe(PROJECT);
    c.startEdit();
    c.draft = '# Rates\n\nNew line';
    expect(await c.save()).toBe(true);
    expect(transport.sentOf('projects.save_file')[0]?.input).toEqual({ project_id: PROJECT, path: PATH, text: '# Rates\n\nNew line', expected_hash: 'a'.repeat(64) });
    expect(transport.sentOf('files.save_edit')).toHaveLength(0);
  });

  // Scenario: Error — the file changed meanwhile (SM-CG-5.2)
  it('keeps the edited text and draws the sentence with Try again on PROJ_FILES_FAILED', async () => {
    const { c } = await repositoryDocument(err('PROJ_FILES_FAILED', "The file couldn't be saved.", { action: 'try_again' }));
    c.startEdit();
    c.draft = 'typed text';
    expect(await c.save()).toBe(false);
    expect(c.saveError?.code).toBe('PROJ_FILES_FAILED');
    expect(c.editing).toBe(true);
    expect(c.draft).toBe('typed text');
  });

  // SM-CG-5.3: the edit goes back only with the engineer's commit; no send-back button.
  it('offers no send-back for a repository file even when its item changed', async () => {
    const { c } = await repositoryDocument(ok('x'));
    await c.loadItem();
    expect(c.canSendBack).toBe(false);
  });
});
