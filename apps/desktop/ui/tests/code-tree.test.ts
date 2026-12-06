// @vitest-environment happy-dom
// The Code group in the side tree (ScreensModule.md SM-CG-1 to SM-CG-4): one test per Gherkin scenario of
// the amendment that Phase 5 of plan 29 builds, plus the file's waiting mark.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import CodeTreeGroup from '../src/lib/shell/CodeTreeGroup.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import TreeShowSwitch from '../src/lib/shell/TreeShowSwitch.svelte';
import { takeChangesFocus } from '../src/lib/views/engineering/changes-focus';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import type { SourceLink } from '../src/lib/service-api/types.gen';
import { err, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = uid('ws');
const PLACE = uid('place');
const PROJECT = uid('project');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const repoLink = (): SourceLink =>
  ({ id: uid('link'), workspace_id: WS, kind: 'git_repository_folder', origin_location: '/code/supplier-portal', display_name: 'supplier-portal', state: 'active', added_at: '2026-12-06T10:00:00.000Z', place_id: PLACE, filed_in: '' }) as SourceLink;
const docLink = (): SourceLink =>
  ({ id: uid('doc'), workspace_id: WS, kind: 'local_folder', origin_location: '/docs', display_name: 'docs', state: 'active', added_at: '2026-12-06T10:00:00.000Z', place_id: uid('docplace'), filed_in: '' }) as SourceLink;
const project = { id: PROJECT, display_name: 'supplier-portal', current_branch: 'main', place_id: PLACE, check_commands: [], is_git_repository: true, language_servers_in_use: [], opened_at: '2026-12-06T10:00:00Z', state: 'open' };
const entry = (name: string, path: string, is_folder: boolean) =>
  ({ name, path, is_folder, kind: is_folder ? '' : 'go', place_id: PLACE, size_bytes: 1, changed_at: '2026-12-06T10:00:00Z', has_versions: false });
const pending = (file: string) => ({ id: uid('entry'), file, hunk: '@@', state: 'pending' });
const review = (files: string[]) => [{ new_problems: [], task: { id: uid('task') }, change_set: { id: uid('cs'), coding_task_id: uid('ct'), created_at: '2026-12-06T10:00:00Z', project_id: PROJECT, run_id: uid('run'), state: 'open', entries: files.map(pending) } }];
const IDEA = { id: 'intellij-idea', name: 'IntelliJ IDEA', enabled: true };

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

type Reply = Parameters<Awaited<ReturnType<typeof appWith>>['transport']['on']>[1];

async function draw(options: { links?: SourceLink[]; replies?: Record<string, Reply> } = {}) {
  const { app, transport } = await appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('workspaces.links', ok(options.links ?? [repoLink()]))
      .on('projects.for_place', ok(project))
      .on('projects.review', ok(review(['internal/invoice.go', 'go.mod'])))
      .on('projects.ides', ok([IDEA]))
      .on('projects.open_in_ide', ok({}))
      .on('projects.status', ok([]))
      .on('ordin.send_message', ok({ message_id: uid('msg') }))
      .on('workspaces.remove_link', ok({}))
      .on('files.list_folder', (input) => {
        const folder = (input as { folder: string }).folder;
        const items = folder === '' ? [entry('internal', 'internal/', true), entry('go.mod', 'go.mod', false), entry('rates.md', 'rates.md', false)] : [entry('invoice.go', 'internal/invoice.go', false)];
        return ok({ items, next_cursor: null });
      });
    for (const [command, reply] of Object.entries(options.replies ?? {})) t.on(command as never, reply);
    return t;
  });
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(CodeTreeGroup as never, { target, props: { backend: app.local, workspaceId: WS } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  return { app, transport, target };
}

const rows = (target: HTMLElement): HTMLButtonElement[] => [...target.querySelectorAll<HTMLButtonElement>('.tree-row')];
const row = (target: HTMLElement, name: string): HTMLButtonElement => rows(target).find((b) => clean(b.querySelector('.tree-name')?.textContent).startsWith(name)) as HTMLButtonElement;
const items = (): string[] => [...document.querySelectorAll('[role=menuitem]')].map((b) => clean(b.textContent));
async function click(button: HTMLElement): Promise<void> {
  button.click();
  await flush();
}
async function openMenu(target: HTMLElement, name: string): Promise<void> {
  const line = row(target, name).closest('.tree-line') as HTMLElement;
  await click(line.querySelector('.tree-action[aria-haspopup]') as HTMLButtonElement);
}
async function pick(label: string): Promise<void> {
  await click([...document.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === label) as HTMLButtonElement);
}
const front = (app: Awaited<ReturnType<typeof draw>>['app']): string | null => app.screens.front(ScreenAreaState.scope(LOCAL, WS));
async function unfoldToFile(target: HTMLElement): Promise<void> {
  await click(row(target, 'Code'));
  await click(row(target, 'supplier-portal'));
  await click(row(target, 'internal'));
}

describe('The Code group (SM-CG-1 to SM-CG-4)', () => {
  // Scenario: Happy path — the Code group opens Changes waiting (SM-CG-1)
  // spec: ordin-desktop/components/ScreensModule#SM-CG-1
  it('shows Code with the changes waiting and opens Changes waiting for the repository', async () => {
    const { app, transport, target } = await draw();
    const code = row(target, 'Code');
    expect(clean(code.querySelector('.count')?.getAttribute('aria-label'))).toBe('2 changes waiting for your review');
    await click(code);
    expect(front(app)).toBe(`changes-waiting:${PROJECT}`);
    expect(transport.sent.some((s) => s.command === 'projects.for_place' && (s.input as { place_id: string }).place_id === PLACE)).toBe(true);
  });

  // Scenario: Edge — no repository, no Code group (SM-CG-1)
  it('draws no Code group when the workspace links no code repository', async () => {
    const { transport, target } = await draw({ links: [docLink()] });
    expect(target.querySelector('[data-testid=tree-code]')).toBeNull();
    expect(transport.sent.some((s) => s.command === 'projects.for_place')).toBe(false);
  });

  // Scenario: Happy path — a repository row's menu (SM-CG-2)
  // spec: ordin-desktop/components/ScreensModule#SM-CG-2
  it("offers the repository's actions in its menu and opens Project settings", async () => {
    const { app, target } = await draw();
    await click(row(target, 'Code'));
    expect(clean(row(target, 'supplier-portal').querySelector('.branch')?.textContent)).toBe('main');
    await openMenu(target, 'supplier-portal');
    expect(items()).toEqual(['Review changes', 'Open in IntelliJ IDEA', 'Open terminal', 'Project settings', 'Copy path']);
    await pick('Project settings');
    expect(front(app)).toBe(`project-settings:${PROJECT}`);
  });

  // Scenario: Error — the repository cannot be read (SM-CG-2)
  it("shows the not-found sentence and no children when the place is not open as a project", async () => {
    const { transport, target } = await draw({ replies: { 'projects.for_place': ok(null) } });
    await click(row(target, 'Code'));
    expect(clean(target.textContent)).toContain("That project wasn't found.");
    expect(row(target, 'supplier-portal')).toBeUndefined();
    expect(transport.sent.some((s) => s.command === 'files.list_folder')).toBe(false);
  });

  // Scenario: Happy path — a file opens in the editor (SM-CG-3)
  // spec: ordin-desktop/components/ScreensModule#SM-CG-3
  it('opens the code editor on a file and marks a file with changes waiting', async () => {
    const { app, target } = await draw();
    await unfoldToFile(target);
    const file = row(target, 'invoice.go');
    expect(clean(file.querySelector('.count')?.getAttribute('aria-label'))).toBe('1 change waiting for your review');
    await click(file);
    expect(front(app)).toBe(`code-editor:${PROJECT}:internal/invoice.go`);
  });

  // Scenario: Happy path — Open in IntelliJ IDEA from a file row (SM-CG-4)
  // spec: ordin-desktop/components/ScreensModule#SM-CG-4
  it("sends projects.open_in_ide with the file's path and writes nothing to the conversation", async () => {
    const { transport, target } = await draw();
    await unfoldToFile(target);
    transport.sent.length = 0;
    await openMenu(target, 'invoice.go');
    expect(items()).toEqual(['Open in editor', 'Open in IntelliJ IDEA', 'Review changes', 'Copy path']);
    await pick('Open in IntelliJ IDEA');
    const sent = transport.sent.find((s) => s.command === 'projects.open_in_ide');
    expect(sent?.input).toEqual({ project_id: PROJECT, ide_id: 'intellij-idea', path: 'internal/invoice.go' });
    expect(transport.sent.some((s) => s.command === 'ordin.send_message')).toBe(false);
  });

  // Scenario: Edge — Open in IDE on a folder row (SM-CG-4)
  it('offers no Open in item on a folder row', async () => {
    const { target } = await draw();
    await click(row(target, 'Code'));
    await click(row(target, 'supplier-portal'));
    const folder = row(target, 'internal').closest('.tree-line') as HTMLElement;
    expect(folder.querySelector('.tree-action[aria-haspopup]')).toBeNull();
    expect(items()).toEqual([]);
  });

  // Scenario: Error — the IDE cannot be started (SM-CG-4)
  it('draws the refusal in a status line when the IDE cannot be started', async () => {
    const { transport, target } = await draw({ replies: { 'projects.open_in_ide': err('PROJ_IDE_START_FAILED', "IntelliJ IDEA couldn't be started.") } });
    await click(row(target, 'Code'));
    await openMenu(target, 'supplier-portal');
    await pick('Open in IntelliJ IDEA');
    expect(clean(target.textContent)).toContain("IntelliJ IDEA couldn't be started.");
    expect(transport.sent.some((s) => s.command === 'ordin.send_message')).toBe(false);
  });

  // Error Table: a folder of a repository cannot be listed (SM-CG-2)
  it('shows the listing refusal under the folder with Try again', async () => {
    const { target } = await draw({ replies: { 'files.list_folder': err('FILE_NOT_FOUND', 'That file or folder is no longer there.', { action: 'try_again' }) } });
    await click(row(target, 'Code'));
    await click(row(target, 'supplier-portal'));
    expect(clean(target.textContent)).toContain('That file or folder is no longer there.');
  });

  // FU-012 (plan 29 Phase 8): the Code group's items that wait on the document side and the code check.
  // Scenario: Happy path — check the code against the documents (SM-CG-6)
  // spec: ordin-desktop/components/ScreensModule#SM-CG-6
  it('sends the question to the conversation from Check the code against the documents and opens no screen', async () => {
    const { app, transport, target } = await draw();
    await openMenu(target, 'Code');
    expect(items()).toEqual(['Review changes', 'Open in IntelliJ IDEA', 'Open terminal', 'Check the code against the documents', 'Remove from this workspace…']);
    const before = front(app);
    await pick('Check the code against the documents');
    const sent = transport.sent.find((s) => s.command === 'ordin.send_message');
    expect(sent?.input).toEqual({ workspace_id: WS, text: 'Does the code match the documents in this workspace?' });
    expect(front(app)).toBe(before);
  });

  // SM-CG-1: Remove [repository] from this workspace… asks first, then removes the link.
  it('removes the repository from the workspace after the confirmation', async () => {
    const { transport, target } = await draw();
    await openMenu(target, 'Code');
    await pick('Remove from this workspace…');
    expect(clean(document.body.textContent)).toContain('Remove “supplier-portal” from this workspace?');
    expect(transport.sent.some((s) => s.command === 'workspaces.remove_link')).toBe(false);
    const confirm = [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Remove') as HTMLButtonElement;
    await click(confirm);
    const sent = transport.sent.find((s) => s.command === 'workspaces.remove_link');
    expect((sent?.input as { source_link_id: string }).source_link_id).toBeTruthy();
  });

  // SM-CG-3 and SM-CG-5.2: a Markdown file opens as a document, and its menu leads with Show as a document.
  // spec: ordin-desktop/components/ScreensModule#SM-CG-3
  it('opens a Markdown file as a document and offers Show as a document first', async () => {
    const { app, target } = await draw();
    await click(row(target, 'Code'));
    await click(row(target, 'supplier-portal'));
    await openMenu(target, 'rates.md');
    expect(items()[0]).toBe('Show as a document');
    await pick('Show as a document');
    expect(front(app)).toBe(`document:${PLACE}:rates.md`);
    await click(row(target, 'rates.md'));
    expect(front(app)).toBe(`document:${PLACE}:rates.md`);
  });

  // SM-CG-3: Review changes on a file opens Changes waiting at the file's first entry.
  it("opens Changes waiting at the file's first entry from Review changes", async () => {
    const { app, target } = await draw();
    await unfoldToFile(target);
    await openMenu(target, 'invoice.go');
    await pick('Review changes');
    expect(front(app)).toBe(`changes-waiting:${PROJECT}`);
    expect(takeChangesFocus(PROJECT)).toBe('internal/invoice.go');
    expect(takeChangesFocus(PROJECT)).toBeNull();
  });

  // SM-CG-3: the engineer's and an agent's change to the same file is marked code-row-both-changed.
  it('marks a file both the engineer and an agent changed', async () => {
    const { target } = await draw({ replies: { 'projects.status': ok([{ path: 'internal/invoice.go', status: 'modified' }]) } });
    await unfoldToFile(target);
    expect(clean(row(target, 'invoice.go').querySelector('.count')?.getAttribute('aria-label'))).toBe('1 change waiting — you and the agent both changed this file');
  });
});

describe('Show: Documents · Code (SM-CG-5.1)', () => {
  async function drawSwitch(links: SourceLink[], show = { documents: true, code: true }) {
    const changes: { documents: boolean; code: boolean }[] = [];
    const { app } = await appWith((t) => t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS]))).on('workspaces.links', ok(links)));
    const target = document.createElement('div');
    document.body.appendChild(target);
    drawn = mount(TreeShowSwitch as never, { target, props: { backend: app.local, workspaceId: WS, show, onchange: (s: { documents: boolean; code: boolean }) => changes.push(s) } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
    await flush();
    return { target, changes };
  }

  // Scenario: Edge — one group always stays shown (SM-CG-5.1)
  // spec: ordin-desktop/components/ScreensModule#SM-CG-5
  it('keeps Code on when it is the only one pressed', async () => {
    const { target, changes } = await drawSwitch([repoLink()], { documents: false, code: true });
    const code = [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Code') as HTMLButtonElement;
    expect(code.getAttribute('aria-pressed')).toBe('true');
    await click(code);
    expect(changes).toEqual([]);
  });

  it('hides Documents when Documents is pressed off', async () => {
    const { target, changes } = await drawSwitch([repoLink()]);
    expect(target.querySelector('[data-testid=rail-show-documents-code]')?.getAttribute('aria-label')).toBe('Show: Documents · Code');
    const docs = [...target.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Documents') as HTMLButtonElement;
    await click(docs);
    expect(changes).toEqual([{ documents: false, code: true }]);
  });

  it('is not drawn without a code repository', async () => {
    const { target } = await drawSwitch([docLink()]);
    expect(target.querySelector('[data-testid=rail-show-documents-code]')).toBeNull();
  });
});
