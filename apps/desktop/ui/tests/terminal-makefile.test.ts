// @vitest-environment happy-dom
// A terminal within reach (SM-TM-1 to SM-TM-3) and a Makefile's targets (SM-MK-1 to SM-MK-4): one test per
// Gherkin scenario of the 2026-12-07 amendment for these assertions, the repository row's button, and the
// target rule's table.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

import CodeTreeGroup from '../src/lib/shell/CodeTreeGroup.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import { openScreen } from '../src/lib/shell/open-item';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import type { SourceLink } from '../src/lib/service-api/types.gen';
import CodeEditor from '../src/lib/views/engineering/CodeEditor.svelte';
import MakefileTargets from '../src/lib/views/engineering/MakefileTargets.svelte';
import Terminal from '../src/lib/views/engineering/Terminal.svelte';
import { isMakefile, makeTargets } from '../src/lib/views/engineering/makefile-targets';
import { forgetProjects, rememberProject } from '../src/lib/views/engineering/projects';
import { firstRepositoryOf, isTerminalShortcut, repositoryInFront, terminalRuns, terminalShortcut } from '../src/lib/views/engineering/terminal-run.svelte';
import { hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

// Monaco and xterm stand in as small fakes: the screens' own logic is under test, not the libraries.
const fakes = vi.hoisted(() => {
  class FakeModel {
    value: string;
    listeners: Array<() => void> = [];
    constructor(value: string) {
      this.value = value;
    }
    getValue(): string {
      return this.value;
    }
    setValue(next: string): void {
      this.value = next;
      for (const l of this.listeners) l();
    }
    onDidChangeContent(l: () => void) {
      this.listeners.push(l);
      return { dispose: () => undefined };
    }
    getLanguageId(): string {
      return 'plaintext';
    }
    dispose(): void {}
  }
  const models: FakeModel[] = [];
  const monaco = {
    editor: {
      createModel: (text: string) => {
        const m = new FakeModel(text);
        models.push(m);
        return m;
      },
      create: () => ({ dispose: () => undefined }),
      setModelMarkers: () => undefined,
    },
    languages: { getLanguages: () => [], registerCompletionItemProvider: () => ({ dispose: () => undefined }), CompletionItemKind: {} },
    MarkerSeverity: {},
  };
  class FakeTerm {
    cols = 80;
    rows = 24;
    options: Record<string, unknown> = {};
    resized: Array<(size: { cols: number; rows: number }) => void> = [];
    open(): void {}
    write(): void {}
    loadAddon(addon: { term: FakeTerm | null }): void {
      addon.term = this;
    }
    onData() {
      return { dispose: () => undefined };
    }
    onResize(l: (size: { cols: number; rows: number }) => void) {
      this.resized.push(l);
      return { dispose: () => undefined };
    }
    dispose(): void {}
  }
  // The fit add-on's stand-in: each fit grows the terminal by ten columns and five rows, as a larger box would.
  const fits = { count: 0 };
  class FakeFit {
    term: FakeTerm | null = null;
    fit(): void {
      fits.count += 1;
      const t = this.term;
      if (t === null) return;
      t.cols += 10;
      t.rows += 5;
      for (const l of t.resized) l({ cols: t.cols, rows: t.rows });
    }
  }
  return { models, monaco, FakeTerm, FakeFit, fits };
});
vi.mock('../src/lib/views/engineering/monaco', () => ({ loadMonaco: async () => fakes.monaco, languageFor: () => 'plaintext' }));
vi.mock('../src/lib/views/engineering/xterm', () => ({ loadXterm: async () => ({ Terminal: fakes.FakeTerm, FitAddon: fakes.FakeFit }) }));

beforeAll(loadWindowCatalogue);

const drawn: Array<ReturnType<typeof mount>> = [];
afterEach(() => {
  for (const d of drawn.splice(0)) void unmount(d);
  document.body.innerHTML = '';
  fakes.models.length = 0;
  terminalRuns.clear();
  firstRepositoryOf.clear();
  forgetProjects();
});

const WS = uid('ws');
const PLACE = uid('place');
const PROJECT = uid('project');
const TERMINAL = uid('term');
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const repoLink = (): SourceLink =>
  ({ id: uid('link'), workspace_id: WS, kind: 'git_repository_folder', origin_location: '/code/supplier-portal', display_name: 'supplier-portal', state: 'active', added_at: '2026-12-06T10:00:00.000Z', place_id: PLACE, filed_in: '' }) as SourceLink;
const project = { id: PROJECT, display_name: 'supplier-portal', current_branch: 'main', place_id: PLACE, check_commands: [], is_git_repository: true, language_servers_in_use: [], opened_at: '2026-12-06T10:00:00Z', state: 'open' };
const MAKEFILE = ['.PHONY: build test', 'build:', '\tcargo build', 'test: build', 'VERSION := 1', '%.o: %.c'].join('\n');

async function flush(): Promise<void> {
  for (let i = 0; i < 8; i++) {
    await settle();
    flushSync();
  }
}

async function start(files: Record<string, string> = {}) {
  const { app, transport } = await appWith((t) => {
    t.on('service.hello', ok(hello(LOCAL, [...R1_GROUPS])))
      .on('workspaces.links', ok([repoLink()]))
      .on('projects.for_place', ok(project))
      .on('projects.get', ok(project))
      .on('projects.review', ok([]))
      .on('projects.ides', ok([]))
      .on('projects.status', ok([]))
      .on('projects.editor_open', ok({ asks_to_start_servers: false, language: null, server_line: '', stream: uid('editor') }))
      .on('projects.editor_close', ok({}))
      .on('files.preview', (input) => ok({ kind: 'text', markdown: false, text: files[(input as { path: string }).path] ?? '', truncated: false }))
      .on('projects.terminal_open', ok(TERMINAL))
      .on('projects.terminal_input', ok({}))
      .on('projects.terminal_resize', ok({}))
      .on('projects.terminal_close', ok({}));
    return t;
  });
  rememberProject(app.local.handle.id, project as never);
  app.shell.openWorkspaceTab(LOCAL, WS);
  return { app, transport };
}

function draw(app: Awaited<ReturnType<typeof start>>['app'], component: unknown, props: Record<string, unknown>): HTMLElement {
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn.push(mount(component as never, { target, props: props as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) }));
  return target;
}

const front = (app: Awaited<ReturnType<typeof start>>['app']): string | null => app.screens.front(ScreenAreaState.scope(LOCAL, WS));
/** The Run button whose accessible name is "Run <target>" (Fluent isolates the placeable). */
const runButton = (root: Element | null | undefined, target: string): HTMLButtonElement | null =>
  [...(root?.querySelectorAll<HTMLButtonElement>('.make-run') ?? [])].find((b) => clean(b.getAttribute('aria-label')) === `Run ${target}`) ?? null;
const key = (over: Partial<KeyboardEvent> = {}) => ({ key: '`', code: 'Backquote', ctrlKey: true, metaKey: false, altKey: false, shiftKey: false, ...over });

describe('SM-TM-1 — Open terminal on a repository row', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-TM-1
  it('Happy path — the row draws Open terminal beside its ⋯, named with a tooltip, and it opens the terminal', async () => {
    const { app } = await start();
    const target = draw(app, CodeTreeGroup, { backend: app.local, workspaceId: WS });
    await flush();
    (target.querySelector('[data-testid=tree-code] .tree-row') as HTMLButtonElement).click();
    await flush();
    const button = target.querySelector<HTMLButtonElement>('[data-testid=row-open-terminal]');
    expect(button).not.toBeNull();
    expect(button?.getAttribute('aria-label')).toBe('Open terminal');
    expect(button?.getAttribute('title')).toBe('Open terminal');
    // In the row's actions, before its ⋯.
    expect(button?.parentElement?.classList.contains('tree-actions')).toBe(true);
    expect(button?.nextElementSibling?.getAttribute('aria-haspopup')).toBe('menu');
    button?.click();
    await flush();
    expect(front(app)).toBe(`terminal:${PROJECT}`);
    // The Code group's first repository is what Ctrl+` falls back to.
    expect(firstRepositoryOf.get(WS)).toBe(PROJECT);
  });
});

describe('SM-TM-2, SM-TM-3 — the terminal from the editor and the shortcut', () => {
  // Scenario: Happy path — the terminal from the editor and the shortcut (SM-TM-2, SM-TM-3)
  // spec: ordin-desktop/components/ScreensModule#SM-TM-2
  // spec: ordin-desktop/components/ScreensModule#SM-TM-3
  it('Happy path — Open terminal in the editor opens terminal:<project>; Ctrl+` brings it to the front', async () => {
    const { app } = await start({ 'main.go': 'package main\n' });
    const editorKey = `code-editor:${PROJECT}:main.go`;
    openScreen(app, LOCAL, WS, editorKey);
    const target = draw(app, CodeEditor, { backend: app.local, workspaceId: WS, instance: `${PROJECT}:main.go` });
    await flush();
    const button = target.querySelector<HTMLButtonElement>('[data-testid=editor-open-terminal]');
    expect(button?.getAttribute('title')).toBe('Open terminal');
    // After Show in Code in the toolbar.
    expect(button?.previousElementSibling?.getAttribute('data-testid')).toBe('editor-show-in-code');
    button?.click();
    await flush();
    expect(front(app)).toBe(`terminal:${PROJECT}`);
    // Back to the editor, then Ctrl+`.
    openScreen(app, LOCAL, WS, editorKey);
    expect(front(app)).toBe(editorKey);
    expect(terminalShortcut(app, key())).toBe(true);
    expect(front(app)).toBe(`terminal:${PROJECT}`);
  });

  it('the ⋯ menu lists Open terminal in words', async () => {
    const { app } = await start({ 'main.go': '' });
    const target = draw(app, CodeEditor, { backend: app.local, workspaceId: WS, instance: `${PROJECT}:main.go` });
    await flush();
    (target.querySelector('[aria-haspopup=menu]') as HTMLButtonElement).click();
    await flush();
    const item = [...target.querySelectorAll<HTMLButtonElement>('[role=menuitem]')].find((b) => clean(b.textContent) === 'Open terminal');
    expect(item).toBeDefined();
    item?.click();
    await flush();
    expect(front(app)).toBe(`terminal:${PROJECT}`);
  });

  it('Ctrl+` with no screen of a repository in front opens the first repository under Code; with none it does nothing', async () => {
    const { app } = await start();
    expect(terminalShortcut(app, key())).toBe(false);
    expect(front(app)).toBeNull();
    firstRepositoryOf.set(WS, PROJECT);
    expect(terminalShortcut(app, key())).toBe(true);
    expect(front(app)).toBe(`terminal:${PROJECT}`);
  });

  it('only Ctrl+` is the shortcut, on every system', () => {
    expect(isTerminalShortcut(key())).toBe(true);
    expect(isTerminalShortcut(key({ key: 'Dead', code: 'Backquote' }))).toBe(true);
    expect(isTerminalShortcut(key({ ctrlKey: false, metaKey: true }))).toBe(false);
    expect(isTerminalShortcut(key({ altKey: true }))).toBe(false);
    expect(isTerminalShortcut(key({ shiftKey: true }))).toBe(false);
    expect(isTerminalShortcut(key({ key: 'k', code: 'KeyK' }))).toBe(false);
  });

  it('the repository in front is read from the screen in front', () => {
    firstRepositoryOf.set(WS, 'first');
    expect(repositoryInFront(`code-editor:${PROJECT}:src/main.go`, WS)).toBe(PROJECT);
    expect(repositoryInFront(`changes-waiting:${PROJECT}`, WS)).toBe(PROJECT);
    expect(repositoryInFront(`terminal:${PROJECT}`, WS)).toBe(PROJECT);
    expect(repositoryInFront(`project-settings:${PROJECT}`, WS)).toBe(PROJECT);
    expect(repositoryInFront('settings', WS)).toBe('first');
    expect(repositoryInFront(null, WS)).toBe('first');
    expect(repositoryInFront(null, null)).toBeNull();
  });
});

describe('SM-MK-1, SM-MK-2 — which files and their targets', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MK-1
  it.each([
    ['Makefile', true],
    ['makefile', true],
    ['GNUmakefile', true],
    ['build/rules.mk', true],
    ['MAKEFILE', false],
    ['Makefile.bak', false],
    ['.mk', false],
    ['src/main.go', false],
  ])('%s is a Makefile: %s', (path, expected) => {
    expect(isMakefile(path)).toBe(expected);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MK-2
  it.each([
    ['.PHONY and .DEFAULT_GOAL are left out', '.PHONY: build\n.DEFAULT_GOAL := build\nbuild:', ['build']],
    [':= and ::= assignments are left out', 'A := 1\nB ::= 2\nall: A', ['all']],
    ['pattern rules are left out', '%.o: %.c\nlib%.a: x', []],
    ['variables are left out', '$(BIN): main.c\n${OUT}: x\nreal: $(BIN)', ['real']],
    ['tab recipe lines are left out', 'build:\n\techo a: b\n\tx := y', ['build']],
    ['comments are left out', '# fake: target\nreal: # trailing: comment', ['real']],
    ['several names on one line', 'one two  three: deps', ['one', 'two', 'three']],
    ['duplicates once, in file order', 'b: \na: \nb: c\na b:', ['b', 'a']],
    ['an assignment holding a colon is not a rule', 'URL = http://example.org\nall:', ['all']],
    ['a double-colon rule is a rule', 'clean:: \n', ['clean']],
    ['Windows line ends', 'build:\r\ntest: build\r\n', ['build', 'test']],
    ['no colon, no target', 'include common.mk\n', []],
  ])('%s', (_name, text, expected) => {
    expect(makeTargets(text)).toEqual(expected);
  });
});

describe('SM-MK-3 — the list', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MK-3
  async function list(targets: string[], dirty = false): Promise<HTMLElement> {
    const { app } = await start();
    const target = draw(app, MakefileTargets, { targets, dirty, onrun: () => undefined });
    await flush();
    return target;
  }

  it('draws nothing with no target', async () => {
    expect((await list([])).querySelector('[data-testid=makefile-targets]')).toBeNull();
  });

  it('is unfolded with 1 to 12 targets and folded with more; Run is named after its target', async () => {
    const twelve = Array.from({ length: 12 }, (_, i) => `t${i}`);
    const open = await list(twelve);
    const heading = open.querySelector<HTMLButtonElement>('[aria-expanded]');
    expect(heading?.getAttribute('aria-expanded')).toBe('true');
    expect(clean(heading?.textContent)).toBe('Targets');
    const run = runButton(open, 't0');
    expect(clean(run?.textContent)).toBe('Run');
    const folded = await list([...twelve, 't12']);
    expect(folded.querySelector('[aria-expanded]')?.getAttribute('aria-expanded')).toBe('false');
    expect(runButton(folded, 't0')).toBeNull();
    // The person unfolds it.
    folded.querySelector<HTMLButtonElement>('[aria-expanded]')?.click();
    await flush();
    expect(runButton(folded, 't12')).not.toBeNull();
  });
});

describe('SM-MK-2, SM-MK-4 — a Makefile\'s targets and Run', () => {
  // Scenario: Happy path — a Makefile's targets (SM-MK-2, SM-MK-4)
  // spec: ordin-desktop/components/ScreensModule#SM-MK-4
  it('Happy path — the Targets list shows build and test; Run on test opens the terminal, which receives "make test\\n"', async () => {
    const { app, transport } = await start({ Makefile: MAKEFILE });
    const target = draw(app, CodeEditor, { backend: app.local, workspaceId: WS, instance: `${PROJECT}:Makefile` });
    await flush();
    const list = target.querySelector('[data-testid=makefile-targets]');
    expect([...(list?.querySelectorAll('code') ?? [])].map((c) => c.textContent)).toEqual(['build', 'test']);
    (runButton(list, 'test') as HTMLButtonElement).click();
    await flush();
    expect(front(app)).toBe(`terminal:${PROJECT}`);
    // The terminal screen opens its stream, then sends the line.
    draw(app, Terminal, { backend: app.local, workspaceId: WS, instance: PROJECT });
    await flush();
    expect(transport.sentOf('projects.terminal_open')).toHaveLength(1);
    const sent = transport.sentOf('projects.terminal_input').map((s) => s.input as { terminal: string; bytes: number[] });
    expect(sent).toEqual([{ terminal: TERMINAL, bytes: [...new TextEncoder().encode('make test\n')] }]);
    expect(terminalRuns.size).toBe(0);
  });

  it('with the terminal already open, Run sends at once', async () => {
    const { app, transport } = await start({ Makefile: MAKEFILE });
    draw(app, Terminal, { backend: app.local, workspaceId: WS, instance: PROJECT });
    const target = draw(app, CodeEditor, { backend: app.local, workspaceId: WS, instance: `${PROJECT}:Makefile` });
    await flush();
    (runButton(target, 'build') as HTMLButtonElement).click();
    await flush();
    const sent = transport.sentOf('projects.terminal_input').map((s) => (s.input as { bytes: number[] }).bytes);
    expect(sent).toEqual([[...new TextEncoder().encode('make build\n')]]);
  });

  it('reads the targets again as the text changes, and says the saved Makefile runs while there are unsaved edits', async () => {
    const { app } = await start({ Makefile: MAKEFILE });
    const target = draw(app, CodeEditor, { backend: app.local, workspaceId: WS, instance: `${PROJECT}:Makefile` });
    await flush();
    expect(target.querySelector('[data-testid=makefile-unsaved]')).toBeNull();
    fakes.models[0]?.setValue(`${MAKEFILE}\nlint:\n`);
    await flush();
    const names = [...target.querySelectorAll('[data-testid=makefile-targets] code')].map((c) => c.textContent);
    expect(names).toEqual(['build', 'test', 'lint']);
    expect(clean(target.querySelector('[data-testid=makefile-unsaved]')?.textContent)).toBe('Runs the saved Makefile');
  });

  it('a file that is not a Makefile has no Targets row', async () => {
    const { app } = await start({ 'main.go': 'build:\n' });
    const target = draw(app, CodeEditor, { backend: app.local, workspaceId: WS, instance: `${PROJECT}:main.go` });
    await flush();
    expect(target.querySelector('[data-testid=makefile-targets]')).toBeNull();
  });
});

describe('SM-TFIT — the terminal fills its pane and names its repository', () => {
  const observers: Array<() => void> = [];
  let width = 800;
  beforeEach(() => {
    fakes.fits.count = 0;
    width = 800;
    observers.length = 0;
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(cb: () => void) {
          observers.push(cb);
        }
        observe(): void {}
        disconnect(): void {}
      },
    );
    vi.stubGlobal('requestAnimationFrame', (cb: () => void) => {
      cb();
      return 1;
    });
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(() => width);
    vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockImplementation(() => width / 2);
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-TFIT-1
  // spec: ordin-desktop/components/ScreensModule#SM-TFIT-2
  it('Happy path — opens at the fitted size and sends terminal_resize when its box grows', async () => {
    const { app, transport } = await start({});
    draw(app, Terminal, { backend: app.local, workspaceId: WS, instance: PROJECT });
    await flush();
    expect(transport.sentOf('projects.terminal_open').map((s) => s.input)).toEqual([{ project_id: PROJECT, cols: 90, rows: 29 }]);
    for (const o of observers) o();
    await flush();
    expect(transport.sentOf('projects.terminal_resize').map((s) => s.input)).toContainEqual({ terminal: TERMINAL, cols: 100, rows: 34 });
  });

  it('Edge — a hidden terminal (a box of zero size) is not fitted', async () => {
    const { app, transport } = await start({});
    draw(app, Terminal, { backend: app.local, workspaceId: WS, instance: PROJECT });
    await flush();
    const before = fakes.fits.count;
    width = 0;
    for (const o of observers) o();
    await flush();
    expect(fakes.fits.count).toBe(before);
    expect(transport.sentOf('projects.terminal_resize')).toHaveLength(0);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-TFIT-3
  it('Happy path — the tab and the heading read "Terminal: supplier-portal"', async () => {
    const { app } = await start({});
    app.screens.open(ScreenAreaState.scope(app.local.id, WS), `terminal:${PROJECT}`);
    const target = draw(app, Terminal, { backend: app.local, workspaceId: WS, instance: PROJECT });
    await flush();
    expect(clean(target.querySelector('h2')?.textContent)).toBe('Terminal: supplier-portal');
    const tab = app.screens.tabs(ScreenAreaState.scope(app.local.id, WS)).find((t) => t.key === `terminal:${PROJECT}`);
    expect(clean(tab?.title)).toBe('Terminal: supplier-portal');
  });
});
