<script lang="ts">
  // The row a new document's name is typed in, at the top of its folder's files (SM-ND-2). Enter, or leaving
  // the field with a name in it, makes the document and opens it ready to edit (SM-ND-3); Escape, or leaving
  // it empty, makes nothing. A refusal stands under the field, which keeps the name.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-ND-2
  // spec: ordin-desktop/components/ScreensModule#SM-ND-3
  import { onDestroy, tick } from 'svelte';

  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import { fileKindIcon, fileKindTint } from '../icons/kinds';
  import type { ServiceError } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { appOrNull } from '../views/fixed/util';
  import { namedError } from './folder-actions.svelte';
  import { asFolder, newDocument, openToEdit, parentOf, type NewDocument } from './folders.svelte';
  import { openScreen } from './open-item';
  import { makeKey, SCREEN_IDS } from './screens';

  interface Props {
    backend: BackendState;
    workspaceId: string;
    at: NewDocument;
    style?: string;
    /** Escape was pressed: the focus goes back to where the document would have been made. */
    onescape: () => void;
  }
  let { backend, workspaceId, at, style = '', onescape }: Props = $props();
  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  const mine = at;
  const { placeId, folder, name: folderName } = mine.target;

  let field = $state<HTMLInputElement | null>(null);
  let typed = $state('');
  let sending = $state(false);
  let error = $state<ServiceError | null>(null);
  /** The name that was refused; it is not sent again by leaving the field. */
  let refused: string | null = null;
  let over = false;

  const name = $derived(typed.trim());
  /** The name the document gets: without an ending (letters and digits, one a letter, after the last dot) it is Markdown. */
  // spec: ordin-desktop/components/FileService#FS-ND-2
  const whole = $derived(name === '' || /\.(?=[0-9]*[a-z])[a-z0-9]+$/i.test(name) ? name : `${name}.md`);
  const icon = $derived(fileKindIcon(whole) ?? 'page');

  /** The folder and the one it is in: a group gets its folder with its first document. */
  const touch = (): void => backend.touchPlace(placeId, [...new Set([asFolder(folder), asFolder(parentOf(folder))])]);
  function close(): void {
    over = true;
    if (newDocument.at === mine) newDocument.at = null;
    if (refused !== null) touch();
  }
  onDestroy(() => {
    over = true;
    if (newDocument.at === mine) newDocument.at = null;
  });

  async function create(): Promise<void> {
    if (sending || over) return;
    if (name === '') return close();
    const sent = name;
    sending = true;
    error = null;
    const out = await backend.handle.call('files.create_document', { workspace_id: workspaceId, place_id: placeId, folder: asFolder(folder), name: sent });
    sending = false;
    if (out.kind === 'error') {
      refused = sent;
      error = namedError(out.error, whole);
      await tick();
      if (!over) field?.focus();
      return;
    }
    const item = `${placeId}:${out.result.path}`;
    refused = null;
    close();
    touch();
    if (app === null) return;
    openToEdit.add(item);
    openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.document, item), { title: out.result.name });
  }

  function onkeydown(e: KeyboardEvent): void {
    // Enter and Escape that end a composed character are the input method's.
    if (e.isComposing) return;
    e.stopPropagation();
    if (e.key === 'Enter') {
      e.preventDefault();
      void create();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      if (sending) return;
      close();
      onescape();
    }
  }
  function onblur(): void {
    // The window lost the focus, not the field: the person has only gone to another app.
    if (over || document.activeElement === field) return;
    if (refused !== null && refused === name) close();
    else void create();
  }
  function start(node: HTMLInputElement): void {
    node.focus();
  }
</script>

<div class="new-document" {style}>
  <span class="line">
    <span class="icon-tile" data-tint={fileKindTint(icon)}><Icon name={icon} /></span>
    <input
      type="text"
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      aria-label={t('doc-new-name', { folder: folderName })}
      aria-invalid={error !== null}
      readonly={sending}
      bind:this={field}
      bind:value={typed}
      use:start
      {onkeydown}
      {onblur}
    />
  </span>
  {#if whole !== name}<p class="creates">{t('doc-new-creates', { name: whole })}</p>{/if}
  <ErrorLine {error} />
</div>

<style>
  .new-document {
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
    padding-block: 2px;
    padding-inline-end: var(--space-06);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  input {
    flex: 1;
    min-inline-size: 0;
  }
  .creates {
    margin: 0;
    color: var(--color-text-muted);
    font-size: 12px;
  }
</style>
