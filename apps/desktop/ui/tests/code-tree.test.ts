// @vitest-environment happy-dom
// The Code group in the side tree (ScreensModule.md SM-CG-1 to SM-CG-4): one test per Gherkin scenario of
// the amendment that Phase 5 of plan 29 builds, plus the file's waiting mark.
import { flushSync, mount, unmount } from 'svelte';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import CodeTreeGroup from '../src/lib/shell/CodeTreeGroup.svelte';
import { editedFiles, gitStateChanged, revealInCode } from '../src/lib/shell/code-tree.svelte';
import { APP_KEY } from '../src/lib/shell/context';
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
const review = (files: string[]) => [{ new_problems: [], task: { id: uid('task'), state: 'ready_for_review' }, files: files.map((path) => ({ path, status: 'modified', diff: '@@' })) }];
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
  // Scenario: Happy path — choosing Code unfolds the group and opens no screen (SM-CG-1, SM-CG-10)
  // spec: ordin-desktop/components/ScreensModule#SM-CG-10
  it('shows Code with the changes waiting and unfolds the group without opening a screen', async () => {
    const { app, transport, target } = await draw();
    const code = row(target, 'Code');
    expect(clean(code.querySelector('.count')?.getAttribute('aria-label'))).toBe('2 changes waiting for your review');
    await click(code);
    expect(front(app)).toBeNull();
    expect(code.closest('[role="treeitem"]')?.getAttribute('aria-expanded')).toBe('true');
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
    // SM-CP-9: Commit… after Review changes.
    // spec: ordin-desktop/components/ScreensModule#SM-CP-9
    expect(items()).toEqual(['Review changes', 'Commit…', 'Open in IntelliJ IDEA', 'Open terminal', 'Project settings', 'Copy path', 'Remove from this workspace…']);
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
    // SM-TB-5: the editor's tab is titled with the file's name.
    // spec: ordin-desktop/components/ScreensModule#SM-TB-5
    const tab = app.screens.tabs(ScreenAreaState.scope(LOCAL, WS)).find((t) => t.key === `code-editor:${PROJECT}:internal/invoice.go`);
    expect(tab?.title).toBe('invoice.go');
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
    // SM-CP-9: Commit… after Review changes.
    expect(items()).toEqual(['Review changes', 'Commit…', 'Open in IntelliJ IDEA', 'Open terminal', 'New coding task…', 'Check the code against the documents', 'Remove from this workspace…']);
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

  // SM-CG-3: the engineer's and an agent's change to the same file is marked code-row-both-changed; the run
  // names the file in `both_changed` (SM-FBR-3).
  it('marks a file both the engineer and an agent changed', async () => {
    const both = [{ ...review(['internal/invoice.go', 'go.mod'])[0], both_changed: ['internal/invoice.go'] }];
    const { target } = await draw({ replies: { 'projects.status': ok([{ path: 'internal/invoice.go', status: 'modified' }]), 'projects.review': ok(both) } });
    await unfoldToFile(target);
    expect(clean(row(target, 'invoice.go').querySelector('.count')?.getAttribute('aria-label'))).toBe('1 change waiting — you and the agent both changed this file');
  });
});

// The Code tree as an IDE's (ScreensModule.md amendment 2026-12-07, SM-CT-1 to SM-CT-5).
describe('The Code tree as an IDE (SM-CT-1 to SM-CT-5)', () => {
  const UI = join(__dirname, '..');
  const ideTree = (input: unknown) => {
    const folder = (input as { folder: string }).folder;
    const items = folder === '' ? [entry('src', 'src/', true), entry('new.go', 'new.go', false), entry('old.txt', 'old.txt', false)] : [entry('edge.rs', 'src/edge.rs', false)];
    return ok({ items, next_cursor: null });
  };
  async function unfoldSrc(target: HTMLElement): Promise<void> {
    await click(row(target, 'Code'));
    await click(row(target, 'supplier-portal'));
    await click(row(target, 'src'));
  }
  const iconOf = (button: HTMLElement): { name: string | null | undefined; tint: string | null | undefined } => ({
    name: button.querySelector('.icon-tile use')?.getAttribute('href'),
    tint: button.querySelector('.icon-tile')?.getAttribute('data-tint'),
  });

  // Scenario: Happy path — names and icons (SM-CT-1, SM-CT-2)
  // spec: ordin-desktop/components/ScreensModule#SM-CT-1
  // spec: ordin-desktop/components/ScreensModule#SM-CT-2
  it('draws the folder "src" as it is and edge.rs with the Rust icon and tint', async () => {
    const { target } = await draw({ replies: { 'files.list_folder': ideTree } });
    await unfoldSrc(target);
    const src = row(target, 'src');
    expect(clean(src.querySelector('.tree-name')?.textContent)).toBe('src');
    // The leaf style draws a name with no change of case (tokens.css `.tree-row.leaf`).
    expect(src.classList.contains('leaf')).toBe(true);
    expect(readFileSync(join(UI, 'src/styles/tokens.css'), 'utf8')).not.toMatch(/\.tree-row[^{]*\{[^}]*text-transform/);
    const rs = iconOf(row(target, 'edge.rs'));
    expect(String(rs.name)).toContain('i-lang-rust');
    expect(rs.tint).toBe('lang-rust');
    const plain = iconOf(row(target, 'old.txt'));
    expect(String(plain.name)).toContain('i-code');
    expect(plain.tint).toBeNull();
  });

  // Show in Code from a document page (SM-TB-2): the group unfolds to the file and selects its row.
  // spec: ordin-desktop/components/ScreensModule#SM-TB-2
  it('reveals and selects a file asked for by Show in Code', async () => {
    const { target } = await draw({ replies: { 'files.list_folder': ideTree } });
    revealInCode(PLACE, 'src/edge.rs');
    await settle();
    await settle();
    flushSync();
    const edge = row(target, 'edge.rs');
    expect(edge.classList.contains('selected')).toBe(true);
    expect(edge.closest('[role="treeitem"]')?.getAttribute('aria-selected')).toBe('true');
  });

  // SM-CT-6: a file with unsaved edits is drawn as changed, and so is its folder; clean again, it is not.
  // spec: ordin-desktop/components/ScreensModule#SM-CT-6
  it('draws a file with unsaved edits as changed until the edits are gone', async () => {
    const { target } = await draw({ replies: { 'files.list_folder': ideTree } });
    await unfoldSrc(target);
    editedFiles.add(`${PLACE}:src/edge.rs`);
    flushSync();
    expect(row(target, 'edge.rs').querySelector('.git-mark')?.textContent).toBe('M');
    expect(row(target, 'src').querySelector('.tree-name')?.classList.contains('git-changed')).toBe(true);
    editedFiles.delete(`${PLACE}:src/edge.rs`);
    flushSync();
    expect(row(target, 'edge.rs').querySelector('.git-mark')).toBeNull();
  });

  // SM-CT-7: the repository row is the name as it is, with the branch after it in the muted style.
  // spec: ordin-desktop/components/ScreensModule#SM-CT-7
  it("draws the repository's name as it is and its branch after it", async () => {
    const { target } = await draw({ replies: { 'files.list_folder': ideTree } });
    await click(row(target, 'Code'));
    const repo = row(target, 'supplier-portal');
    expect(repo.classList.contains('leaf')).toBe(true);
    expect(clean(repo.querySelector('.branch')?.textContent)).toBe('main');
  });

  // SM-RG-15: a group's row is written like every other row of the tree.
  // spec: ordin-desktop/components/ScreensModule#SM-RG-15
  it('writes a group in the same letter case as the other rows', async () => {
    const { target } = await draw({ replies: { 'files.list_folder': ideTree } });
    expect(row(target, 'Code').classList.contains('leaf')).toBe(false);
    expect(readFileSync(join(UI, 'src/styles/tokens.css'), 'utf8')).not.toMatch(/\.tree-row[^{]*\{[^}]*text-transform/);
  });

  // Scenario: Happy path — Git state colours (SM-CT-3)
  // spec: ordin-desktop/components/ScreensModule#SM-CT-3
  it('colours a changed file and its folder, and a new file, with their marks', async () => {
    const { target } = await draw({ replies: { 'files.list_folder': ideTree, 'projects.status': ok([{ path: 'src/edge.rs', status: 'modified' }, { path: 'new.go', status: 'new' }, { path: 'gone.go', status: 'deleted' }]) } });
    await unfoldSrc(target);
    const edge = row(target, 'edge.rs');
    expect(edge.querySelector('.tree-name')?.classList.contains('git-changed')).toBe(true);
    const mark = edge.querySelector('.git-mark');
    expect(clean(mark?.textContent)).toBe('M');
    expect(mark?.getAttribute('aria-label')).toBe('Changed');
    expect(row(target, 'src').querySelector('.tree-name')?.classList.contains('git-changed')).toBe(true);
    expect(row(target, 'src').querySelector('.git-mark')).toBeNull();
    const added = row(target, 'new.go');
    expect(added.querySelector('.tree-name')?.classList.contains('git-new')).toBe(true);
    expect(clean(added.querySelector('.git-mark')?.textContent)).toBe('A');
    expect(row(target, 'gone.go')).toBeUndefined();
  });

  // Scenario: Error path — status refused (SM-CT-3)
  it('colours nothing and draws no error when projects.status is refused', async () => {
    const { target } = await draw({ replies: { 'files.list_folder': ideTree, 'projects.status': err('PROJ_FILES_FAILED', 'The files could not be read.') } });
    await unfoldSrc(target);
    expect(target.querySelector('.git-mark, .git-changed, .git-new, .git-conflict')).toBeNull();
    expect(target.querySelector('.error-line, [role=alert]')).toBeNull();
  });

  // SM-CT-3: a save or a commit elsewhere, and the window's focus, read the Git state again.
  it('reads projects.status again after a save or a commit and on focus', async () => {
    const { transport, target } = await draw({ replies: { 'files.list_folder': ideTree } });
    const reads = (): number => transport.sentOf('projects.status').length;
    const before = reads();
    gitStateChanged();
    await flush();
    expect(reads()).toBe(before + 1);
    window.dispatchEvent(new Event('focus'));
    await flush();
    expect(reads()).toBe(before + 2);
    expect(target).toBeTruthy();
  });

  // SM-CT-5: the rail's top row is sticky, so the tree scrolls under it.
  // spec: ordin-desktop/components/ScreensModule#SM-CT-5
  it("keeps the rail's top row in view", () => {
    const rail = readFileSync(join(UI, 'src/lib/shell/SideRail.svelte'), 'utf8');
    expect(rail).toMatch(/<div class="find-row">/);
    expect(rail).toMatch(/\.find-row \{[^}]*position: sticky;[^}]*inset-block-start: 0;/);
  });
});

// spec: ordin-desktop/components/ScreensModule#SM-CG-RM-1
describe('SM-CG-RM-1 — removing one of several repositories', () => {
  const PLACE_B = uid('place-b');
  const PROJECT_B = uid('project-b');
  const linkB = (): SourceLink => ({ ...repoLink(), id: uid('link-b'), origin_location: '/code/billing', display_name: 'billing', place_id: PLACE_B }) as SourceLink;
  const projectB = { ...project, id: PROJECT_B, display_name: 'billing', place_id: PLACE_B };
  const two = () => draw({ links: [repoLink(), linkB()], replies: { 'projects.for_place': (input) => ok((input as { place_id: string }).place_id === PLACE_B ? projectB : project) } });

  it('with two repositories the Code menu offers no Remove', async () => {
    const { target } = await two();
    await openMenu(target, 'Code');
    expect(items()).not.toContain('Remove from this workspace…');
  });

  it('each repository row offers Remove, and it removes that repository', async () => {
    const { transport, target } = await two();
    await click(row(target, 'Code'));
    await openMenu(target, 'billing');
    await pick('Remove from this workspace…');
    expect(clean(document.body.textContent)).toContain('Remove “billing” from this workspace?');
    const confirm = [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => clean(b.textContent) === 'Remove') as HTMLButtonElement;
    await click(confirm);
    const sent = transport.sent.find((s) => s.command === 'workspaces.remove_link');
    expect((sent?.input as { source_link_id: string }).source_link_id).toBe(uid('link-b'));
  });
});
