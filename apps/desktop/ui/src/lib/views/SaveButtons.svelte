<script lang="ts">
  // **Save** or **Done**, and **Cancel**, as the pair of icon buttons that ends a form or an editor
  // (SM-IB-1): the tick in the main colour, then the cross. Each keeps its verb as its name and tooltip.
  // In a form, Enter saves too. While a save runs the first is disabled and the words "Saving…" stand
  // beside the pair. The first may carry another verb (Copy, Connect, Rename), still as the tick; a form
  // that answers its own submit gives no `onsave`.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-IB-1
  // spec: ordin-desktop/components/ScreensModule#SM-IB-2
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';

  interface Props {
    /** The words of the first button, in the person's language: Save, Done, Copy, Connect. */
    verb: string;
    onsave?: () => unknown;
    /** What stands beside the pair while it runs, when it is no save; empty says nothing. */
    doing?: string;
    /** Whether **Cancel** waits too. */
    held?: boolean;
    /** Without it only the first is drawn: there is nothing to go back to. */
    oncancel?: () => void;
    /** Nothing to save, or not yet. */
    blocked?: boolean;
    /** A save the screen follows itself. */
    saving?: boolean;
    /** Whether this is the one main action of the screen or dialog. */
    main?: boolean;
    small?: boolean;
    testid?: string;
    /** The **Cancel** button, for a dialog that gives it the focus. */
    cancelButton?: HTMLElement | null;
  }
  let { verb, onsave, doing, held = false, oncancel, blocked = false, saving = false, main = true, small = false, testid, cancelButton = $bindable(null) }: Props = $props();

  let first = $state<HTMLButtonElement | null>(null);
  let running = $state(false);
  const busy = $derived(saving || running);

  async function save(): Promise<void> {
    if (busy || blocked || onsave === undefined) return;
    running = true;
    try {
      await onsave();
    } finally {
      running = false;
    }
  }
  // In a form the button submits it, so that a click and Enter are one act.
  $effect(() => {
    const form = first?.form;
    if (!form || onsave === undefined) return;
    const submit = (e: Event): void => {
      e.preventDefault();
      void save();
    };
    form.addEventListener('submit', submit);
    return () => form.removeEventListener('submit', submit);
  });
</script>

<span class="save-buttons" class:small>
  <button type="submit" bind:this={first} class:primary={!main} data-default={main ? 'true' : undefined} data-testid={testid} disabled={blocked || busy} aria-label={verb} title={verb} onclick={() => { if (!first?.form) void save(); }}><Icon name="check" /></button>
  {#if oncancel}<button type="button" bind:this={cancelButton} aria-label={t('edit-cancel')} title={t('edit-cancel')} disabled={held} onclick={oncancel}><Icon name="remove" /></button>{/if}
  <span class="saving" role="status">{busy ? (doing ?? t('edit-saving')) : ''}</span>
</span>

<style>
  .save-buttons {
    display: inline-flex;
    align-items: center;
    gap: var(--space-sm);
  }
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    inline-size: 36px;
    block-size: 36px;
    padding: 0;
  }
  .small button {
    inline-size: 28px;
    block-size: 28px;
    min-height: 28px;
  }
  .saving {
    color: var(--color-text-muted);
    font-size: 14px;
  }
  .saving:empty {
    display: none;
  }
</style>
