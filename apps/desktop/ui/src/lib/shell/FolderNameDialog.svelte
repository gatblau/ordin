<script lang="ts">
  // The dialog that names a folder (ScreensModule.md SM-FO-3 **New folder…**, SM-FO-4 **Rename…**): one field,
  // **Name**, and one main action, enabled once the field holds a non-blank name. **Cancel** sends nothing. A
  // refusal is drawn under the field with the error's en-GB sentence, and the dialog stays open.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FO-3
  // spec: ordin-desktop/components/ScreensModule#SM-FO-4
  import { onMount } from 'svelte';

  import { t } from '../i18n/fluent';
  import type { ServiceError } from '../service-api/types.gen';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { focusableIn, trapIndex } from './focus';

  interface Props {
    title: string;
    verb: string;
    /** The name the field starts with, selected (Rename). */
    initial?: string;
    /** Sends the name; the error to draw, or `null` when done (the caller then closes the dialog). */
    onsubmit: (name: string) => Promise<ServiceError | null>;
    oncancel: () => void;
  }
  let { title, verb, initial = '', onsubmit, oncancel }: Props = $props();

  // svelte-ignore state_referenced_locally
  let name = $state(initial);
  let error = $state<ServiceError | null>(null);
  let sending = $state(false);
  let root = $state<HTMLElement | null>(null);
  let field = $state<HTMLInputElement | null>(null);
  const headingId = `folder-name-${Math.random().toString(36).slice(2, 10)}`;
  const fieldId = `${headingId}-field`;

  onMount(() => {
    const opener = document.activeElement;
    field?.focus();
    field?.select();
    return () => {
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    };
  });

  async function submit(): Promise<void> {
    if (name.trim() === '' || sending) return;
    sending = true;
    try {
      error = await onsubmit(name);
    } finally {
      sending = false;
    }
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      oncancel();
    } else if (event.key === 'Tab' && root !== null) {
      const items = focusableIn(root);
      const next = trapIndex(items.indexOf(document.activeElement as HTMLElement), items.length, event.shiftKey);
      if (next >= 0) {
        event.preventDefault();
        items[next]?.focus();
      }
    }
  }
</script>

<div class="dialog-backdrop">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div bind:this={root} class="dialog" role="dialog" aria-modal="true" aria-labelledby={headingId} tabindex="-1" {onkeydown}>
    <h2 id={headingId}>{title}</h2>
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <label class="folder-name" for={fieldId}>{t('folder-name')}</label>
      <input id={fieldId} bind:this={field} bind:value={name} type="text" autocomplete="off" spellcheck="false" aria-invalid={error !== null} />
      <ErrorLine {error} />
      <div class="dialog-buttons">
        <button type="submit" class="go" data-default="true" disabled={name.trim() === '' || sending}>{verb}</button>
        <button type="button" onclick={oncancel}>{t('confirm-cancel')}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .folder-name {
    display: block;
    margin-bottom: 4px;
  }
  input {
    width: 100%;
    box-sizing: border-box;
    margin-bottom: 12px;
  }
</style>
