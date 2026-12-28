<script lang="ts">
  // The document page (SM-NS-4; instance = `<place id>:<path>`): the name and where it lives, at a glance,
  // the page, Versions, Published as and Edit (the editor on the full pane). Icons per V8.
  // Amended January 2026 (user decision; Approved by the user January 2026): the pane shows content only.
  // Ask Ordin about this, Open in its app and Move to Bin… live in the document's ⋯ menu and right-click
  // menu in the tree (TreeFolder.svelte, SM-RL-3); the pane keeps **Open in its app** only after the last
  // page drawn of a long PDF (SM-PDF-1) and the `no_editor` question that press can raise.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-NS-4
  // spec: ordin-desktop/components/ScreensModule#SM-RL-3
  // spec: ordin-desktop/components/ScreensModule#SM-CE-1
  // spec: ordin-desktop/components/ScreensModule#SM-SB-1
  // spec: ordin-desktop/components/ScreensModule#SM-SB-2
  // spec: ordin-desktop/components/ScreensModule#SM-CG-5
  // spec: ordin-desktop/components/ScreensModule#SM-TB-1
  // spec: ordin-desktop/components/ScreensModule#SM-TB-2
  // spec: ordin-desktop/components/ScreensModule#SM-ND-3
  import { onMount, tick } from 'svelte';

  import { answers } from '../../backend/groups';
  import ConfluenceEditor from '../../editor/ConfluenceEditor.svelte';
  import ConfluencePageView from '../../editor/ConfluencePageView.svelte';
  import MarkdownEditor from '../../editor/MarkdownEditor.svelte';
  import PreviewPane from '../../blocks/PreviewPane.svelte';
  import ZoomControl, { ZOOM_DEFAULT } from '../../blocks/ZoomControl.svelte';
  import { formatDate } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import { makeKey, SCREEN_IDS, type ScreenProps } from '../../shell/screens';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import Icon from '../../icons/Icon.svelte';
  import { fileKindIcon, fileKindTint } from '../../icons/kinds';
  import type { IconName } from '../../icons/sprite';
  import type { CopyFormat } from '../../service-api/types.gen';
  import { DocumentController, originWords } from './document.svelte';
  import { closeScreen, splitDocumentInstance } from './support';
  import { appOrNull } from '../fixed/util';
  import { ENGINEERING_SCREENS } from '../engineering/register';
  import { openToEdit } from '../../shell/folders.svelte';
  import { openScreen } from '../../shell/open-item';
  import { revealInCode } from '../../shell/code-tree.svelte';

  let { backend, workspaceId, instance }: ScreenProps = $props();
  const { placeId, path } = splitDocumentInstance(instance);
  const key = makeKey(SCREEN_IDS.document, instance);
  // The app context is read while the screen is set up; Svelte's getContext answers nothing in a callback.
  const app = appOrNull();
  const c = new DocumentController(backend.handle, placeId, path, workspaceId, () => closeScreen(app, backend, workspaceId, key));

  let restoring = $state<number | null>(null);
  const canOpenInApp = $derived(answers(backend, 'craft.open'));
  const canPropose = $derived(answers(backend, 'push.send_back'));
  // V8 *Document heading*: the file kind's icon, drawn only when the name's extension names one.
  const headingIcon = $derived(fileKindIcon(c.name));
  // V8 *Chips*: a copy kept of a document draws its file kind's icon, else `page`; an exact copy is the
  // original's kind.
  const copyIcon = (format: CopyFormat): IconName => (format === 'exact_file' ? (fileKindIcon(c.name) ?? 'page') : format);

  // SM-TB-1: the zoom is drawn in the page's toolbar; the preview pane scales by it and sets it back to 100%
  // whenever another preview arrives (SM-ZM-3).
  let zoomAt = $state(ZOOM_DEFAULT);
  const zooms = $derived(c.preview !== null && (c.preview.kind === 'page' || (c.preview.kind === 'text' && c.preview.markdown)));
  const showSendBack = $derived(canPropose && c.canSendBack && !c.sendingBack);
  const repositoryProjectId = $derived(c.repositoryProjectId);
  let menuOpen = $state(false);

  function focusFirst(node: HTMLElement): void {
    node.querySelector<HTMLElement>('[role="menuitem"]:not([disabled])')?.focus();
  }

  /** SM-CG-5.2: a repository's Markdown file opens in the code editor. */
  function openInEditor(): void {
    const projectId = c.repositoryProjectId;
    if (app !== null && projectId !== null) openScreen(app, backend.id, workspaceId, makeKey(ENGINEERING_SCREENS.codeEditor, `${projectId}:${path}`));
  }

  let page = $state<HTMLElement | null>(null);
  /** Reads the document; one that was just made opens in its editor, with the focus there (SM-ND-3). */
  async function openReady(): Promise<void> {
    const made = openToEdit.delete(instance ?? '');
    await c.load();
    if (!made || !c.canEdit) return;
    c.startEdit();
    await tick();
    page?.querySelector<HTMLElement>('.editing [contenteditable="true"], .editing textarea')?.focus();
  }

  onMount(() => {
    void openReady();
    if (answers(backend, 'workspaces.links')) void c.loadPlaceName();
  });

</script>

<section class="document" aria-labelledby="document-heading" bind:this={page}>
  <!-- Amended 2026-12-07 (UX-A103): the body starts with the document's icon and name; the location, "Also in
       Code" and the last change are no longer drawn here. The last change is the name's tooltip; the location
       is the ⋯ menu's first line. -->
  <!-- spec: ordin-desktop/components/ScreensModule#SM-TB-2
  -->
  <div class="heading">
    {#if headingIcon !== null}<span class="icon-tile" data-tint={fileKindTint(headingIcon)}><Icon name={headingIcon} size="heading" /></span>{/if}
    <h2 id="document-heading" tabindex="-1" data-region-focus title={c.glance ?? undefined}>{c.name}</h2>
  </div>
  {#if c.editing}
    <!-- Amended January 2026 (user decision; Approved by the user January 2026): a clear way out of the
         editor. **Done** saves and goes back to the page; **Cancel** goes back without saving, asking
         first (ConfirmDialog) when something was changed; Escape is Cancel. -->
    <div
      class="editing"
      role="group"
      aria-label={c.name}
      onkeydown={(e) => {
        if (e.key === 'Escape' && !e.defaultPrevented) {
          e.preventDefault();
          c.cancel();
        }
      }}
    >
      {#if c.notSavedFormat}<p class="invalid" role="alert">{t('edit-not-saved-format')}</p>{/if}
      <ErrorLine error={c.saveError} onretry={() => void c.save()} />
      <!-- Amended January 2026 (user decision; Approved by the user January 2026): the what-you-see editor
           (UX guidelines, Writing); the person never sees Markdown codes. -->
      {#snippet editActions()}
          <!-- Amended December 2026 (user decision): **Done** and **Cancel** are icon buttons at the end of the
               editor toolbar, the size of its buttons, so they stay in view while the text scrolls. -->
          <button type="button" class="md-tool" data-default="true" disabled={c.saving} aria-label={t('edit-done')} title={t('edit-done')} onclick={() => void c.save()}><Icon name="check" /></button>
          <button type="button" class="md-tool" aria-label={t('edit-cancel')} title={t('edit-cancel')} onclick={() => c.cancel()}><Icon name="remove" /></button>
        {/snippet}
      {#if c.editsStorage}
        <!-- SM-CE-4: a linked Confluence page in its own format; locked parts are drawn as their words. -->
        <ConfluenceEditor bind:value={c.draft} label={c.name} minHeight="60vh" actions={editActions} pagePath={path} readFile={c.readFile} />
      {:else if c.isPlainText}
        <div class="plain-tools" role="toolbar" aria-label={c.name}>{@render editActions()}</div>
        <textarea class="plain" aria-label={c.name} spellcheck="false" bind:value={c.draft}></textarea>
      {:else}
        <MarkdownEditor bind:value={c.draft} label={c.name} minHeight="60vh" actions={editActions} />
      {/if}
    </div>
    {#if c.askingDiscard}
      <ConfirmDialog
        title={t('edit-discard-title')}
        verb={t('edit-discard-verb')}
        cancelLabel={t('edit-keep-editing')}
        onconfirm={() => c.discardChanges()}
        oncancel={() => c.keepChanging()}
      />
    {/if}
  {:else}
    <!-- One toolbar above the content: Open in editor, Edit, Send back and the zoom, as icon buttons with
         their verb as accessible name and tooltip; each is also in the ⋯ menu in words (UX-A103). -->
    <!-- spec: ordin-desktop/components/ScreensModule#SM-TB-1
    -->
    <!-- spec: ordin-desktop/components/ScreensModule#SM-TB-2
    -->
    <div class="doc-toolbar" role="toolbar" aria-label={c.name}>
      {#if repositoryProjectId !== null}<button type="button" class="md-tool" aria-label={t('code-open-in-editor')} title={t('code-open-in-editor')} onclick={openInEditor}><Icon name="code" /></button>{/if}
      {#if c.canEdit}<button type="button" class="md-tool" aria-label={t('doc-edit')} title={t('doc-edit')} onclick={() => c.startEdit()}><Icon name="edit" /></button>{/if}
      {#if showSendBack}<button type="button" class="md-tool" aria-label={t('doc-send-back')} title={t('doc-send-back')} onclick={() => c.openSendBack()}><Icon name="send" /></button>{/if}
      {#if zooms}<ZoomControl bind:zoomAt />{/if}
      {#if c.location !== null || repositoryProjectId !== null || c.canEdit || showSendBack}
        <span class="toolbar-end">
          <button type="button" class="md-tool" aria-haspopup="menu" aria-expanded={menuOpen} aria-label={t('more-actions-for', { name: c.name })} title={t('more-actions-tip')} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" /></button>
        </span>
      {/if}
      {#if menuOpen}
        <div role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('tree-node-menu', { name: c.name })} use:focusFirst onkeydown={(e) => { if (e.key === 'Escape') { e.preventDefault(); menuOpen = false; } }}>
          {#if c.location !== null}<button type="button" role="menuitem" disabled aria-disabled="true" class="doc-menu-location">{t('doc-location', { location: c.location })}</button>{/if}
          {#if repositoryProjectId !== null}<button type="button" role="menuitem" onclick={() => { menuOpen = false; openInEditor(); }}><Icon name="code" />{t('code-open-in-editor')}</button>{/if}
          {#if c.canEdit}<button type="button" role="menuitem" onclick={() => { menuOpen = false; c.startEdit(); }}><Icon name="edit" />{t('doc-edit')}</button>{/if}
          {#if showSendBack}<button type="button" role="menuitem" onclick={() => { menuOpen = false; c.openSendBack(); }}><Icon name="send" />{t('doc-send-back')}</button>{/if}
          <!-- spec: ordin-desktop/components/ScreensModule#SM-TB-2
          -->
          {#if repositoryProjectId !== null}<button type="button" role="menuitem" onclick={() => { menuOpen = false; revealInCode(placeId, path); }}><Icon name="folder" />{t('code-show-in-code')}</button>{/if}
        </div>
      {/if}
    </div>
    <!-- spec: ordin-desktop/components/ScreensModule#SM-TB-4
    -->
    <ErrorLine error={c.error} onretry={() => void c.load()} />
    {#if !c.canEdit && c.notExact}
      <p class="secondary">{t('doc-edit-not-exact')}</p>
    {/if}
    {#if c.sendingBack}
      <form
        class="bar"
        onsubmit={(event) => {
          event.preventDefault();
          void c.sendBack();
        }}
      >
        <label>{t('doc-send-back-summary')} <input type="text" maxlength="120" bind:value={c.summary} /></label>
        <button type="submit" class="go" data-default="true" disabled={!c.summaryValid || c.sendBackBusy}>{t('doc-send-back-send')}</button>
        <button type="button" onclick={() => c.cancelSendBack()}>{t('edit-cancel')}</button>
      </form>
    {/if}
    <ErrorLine error={c.sendBackError} />
    {#if c.sentBack}<p class="secondary" role="status">{t('doc-send-back-sent')}</p>{/if}
    {#if c.openState === 'no_editor'}
      <p>{t('doc-no-editor')}</p>
      <button type="button" onclick={() => void c.openUsualApp()}><Icon name="open" />{t('doc-open-usual-app')}</button>
    {/if}
    {#if c.savedNotSent}<p class="secondary" role="status">{t('doc-saved-not-sent')}</p>{/if}
    {#if c.preview?.kind === 'page' && c.confluenceDiagrams}
      <!-- SM-CE-DG-7: a page with a Mermaid or draw.io macro is read with its diagrams drawn. -->
      <ConfluencePageView source={c.preview.source} label={c.name} pagePath={path} readFile={c.readFile} {zoomAt} />
    {:else if c.preview !== null}
      <PreviewPane preview={c.preview} label={c.name} onDocumentPage zoomInToolbar bind:zoomAt onopen={canOpenInApp ? () => void c.openInApp() : undefined} />
      {#if c.truncated}<p class="secondary">{t('doc-cut')}</p>{/if}
    {/if}
    {#if c.ordered.length > 0}
      <details class="versions">
        <summary>{t('doc-versions')}</summary>
        <ul>
          {#each c.ordered as version, index (version.id)}
            <li>
              {t('doc-version-line', { version: version.version, date: formatDate(version.created_at), who: originWords(version.origin) })}
              {#if index > 0}<button type="button" onclick={() => (restoring = version.version)}>{t('doc-restore')}</button>{/if}
            </li>
          {/each}
        </ul>
      </details>
    {/if}
    {#if c.isMarkdown}
      <details class="copies">
        <summary>{t('doc-published-as', { count: c.copies.length })}</summary>
        <ul>
          {#each c.copies as copy (copy.id)}
            <li><span class="icon-tile" data-tint={fileKindTint(copyIcon(copy.format))}><Icon name={copyIcon(copy.format)} size="small" /></span>{copy.audience}{#if copy.keep_up_to_date} · {t('doc-copy-kept')}{/if}</li>
          {/each}
        </ul>
      </details>
    {/if}
  {/if}
  {#if restoring !== null}
    {@const target = c.ordered.find((v) => v.version === restoring)}
    <ConfirmDialog
      title={t('doc-restore-title', { version: restoring })}
      body={t('doc-restore-body')}
      verb={t('doc-restore')}
      destructive={false}
      onconfirm={() => {
        restoring = null;
        if (target !== undefined) void c.restore(target);
      }}
      oncancel={() => (restoring = null)}
    />
  {/if}
  <div class="live" aria-live="polite">{c.announcer.text}</div>
</section>

<style>
  .plain-tools {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-06);
  }
  .plain {
    box-sizing: border-box;
    inline-size: 100%;
    min-block-size: 60vh;
    font-family: var(--font-mono);
    white-space: pre;
    overflow: auto;
    resize: vertical;
  }
  .secondary {
    color: var(--color-text-muted);
  }
  .heading {
    display: flex;
    align-items: center;
    gap: var(--space-12);
  }
  .editing {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .doc-toolbar {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04);
    align-items: center;
  }
  /* The editor toolbar's icon button (MarkdownEditor.svelte `.md-tool`). */
  .doc-toolbar .md-tool {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    inline-size: 1.75rem;
    block-size: 1.75rem;
    min-height: 0;
    padding: 0;
  }
  .doc-toolbar .md-tool[aria-expanded='true'] {
    background: var(--color-accent-soft);
    color: var(--color-accent-ink);
  }
  .toolbar-end {
    margin-inline-start: auto;
  }
  .doc-menu-location {
    color: var(--color-text-muted);
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    align-items: center;
  }
  .invalid {
    margin: 0;
    color: var(--color-danger);
  }
  .live {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    overflow: hidden;
  }
</style>
