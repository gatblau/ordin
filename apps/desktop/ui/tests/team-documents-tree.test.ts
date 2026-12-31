// @vitest-environment happy-dom
// A copied folder stays in sight (ScreensModule.md SM-TW-SY-16, decision 117): a team workspace's documents
// folders are rows in Documents, and a line says when a linked local folder became part of the team
// workspace, until the person dismisses it.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest';

import { stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import { APP_KEY } from '../src/lib/shell/context';
import DocumentsTreeGroup from '../src/lib/shell/DocumentsTreeGroup.svelte';
import { DISMISSED_KEY, joinedLine } from '../src/lib/shell/team-documents.svelte';
import { err, hello, LOCAL, ok, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';
import { status, TEAM_GROUPS, teamWs } from './team-workspace-support';

beforeAll(loadWindowCatalogue);
const t = (id: string, args?: Record<string, string | number>) => stripIsolates(rawT(id, args));

let drawn: ReturnType<typeof mount> | null = null;
beforeEach(() => {
  try {
    localStorage.removeItem(DISMISSED_KEY);
  } catch {
    // no storage in this environment
  }
});
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = uid('ws');
const PLACE = uid('team-place');
const KEY = '01a273f9-0000-7000-8000-000000000001';
const text = (el: Element | null): string => (el?.textContent ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const FOLDER = { key: KEY, place_id: PLACE, name: 'neuralx-miniso' };
const copied = (left_here = 0) => ({ key: KEY, name: 'neuralx-miniso', copied_at: '2026-12-14T09:54:07.000Z', left_here });

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

async function draw(team: unknown, statusReply: unknown = null) {
  const reply = statusReply ?? ok(status({ workspace_id: WS, team_workspace: team }));
  const { app, transport } = await appWith((tr) =>
    tr
      .on('service.hello', ok(hello(LOCAL, TEAM_GROUPS)))
      .on('workspaces.links', ok([]))
      .on('team_knowledge.status', reply as never)
      .on('files.list_folder', ok({ items: [{ name: 'requirements-catalogue.md', path: 'requirements-catalogue.md', is_folder: false, kind: 'md', place_id: PLACE, size_bytes: 1, changed_at: '2026-12-14T09:54:07Z', has_versions: false }], next_cursor: null })),
  );
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(DocumentsTreeGroup as never, { target, props: { backend: app.local, workspaceId: WS, initiallyOpen: true } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  return { app, target, transport };
}

describe('A copied folder stays in sight (SM-TW-SY-16)', () => {
  it('Happy path — the team copy is a row in Documents, and it opens to its documents', async () => {
    const { target } = await draw(teamWs({ documents_folders: [FOLDER], folders_copied: [] }));
    const row = [...target.querySelectorAll('button')].find((b) => text(b) === 'neuralx-miniso');
    expect(row, 'a row for the team documents folder').toBeDefined();
    row?.click();
    await flush();
    expect(text(target)).toContain('requirements-catalogue.md');
  });

  it('Happy path — the copy is said in plain words, with no count when nothing stayed behind', async () => {
    const { target } = await draw(teamWs({ documents_folders: [FOLDER], folders_copied: [copied(0)] }));
    expect(text(target)).toContain(t('team-docs-folder-joined', { name: 'neuralx-miniso' }));
    expect(text(target)).not.toContain(t('team-docs-folder-left-here', { count: 0 }));
  });

  it('Edge case — files stayed on this computer', async () => {
    const { target } = await draw(teamWs({ documents_folders: [FOLDER], folders_copied: [copied(3)] }));
    expect(text(target)).toContain(t('team-docs-folder-left-here', { count: 3 }));
    expect(stripIsolates(joinedLine(copied(3)))).toBe(`${t('team-docs-folder-joined', { name: 'neuralx-miniso' })} ${t('team-docs-folder-left-here', { count: 3 })}`);
  });

  it('Edge case — Dismiss puts the line away and sends no command', async () => {
    const { target, transport } = await draw(teamWs({ documents_folders: [FOLDER], folders_copied: [copied(0)] }));
    const before = transport.sent.length;
    const dismiss = [...target.querySelectorAll('button')].find((b) => text(b) === t('team-docs-folder-dismiss'));
    expect(dismiss).toBeDefined();
    dismiss?.click();
    await flush();
    expect(text(target)).not.toContain(t('team-docs-folder-joined', { name: 'neuralx-miniso' }));
    expect(transport.sent.slice(before).filter((s) => s.command !== 'workspaces.links' && s.command !== 'team_knowledge.status')).toEqual([]);
  });

  it('Edge case — not a team workspace: no team row and no line', async () => {
    const { target } = await draw(null);
    expect(text(target)).not.toContain('neuralx-miniso');
  });

  it('Error — the status answers an error: no team row and no line', async () => {
    const { target } = await draw(null, err('TEAM_NOT_ON', 'Team knowledge is off'));
    expect(text(target)).not.toContain('neuralx-miniso');
  });
});
