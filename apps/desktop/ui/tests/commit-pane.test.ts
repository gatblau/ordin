// @vitest-environment happy-dom
// The Commit pane (SM-CP-1 to SM-CP-9): one test per Gherkin scenario of the 2026-12-07 amendment for these
// assertions, then the buttons' rule, a folder's tick box, the empty list, the refresh keeping ticks, the
// shortcut, Changes waiting's Commit… and the diff's tab title.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import CodeTreeGroup from '../src/lib/shell/CodeTreeGroup.svelte';
import { gitStateChanged } from '../src/lib/shell/code-tree.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import { openScreen } from '../src/lib/shell/open-item';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import type { SourceLink } from '../src/lib/service-api/types.gen';
import ChangesWaiting from '../src/lib/views/engineering/ChangesWaiting.svelte';
import CommitPane from '../src/lib/views/engineering/CommitPane.svelte';
import FileDiff from '../src/lib/views/engineering/FileDiff.svelte';
import { closeCommitPane, commitPane, commitShortcut, isCommitShortcut } from '../src/lib/views/engineering/commit-pane.svelte';
import { forgetProjects, rememberProject } from '../src/lib/views/engineering/projects';
import { firstRepositoryOf } from '../src/lib/views/engineering/terminal-run.svelte';
import { err, hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const drawn: Array<ReturnType<typeof mount>> = [];
afterEach(() => {
  for (const d of drawn.splice(0)) void unmount(d);
  document.body.innerHTML = '';
  firstRepositoryOf.clear();
  closeCommitPane();
  forgetProjects();
});

const WS = uid('ws');
const PLACE = uid('place');
const PROJECT = uid('project');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const repoLink = (): SourceLink =>
  ({ id: uid('link'), workspace_id: WS, kind: 'git_repository_folder', origin_location: '/code/supplier-portal', display_name: 'supplier-portal', state: 'active', added_at: '2026-12-06T10:00:00.000Z', place_id: PLACE, filed_in: '' }) as SourceLink;
const project = { id: PROJECT, display_name: 'supplier-portal', current_branch: 'main', place_id: PLACE, check_commands: [], is_git_repository: true, language_servers_in_use: [], opened_at: '2026-12-06T10:00:00Z', state: 'open' };
const THREE = [
  { path: 'a.rs', status: 'modified' },
  { path: 'b.rs', status: 'new' },
  { path: 'c.rs', status: 'modified' },
];
const pendingOn = (file: string) => [{ task: { id: uid('task'), request: 'Fix', branch: 'ordin/x', new_problems: 0, state: 'ready_for_review' }, new_problems: [], change_set: { entries: [{ id: uid('e'), file, hunk: '@@', state: 'pending' }] } }];

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

type Status = Array<{ path: string; status: string }>;
async function start(options: { status?: Status; review?: unknown[]; push?: ReturnType<typeof err> } = {}) {
  const state = { status: options.status ?? THREE };
  const { app, transport } = await appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('workspaces.links', ok([repoLink()]))
      .on('projects.for_place', ok(project))
      .on('projects.get', ok(project))
      .on('projects.review', ok(options.review ?? []))
      .on('projects.workflow_branches', ok([]))
      .on('projects.ides', ok([]))
      .on('projects.status', () => ok(state.status))
      .on('projects.commit', ok({}))
      .on('projects.push', options.push ?? ok({}))
      .on('projects.diff', ok('--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-old\n+new'));
    return t;
  });
  rememberProject(app.local.handle.id, project as never);
  app.shell.openWorkspaceTab(LOCAL, WS);
  return { app, transport, state };
}

function draw(app: Awaited<ReturnType<typeof start>>['app'], component: unknown, props: Record<string, unknown>): HTMLElement {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn.push(mount(component as never, { target, props: props as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) }));
  return target;
}

async function pane(options: Parameters<typeof start>[0] = {}) {
  const started = await start(options);
  const target = draw(started.app, CommitPane, { backend: started.app.local, workspaceId: WS, projectId: PROJECT, onclose: () => undefined });
  await flush();
  return { ...started, target };
}

const front = (app: Awaited<ReturnType<typeof start>>['app']): string | null => app.screens.front(ScreenAreaState.scope(LOCAL, WS));
const box = (root: HTMLElement, path: string): HTMLInputElement => root.querySelector<HTMLInputElement>(`[data-commit-file="${path}"] input[type=checkbox]`)!;
const count = (root: HTMLElement): string => clean(root.querySelector('[data-testid=commit-pane-count]')?.textContent);
const commitButton = (root: HTMLElement): HTMLButtonElement => root.querySelector<HTMLButtonElement>('[data-testid=commit-pane-commit]')!;
const pushButton = (root: HTMLElement): HTMLButtonElement => root.querySelector<HTMLButtonElement>('[data-testid=commit-pane-commit-push]')!;
const status = (root: HTMLElement): string => clean(root.querySelector('[data-testid=commit-pane-status]')?.textContent);
async function type(root: HTMLElement, text: string): Promise<void> {
  const area = root.querySelector<HTMLTextAreaElement>('textarea')!;
  area.value = text;
  area.dispatchEvent(new Event('input', { bubbles: true }));
  await flush();
}
async function click(el: HTMLElement): Promise<void> {
  el.click();
  await flush();
}

describe('SM-CP-2, SM-CP-5 — commit two of three files', () => {
  // Scenario: Happy path — commit two of three files (SM-CP-2, SM-CP-5)
  // spec: ordin-desktop/components/ScreensModule#SM-CP-2
  // spec: ordin-desktop/components/ScreensModule#SM-CP-5
  it('Happy path — three ticked, c.rs cleared, Commit sends the two paths and says "Committed 2 files"', async () => {
    const { target, transport } = await pane();
    expect(['a.rs', 'b.rs', 'c.rs'].map((p) => box(target, p).checked)).toEqual([true, true, true]);
    expect(count(target)).toBe('3 of 3 files');
    await click(box(target, 'c.rs'));
    expect(count(target)).toBe('2 of 3 files');
    await type(target, 'Fix rates');
    await click(commitButton(target));
    expect(transport.sentOf('projects.commit').map((s) => s.input)).toEqual([{ project_id: PROJECT, message: 'Fix rates', paths: ['a.rs', 'b.rs'], terminal: null }]);
    expect(transport.sentOf('projects.push')).toHaveLength(0);
    expect(status(target)).toBe('Committed 2 files');
    expect(target.querySelector('textarea')?.value).toBe('');
  });

  it('the heading names the repository and its branch; each file draws its Git letter, deleted struck through as D', async () => {
    const { target } = await pane({ status: [{ path: 'gone.rs', status: 'deleted' }, { path: 'a.rs', status: 'modified' }] });
    expect(clean(target.querySelector('.commit-repo')?.textContent)).toBe('supplier-portalmain');
    const mark = target.querySelector('[data-commit-file="gone.rs"] .git-mark');
    expect(mark?.textContent).toBe('D');
    expect(mark?.getAttribute('aria-label')).toBe('Deleted');
    expect(target.querySelector('[data-commit-file="gone.rs"] .commit-name')?.classList.contains('struck')).toBe(true);
    expect(target.querySelector('[data-commit-file="a.rs"] .git-mark')?.textContent).toBe('M');
  });
});

describe('SM-CP-2 — an agent\'s change still waiting', () => {
  // Scenario: Edge — an agent's change still waiting (SM-CP-2)
  it('Edge — a.rs cannot be ticked and offers Review changes, which opens Changes waiting', async () => {
    const { app, target } = await pane({ review: pendingOn('a.rs') });
    expect(box(target, 'a.rs').checked).toBe(false);
    expect(box(target, 'a.rs').disabled).toBe(true);
    expect(count(target)).toBe('2 of 3 files');
    const row = target.querySelector('[data-commit-file="a.rs"]')!;
    expect(row.querySelector('.count')).not.toBeNull();
    expect(clean(row.querySelector('.review-first')?.textContent)).toContain("An agent's change to this file is waiting for your review.");
    await click(row.querySelector<HTMLButtonElement>('.review-first button')!);
    expect(front(app)).toBe(`changes-waiting:${PROJECT}`);
  });
});

describe('SM-CP-6 — refusals', () => {
  // Scenario: Error — the push is refused (SM-CP-6)
  // spec: ordin-desktop/components/ScreensModule#SM-CP-6
  it('Error — the push refused: committed and not pushed, the refusal drawn under the buttons', async () => {
    const { target, transport } = await pane({ push: err('PROJ_PUSH_REFUSED', 'The remote refused the push.') });
    await type(target, 'Fix rates');
    await click(pushButton(target));
    expect(transport.commandsSent().filter((c) => c === 'projects.commit' || c === 'projects.push')).toEqual(['projects.commit', 'projects.push']);
    expect(transport.sentOf('projects.push')[0]?.input).toEqual({ project_id: PROJECT, terminal: null });
    expect(status(target)).toBe('Committed 3 files, not pushed');
    expect(clean(target.querySelector('.commit-form')?.textContent)).toContain('The remote refused the push.');
  });

  it('a refused commit keeps the message and sends no push', async () => {
    const { target, transport } = await start().then(async (s) => {
      s.transport.on('projects.commit', err('PROJ_PATH_NOT_CHANGED', 'That file has no change to commit.'));
      const t = draw(s.app, CommitPane, { backend: s.app.local, workspaceId: WS, projectId: PROJECT, onclose: () => undefined });
      await flush();
      return { ...s, target: t };
    });
    await type(target, 'Fix rates');
    await click(pushButton(target));
    expect(transport.sentOf('projects.push')).toHaveLength(0);
    expect(target.querySelector('textarea')?.value).toBe('Fix rates');
    expect(clean(target.querySelector('.commit-form')?.textContent)).toContain('That file has no change to commit.');
  });

  it('Commit and push says "Committed and pushed 3 files"', async () => {
    const { target } = await pane();
    await type(target, 'Fix rates');
    await click(pushButton(target));
    expect(status(target)).toBe('Committed and pushed 3 files');
  });
});

describe('SM-CP-3 — a file\'s diff', () => {
  // Scenario: Happy path — a file's diff (SM-CP-3)
  // spec: ordin-desktop/components/ScreensModule#SM-CP-3
  it('Happy path — choosing a.rs opens file-diff:<project>:a.rs, which reads projects.diff for a.rs', async () => {
    const { app, target, transport } = await pane();
    await click(target.querySelector<HTMLButtonElement>('[data-commit-file="a.rs"] .commit-file')!);
    expect(front(app)).toBe(`file-diff:${PROJECT}:a.rs`);
    // The tick box was not touched.
    expect(box(target, 'a.rs').checked).toBe(true);
    const diff = draw(app, FileDiff, { backend: app.local, workspaceId: WS, instance: `${PROJECT}:a.rs` });
    await flush();
    expect(transport.sentOf('projects.diff').map((s) => s.input)).toEqual([{ project_id: PROJECT, path: 'a.rs' }]);
    expect(diff.querySelector('.added')?.textContent).toBe('+new');
    expect(diff.querySelector('.removed')?.textContent).toBe('-old');
    const open = diff.querySelector<HTMLButtonElement>('[data-testid=file-diff-open-editor]')!;
    expect(open.getAttribute('aria-label')).toBe('Open in editor');
    await click(open);
    expect(front(app)).toBe(`code-editor:${PROJECT}:a.rs`);
  });

  it('a refused diff is drawn by ErrorLine', async () => {
    const { app, transport } = await start();
    transport.on('projects.diff', err('PROJ_NOT_FOUND', 'The project is not open.'));
    const diff = draw(app, FileDiff, { backend: app.local, workspaceId: WS, instance: `${PROJECT}:a.rs` });
    await flush();
    expect(clean(diff.textContent)).toContain('The project is not open.');
  });

  it('the diff\'s tab is titled with the file\'s name', async () => {
    const { app } = await start();
    openScreen(app, LOCAL, WS, `file-diff:${PROJECT}:src/rates/calc.rs`);
    const scope = ScreenAreaState.scope(LOCAL, WS);
    const tab = app.screens.tabs(scope).find((t) => t.key === `file-diff:${PROJECT}:src/rates/calc.rs`);
    expect(tab?.title).toBe('calc.rs');
  });
});

describe('SM-CP-2, SM-CP-4, SM-CP-7 — ticks, the message and the refresh', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-CP-4
  it('Commit and Commit and push are off with an empty message or nothing ticked', async () => {
    const { target } = await pane();
    expect(commitButton(target).disabled).toBe(true);
    expect(pushButton(target).disabled).toBe(true);
    await type(target, 'Fix rates');
    expect(commitButton(target).disabled).toBe(false);
    for (const p of ['a.rs', 'b.rs', 'c.rs']) await click(box(target, p));
    expect(commitButton(target).disabled).toBe(true);
    expect(pushButton(target).disabled).toBe(true);
    expect(clean(target.querySelector('label')?.textContent)).toBe('Commit message');
  });

  it('a folder row\'s tick box clears and ticks its files', async () => {
    const { target } = await pane({ status: [{ path: 'src/a.rs', status: 'modified' }, { path: 'src/b.rs', status: 'new' }, { path: 'top.rs', status: 'modified' }] });
    const folder = target.querySelector<HTMLInputElement>('.folder-row input')!;
    expect(folder.checked).toBe(true);
    await click(folder);
    expect([box(target, 'src/a.rs').checked, box(target, 'src/b.rs').checked, box(target, 'top.rs').checked]).toEqual([false, false, true]);
    expect(count(target)).toBe('1 of 3 files');
    await click(folder);
    expect(count(target)).toBe('3 of 3 files');
  });

  it('with no change the list is "Nothing to commit"', async () => {
    const { target } = await pane({ status: [] });
    expect(clean(target.querySelector('[data-testid=commit-pane-nothing]')?.textContent)).toBe('Nothing to commit');
    expect(target.querySelector('[data-testid=commit-pane-count]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CP-7
  it('gitStateChanged reads the list again; ticks of files still listed are kept', async () => {
    const { target, state, transport } = await pane();
    await click(box(target, 'c.rs'));
    state.status = [...THREE, { path: 'd.rs', status: 'new' }].filter((f) => f.path !== 'a.rs');
    const before = transport.sentOf('projects.status').length;
    gitStateChanged();
    await flush();
    expect(transport.sentOf('projects.status').length).toBe(before + 1);
    expect(target.querySelector('[data-commit-file="a.rs"]')).toBeNull();
    expect(box(target, 'b.rs').checked).toBe(true);
    expect(box(target, 'c.rs').checked).toBe(false);
    expect(box(target, 'd.rs').checked).toBe(true);
  });
});

describe('SM-CP-1, SM-CP-8, SM-CP-9 — where the pane opens from', () => {
  const key = (over: Partial<KeyboardEvent> = {}) => ({ key: 'k', code: 'KeyK', ctrlKey: false, metaKey: true, altKey: true, shiftKey: false, ...over });

  // spec: ordin-desktop/components/ScreensModule#SM-CP-1
  it('⌥⌘K opens the pane for the repository in front; with none it does nothing', async () => {
    const { app } = await start();
    expect(commitShortcut(app, key(), true)).toBe(false);
    expect(commitPane.target).toBeNull();
    firstRepositoryOf.set(WS, 'first');
    openScreen(app, LOCAL, WS, `code-editor:${PROJECT}:src/main.rs`);
    expect(commitShortcut(app, key({ key: '˚' }), true)).toBe(true);
    expect(commitPane.target).toEqual({ backend: LOCAL, workspaceId: WS, projectId: PROJECT });
  });

  it('only ⌥⌘K on a Mac and Alt+Ctrl+K elsewhere', () => {
    expect(isCommitShortcut(key(), true)).toBe(true);
    expect(isCommitShortcut(key({ metaKey: false, ctrlKey: true }), true)).toBe(false);
    expect(isCommitShortcut(key({ metaKey: false, ctrlKey: true }), false)).toBe(true);
    expect(isCommitShortcut(key(), false)).toBe(false);
    expect(isCommitShortcut(key({ altKey: false }), true)).toBe(false);
    expect(isCommitShortcut(key({ shiftKey: true }), true)).toBe(false);
    expect(isCommitShortcut(key({ key: 'j', code: 'KeyJ' }), true)).toBe(false);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CP-8
  it('Changes waiting has Commit… and no message box; Commit… opens the pane for its repository', async () => {
    const { app } = await start();
    const target = draw(app, ChangesWaiting, { backend: app.local, workspaceId: WS, instance: PROJECT });
    await flush();
    expect(target.querySelector('input[type=text], textarea')).toBeNull();
    expect([...target.querySelectorAll('button')].some((b) => clean(b.textContent) === 'Commit and push')).toBe(false);
    const open = target.querySelector<HTMLButtonElement>('[data-testid=changes-commit-open]')!;
    expect(clean(open.textContent)).toBe('Commit…');
    await click(open);
    expect(commitPane.target).toEqual({ backend: LOCAL, workspaceId: WS, projectId: PROJECT });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-CP-9
  it('the repository row\'s menu lists Commit… after Review changes, and it opens the pane', async () => {
    const { app } = await start();
    const target = draw(app, CodeTreeGroup, { backend: app.local, workspaceId: WS });
    await flush();
    await click(target.querySelector<HTMLButtonElement>('[data-testid=tree-code] .tree-row')!);
    const repoMore = [...target.querySelectorAll<HTMLButtonElement>('[aria-haspopup=menu]')].find((b) => clean(b.getAttribute('aria-label')).includes('supplier-portal'))!;
    await click(repoMore);
    const items = [...target.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].map((b) => clean(b.textContent));
    expect(items.indexOf('Commit…')).toBe(items.indexOf('Review changes') + 1);
    await click([...target.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === 'Commit…')!);
    expect(commitPane.target).toEqual({ backend: LOCAL, workspaceId: WS, projectId: PROJECT });
  });
});
