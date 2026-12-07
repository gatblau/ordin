<script lang="ts">
  // The code editor screen (Monaco, loaded on first use). One tab per file. The text is the file as the
  // Project Service holds it; Save writes through `projects.save_file`; the code-checking bar sits before
  // the editor in reading order (SM-SF-3).
  //
  // The editor tells its language helper about the document and shows the helper's completion and
  // problems (SM-ED-1 to SM-ED-5).
  //
  // Save, Discard edits and Open in [IDE] are icon buttons in one toolbar, also listed in words in the
  // screen's ⋯ menu; the server line sits at the toolbar's end (SM-TB-3). A helper that did not start is
  // said with its own sentence and Install or Check again (SM-ED-6).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-SF-3
  // spec: ordin-desktop/components/ScreensModule#SM-ED-1
  // spec: ordin-desktop/components/ScreensModule#SM-TB-3
  //
  // Open terminal follows Show in Code in the toolbar and is listed in the ⋯ menu (SM-TM-2). A Makefile
  // shows its targets above the text, each run in the project's terminal (SM-MK-1 to SM-MK-4).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-TM-2
  // spec: ordin-desktop/components/ScreensModule#SM-MK-1
  //
  // A file changed on disk (a coding run writing it) is read again: taken when there are no unsaved edits,
  // otherwise the edits stay and a line offers Reload and Keep mine (SM-FBR-2).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FBR-2
  import type * as Monaco from 'monaco-editor';
  import { onDestroy, onMount, untrack } from 'svelte';

  import { answers } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { ScreenProps } from '../../shell/screens';
  import ErrorLine from '../ErrorLine.svelte';
  import { appOrNull, lastSegment } from '../fixed/util';
  import CodeCheckingBar from './CodeCheckingBar.svelte';
  import EditorHelperLine from './EditorHelperLine.svelte';
  import OpenInIde from './OpenInIde.svelte';
  import { EditorHelper } from './editor-helper.svelte';
  import { OpenInIdeModel } from './open-in-ide.svelte';
  import { editorText, hubFor, type OpenEditor } from './editor-hub.svelte';
  import { LspClient, type HelperProblem } from './lsp-client.svelte';
  import { loadMonaco, languageFor } from './monaco';
  import { projectOf } from './projects';
  import MakefileTargets from './MakefileTargets.svelte';
  import { isMakefile, makeTargets } from './makefile-targets';
  import { openTerminal, runInTerminal } from './terminal-run.svelte';
  import { editedFiles, gitStateChanged, revealInCode } from '../../shell/code-tree.svelte';
  import { changedHere } from '../../shell/folders.svelte';
  import ChangedOnDiskLine from './ChangedOnDiskLine.svelte';
  import { folderOfPath, onDiskText } from './disk-change';

  let { backend, workspaceId, instance }: ScreenProps = $props();

  const handle = backend.handle;
  const hub = hubFor(handle);
  // The app context is read while the screen is set up (as the terminal reads it).
  const app = appOrNull();
  // The screen instance is `<project id>:<path>`; a project id holds no colon.
  const at = $derived((instance ?? '').indexOf(':'));
  const projectId = $derived(at < 0 ? (instance ?? '') : (instance ?? '').slice(0, at));
  const path = $derived(at < 0 ? '' : (instance ?? '').slice(at + 1));

  let host = $state<HTMLElement | null>(null);
  let error = $state<import('../../service-api/types.gen').ServiceError | null>(null);
  // SM-ED-6: the editor could not load, so a line says so instead of a blank page.
  let editorFailed = $state(false);
  let saveError = $state<import('../../service-api/types.gen').ServiceError | null>(null);
  let truncated = $state(false);
  let dirty = $state(false);
  // SM-MK-2: the editor's text as it now stands, read again on each change, for a Makefile's targets.
  let source = $state('');
  const targets = $derived(isMakefile(path) ? makeTargets(source) : []);
  let saved = '';
  let disposers: Array<() => void> = [];
  let setText: ((text: string) => void) | null = null;
  let getText: (() => string) | null = null;
  let hash: string | null = null;
  let helper = $state<LspClient | null>(null);
  let helperStream: string | null = null;
  let monacoRef: typeof Monaco | null = null;
  let modelRef: Monaco.editor.ITextModel | null = null;

  const bar = $derived(hub.bars.get(projectId));
  const editor = $derived(hub.editors.get(`${projectId}:${path}`));
  // SM-TB-3: the IDEs are read once and shared by the toolbar's button and the ⋯ menu.
  const ides = new OpenInIdeModel(handle);
  const idesOffered = $derived(answers(backend, 'projects.ides') && answers(backend, 'projects.open_in_ide'));
  let menuOpen = $state(false);
  // SM-ED-6: the answer for a helper that did not start, one per opened session.
  let fixer = $state<EditorHelper | null>(null);
  /** The helper's refusal that SM-ED-6 replaces with its own line. */
  const helperMissing = $derived(helper?.error?.code === 'PROJ_SERVER_NOT_FOUND');

  // SM-CT-6: while the text differs from the saved file, the Code tree draws the file as changed.
  // spec: ordin-desktop/components/ScreensModule#SM-CT-6
  const placeId = $derived(projectOf(handle.id, projectId)?.place_id ?? null);
  $effect(() => {
    if (placeId === null || path === '') return;
    const key = `${placeId}:${path}`;
    if (dirty) editedFiles.add(key);
    else editedFiles.delete(key);
    return () => editedFiles.delete(key);
  });

  // SM-FBR-2: the text on disk when it differs from the unsaved edits; the line is drawn while it is set.
  let onDisk = $state<string | null>(null);
  let viewRef: Monaco.editor.IStandaloneCodeEditor | null = null;
  // svelte-ignore state_referenced_locally
  let seenDisk = placeId === null ? 0 : (backend.placeChanges.get(placeId)?.rev ?? 0);
  $effect(() => {
    if (placeId === null || path === '') return;
    const change = backend.placeChanges.get(placeId);
    if (change === undefined || change.rev === seenDisk) return;
    seenDisk = change.rev;
    if (changedHere(change.folders, folderOfPath(path))) void untrack(() => readDisk(placeId));
  });

  /** Reads the file again after a change on disk (SM-FBR-2). */
  async function readDisk(place: string): Promise<void> {
    const preview = await handle.call('files.preview', { path, place_id: place });
    if (preview.kind !== 'ok') return;
    const read = editorText(preview.result);
    if (read === null || setText === null) return;
    const answer = onDiskText(read.text, saved, dirty);
    if (answer === 'same') {
      onDisk = null;
    } else if (answer === 'reload') {
      takeDisk(read.text);
    } else {
      onDisk = read.text;
    }
  }

  /** Takes the text on disk, the caret kept on its line; the hash of the last save no longer holds. */
  function takeDisk(text: string): void {
    const line = viewRef?.getPosition()?.lineNumber ?? null;
    saved = text;
    hash = null;
    setText?.(text);
    dirty = false;
    onDisk = null;
    if (line !== null && modelRef !== null) {
      const at = Math.min(line, modelRef.getLineCount());
      viewRef?.setPosition({ lineNumber: at, column: 1 });
    }
  }

  onMount(() => {
    if (idesOffered) void ides.load();
    void start();
    return () => {
      for (const d of disposers) d();
      disposers = [];
    };
  });

  onDestroy(() => {
    fixer?.close();
    // SM-ED-2: didClose goes before the session closes.
    const closing = helper;
    helper = null;
    void (async () => {
      await closing?.close();
      await hub.close(`${projectId}:${path}`);
    })();
  });

  // LSP `CompletionItemKind` 1–25 by name; Monaco's enum uses the same names.
  const LSP_KINDS = ['Text', 'Method', 'Function', 'Constructor', 'Field', 'Variable', 'Class', 'Interface', 'Module', 'Property', 'Unit', 'Value', 'Enum', 'Keyword', 'Snippet', 'Color', 'File', 'Reference', 'Folder', 'EnumMember', 'Constant', 'Struct', 'Event', 'Operator', 'TypeParameter'] as const;
  function monacoKind(monaco: typeof Monaco, kind: number | null): Monaco.languages.CompletionItemKind {
    const name = kind === null ? 'Text' : (LSP_KINDS[kind - 1] ?? 'Text');
    return monaco.languages.CompletionItemKind[name];
  }

  // SM-ED-4: severity 1 error, 2 warning, 3–4 information.
  function markers(problems: HelperProblem[]): void {
    if (monacoRef === null || modelRef === null) return;
    const severity = monacoRef.MarkerSeverity;
    monacoRef.editor.setModelMarkers(
      modelRef,
      'ordin-language-helper',
      problems.map((p) => ({
        severity: p.severity === 1 ? severity.Error : p.severity === 2 ? severity.Warning : severity.Info,
        message: p.message,
        startLineNumber: p.startLine + 1,
        startColumn: p.startCharacter + 1,
        endLineNumber: p.endLine + 1,
        endColumn: p.endCharacter + 1,
      })),
    );
  }

  /** SM-ED-1: a session with a language and no question pending tells the helper the document is open. */
  function connect(session: OpenEditor | undefined): void {
    if (session === undefined || app === null || modelRef === null) return;
    if (session.stream === helperStream) return;
    const old = helper;
    helper = null;
    helperStream = session.stream;
    void old?.close();
    if (session.language === null || session.asks) return;
    const client = new LspClient(handle, app.streams, { stream: session.stream, documentUri: session.documentUri, language: session.language }, markers);
    helper = client;
    void client.open(modelRef.getValue());
  }

  $effect(() => {
    connect(editor);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ED-6
  $effect(() => {
    const session = editor;
    if (!helperMissing || session === undefined || session.language === null) return;
    untrack(() => {
      if (fixer?.stream === session.stream) return;
      fixer?.close();
      const next = new EditorHelper(handle, session.stream, session.language ?? '', reopen);
      fixer = next;
      void next.afterStartFailure();
    });
  });

  // SM-ED-6: on `ready` after Install or Check again, the session is opened again.
  $effect(() => {
    if (fixer?.readyAfterAction) untrack(() => void reopen());
  });

  /** Closes the session and opens it again, so the Project Service starts the helper anew (SM-ED-6). */
  async function reopen(): Promise<void> {
    fixer?.close();
    fixer = null;
    const closing = helper;
    helper = null;
    helperStream = null;
    await closing?.close();
    await hub.close(`${projectId}:${path}`);
    const opened = await hub.open(projectId, path);
    if (!opened.ok) error = opened.error;
  }

  async function start(): Promise<void> {
    await hub.loadProject(projectId);
    const opened = await hub.open(projectId, path);
    if (!opened.ok) {
      error = opened.error;
      return;
    }
    let text = '';
    const placeId = projectOf(handle.id, projectId)?.place_id;
    if (placeId !== undefined) {
      const preview = await handle.call('files.preview', { path, place_id: placeId });
      if (preview.kind === 'ok') {
        const read = editorText(preview.result);
        if (read !== null) {
          text = read.text;
          truncated = read.truncated;
        }
      } else {
        error = preview.error;
      }
    }
    saved = text;
    let monaco: Awaited<ReturnType<typeof loadMonaco>>;
    try {
      // spec: ordin-desktop/components/ScreensModule#SM-ED-6
      monaco = await loadMonaco();
    } catch {
      editorFailed = true;
      return;
    }
    if (host === null) return;
    const model = monaco.editor.createModel(text, languageFor(path, monaco.languages.getLanguages()));
    const view = monaco.editor.create(host, { model, automaticLayout: true, readOnly: truncated, ariaLabel: lastSegment(path), links: false });
    viewRef = view;
    setText = (next) => model.setValue(next);
    getText = () => model.getValue();
    monacoRef = monaco;
    modelRef = model;
    source = model.getValue();
    const sub = model.onDidChangeContent(() => {
      source = model.getValue();
      dirty = model.getValue() !== saved;
      helper?.change(model.getValue());
    });
    // SM-ED-3: completion for this model comes from its helper.
    const completion = monaco.languages.registerCompletionItemProvider(model.getLanguageId(), {
      provideCompletionItems: async (asked, position) => {
        if (asked !== model || helper === null) return { suggestions: [] };
        const items = await helper.complete(position.lineNumber - 1, position.column - 1);
        const word = asked.getWordUntilPosition(position);
        const range = { startLineNumber: position.lineNumber, endLineNumber: position.lineNumber, startColumn: word.startColumn, endColumn: word.endColumn };
        return {
          suggestions: items.map((item) => ({
            label: item.label,
            kind: monacoKind(monaco, item.kind),
            insertText: item.insertText,
            range,
          })),
        };
      },
    });
    disposers.push(() => completion.dispose(), () => sub.dispose(), () => view.dispose(), () => model.dispose());
    connect(editor);
  }

  async function save(): Promise<void> {
    if (getText === null) return;
    const text = getText();
    const out = await handle.call('projects.save_file', { path, project_id: projectId, text, expected_hash: hash });
    if (out.kind === 'ok') {
      hash = out.result;
      saved = text;
      dirty = false;
      saveError = null;
      // SM-CT-3: the Code tree reads the Git state again after a save.
      gitStateChanged();
      void helper?.saved();
    } else {
      saveError = out.error;
    }
  }

  function discard(): void {
    setText?.(saved);
    dirty = false;
  }

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]:not([disabled])')?.focus();
  }

  /** The ⋯ menu's Open in [IDE] (SM-TB-3): the toolbar button's own action. */
  async function openIn(ide: import('../../service-api/types.gen').Ide): Promise<void> {
    const name = lastSegment(path);
    const notice = t('open-in-ide-opened', { name, ide: ide.name });
    if (await ides.open(ide, projectId, path, notice)) app?.shell.announce(notice);
  }

  // SM-TM-2: the terminal of the editor's project.
  function terminal(): void {
    menuOpen = false;
    if (app !== null && projectId !== '') openTerminal(app, backend.id, workspaceId, projectId);
  }

  // SM-MK-4: `make <target>` in the project's terminal, the name as written; make reads the saved file.
  // spec: ordin-desktop/components/ScreensModule#SM-MK-4
  function runTarget(target: string): void {
    if (app !== null && projectId !== '') runInTerminal(app, backend.id, workspaceId, projectId, `make ${target}\n`);
  }

  function onkeydown(event: KeyboardEvent): void {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
      event.preventDefault();
      void save();
    }
  }

</script>

<section class="code-editor" aria-labelledby="code-editor-heading">
  <h2 id="code-editor-heading" tabindex="-1" data-region-focus>{lastSegment(path)}</h2>
  <ErrorLine error={hub.projectErrors.get(projectId) ?? null} />
  {#if bar !== undefined}
    <CodeCheckingBar
      project={hub.projectName(projectId)}
      busy={bar.busy}
      error={bar.error}
      onanswer={(allowed) => void hub.answer(projectId, allowed)}
    />
  {/if}
  <ErrorLine {error} />
  <!-- SM-TB-3: one toolbar of icon buttons, each named by its verb, with the server line at its end. -->
  <div class="editor-actions" role="toolbar" aria-label={t('tree-node-menu', { name: lastSegment(path) })}>
    <button type="button" class="icon-btn" data-testid="editor-save" aria-label={t('engineering-save')} title={t('engineering-save')} disabled={!dirty} onclick={() => void save()}><Icon name="save" size="small" /></button>
    <button type="button" class="icon-btn" data-testid="editor-discard" aria-label={t('engineering-discard-edits')} title={t('engineering-discard-edits')} disabled={!dirty} onclick={discard}><Icon name="undo" size="small" /></button>
    <!-- Open in [IDE] for this file (UX-A25, SM-CG-4), in its icon form. -->
    <!-- With several IDEs they are listed once, in the ⋯ menu; one IDE is also this button. -->
    {#if path !== '' && ides.ides.length === 1}<OpenInIde {backend} {projectId} {path} name={lastSegment(path)} model={ides} icon />{/if}
    <!-- SM-TB-2 for the editor (user request 2026-12-07): select this file's row in the Code tree. -->
    {#if placeId !== null && path !== ''}<button type="button" class="icon-btn" data-testid="editor-show-in-code" aria-label={t('code-show-in-code')} title={t('code-show-in-code')} onclick={() => revealInCode(placeId, path)}><Icon name="folder" size="small" /></button>{/if}
    <!-- spec: ordin-desktop/components/ScreensModule#SM-TM-2
    -->
    {#if projectId !== ''}<button type="button" class="icon-btn" data-testid="editor-open-terminal" aria-label={t('code-open-terminal')} title={t('code-open-terminal')} onclick={terminal}><Icon name="term" size="small" /></button>{/if}
    <span class="menu-anchor">
      <button type="button" class="icon-btn" aria-haspopup="menu" aria-expanded={menuOpen} aria-label={t('more-actions-for', { name: lastSegment(path) })} title={t('more-actions-tip')} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" size="small" /></button>
      {#if menuOpen}
        <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: lastSegment(path) })} use:focusFirst onkeydown={(e) => { if (e.key === 'Escape') { e.preventDefault(); menuOpen = false; } }}>
          <button type="button" role="menuitem" disabled={!dirty} onclick={() => { menuOpen = false; void save(); }}><Icon name="save" />{t('engineering-save')}</button>
          <button type="button" role="menuitem" disabled={!dirty} onclick={() => { menuOpen = false; discard(); }}><Icon name="undo" />{t('engineering-discard-edits')}</button>
          {#if placeId !== null && path !== ''}<button type="button" role="menuitem" onclick={() => { menuOpen = false; revealInCode(placeId, path); }}><Icon name="folder" />{t('code-show-in-code')}</button>{/if}
          {#if projectId !== ''}<button type="button" role="menuitem" onclick={terminal}><Icon name="term" />{t('code-open-terminal')}</button>{/if}
          {#if path !== '' && idesOffered}
            {#each ides.ides as ide (ide.id)}
              <button type="button" role="menuitem" onclick={() => { menuOpen = false; void openIn(ide); }}><Icon name="code" />{t('open-in-ide', { ide: ide.name })}</button>
            {/each}
          {/if}
        </div>
      {/if}
    </span>
    {#if editor !== undefined}<span class="server-line">{editor.serverLine}</span>{/if}
  </div>
  <!-- SM-TB-4, SM-ED-5: a refusal of the helper, once, under the toolbar; the text stays editable. A
       helper that did not start is said by SM-ED-6's line instead of the generic refusal. -->
  <ErrorLine error={helperMissing ? null : (helper?.error ?? null)} />
  {#if fixer !== null}<EditorHelperLine helper={fixer} />{/if}
  <ErrorLine error={saveError} onretry={() => void save()} />
  <!-- spec: ordin-desktop/components/ScreensModule#SM-MK-3
  -->
  <MakefileTargets {targets} {dirty} onrun={runTarget} />
  <!-- spec: ordin-desktop/components/ScreensModule#SM-FBR-2
  -->
  {#if onDisk !== null}
    <ChangedOnDiskLine onreload={() => { if (onDisk !== null) takeDisk(onDisk); }} onkeep={() => (onDisk = null)} />
  {/if}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  {#if editorFailed}<p class="server-line" role="alert" data-testid="editor-failed">{t('engineering-editor-failed')}</p>{/if}
  <div class="editor-host" bind:this={host} {onkeydown}></div>
  <div class="visually-hidden" aria-live="polite" role="status">{hub.announcer.text}</div>
</section>

<style>
  /* The code editor is an editing page (scene `engEdit`; V5 *Tabbed screen body*, an editing page:
     10 px 16 px): its name in Screen title, the Small buttons under it, the editor filling the rest. */
  :global(.screen-panel:has(> .code-editor)) {
    padding: var(--space-10) var(--space-md);
  }
  .code-editor {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    max-inline-size: none;
    min-block-size: 60vh;
    block-size: 100%;
  }
  h2 {
    margin: 0;
    font-size: 18px;
  }
  .editor-host {
    flex: 1;
    min-block-size: 240px;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
    overflow: hidden;
  }
  .editor-host:focus-within {
    outline: 3px solid var(--color-focus);
    outline-offset: 2px;
  }
  .server-line {
    color: var(--color-text-muted);
    font-size: 13px;
    margin: 0;
  }
  .editor-actions {
    display: flex;
    gap: var(--space-04);
    align-items: center;
  }
  /* SM-TB-3: the server line at the toolbar's end, muted. */
  .editor-actions .server-line {
    margin-inline-start: auto;
  }
  .menu-anchor {
    position: relative;
  }
  /* The toolbar sits at the screen's start, so its menu opens towards the screen, not off its edge. */
  .menu-anchor :global(.tree-menu-list) {
    inset-inline-start: 0;
    inset-inline-end: auto;
  }
  /* The editor toolbar's icon button (MarkdownEditor.svelte `.md-tool`). */
  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    inline-size: 1.75rem;
    block-size: 1.75rem;
    min-height: 0;
    padding: 0;
  }
  .icon-btn[aria-expanded='true'] {
    background: var(--color-accent-soft);
    color: var(--color-accent-ink);
  }
</style>
