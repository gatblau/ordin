<script lang="ts" module>
  // Words another screen puts into the message box for the person to finish and send themselves
  // (SM-WF-7: **Add…** › *An agent step — ask Ordin*). Nothing is sent.
  let offered = $state<{ text: string } | null>(null);
  export function putInMessageBox(text: string): void {
    offered = { text };
  }

  // SM-MB-2: the longest message, in characters as the service counts them (SVC-MSG-1).
  export const MESSAGE_MAX_CHARS = 16_384;

  // SM-MB-1: the tallest the box grows, in pixels.
  const MAX_LINES = 12;
  const PANE_SHARE = 0.4;
  export function maxBoxHeight(lineHeight: number, padding: number, paneHeight: number): number {
    const byLines = lineHeight * MAX_LINES + padding;
    return paneHeight > 0 ? Math.min(byLines, Math.floor(paneHeight * PANE_SHARE)) : byLines;
  }
</script>

<script lang="ts">
  // The conversation's message box. Nothing is sent until the person presses Send (or Ctrl/⌘+Enter).
  import { t } from '../i18n/fluent';

  interface Props {
    /** Sends the text; resolves true when it was accepted (the box is then cleared). */
    onsend: (text: string) => Promise<boolean>;
    /** Why sending is off (a server that is not connected): the sentence shown, and Send disabled. */
    disabledBecause?: string;
    /** SM-AB-3: "Answer <agent>…" while an agent holds the conversation; none otherwise. */
    placeholder?: string;
    /** What is typed and not sent; the panel empties it on Clear (SM-CF-2). */
    text?: string;
  }
  let { onsend, disabledBecause, placeholder, text = $bindable('') }: Props = $props();

  let busy = $state(false);
  let box = $state<HTMLTextAreaElement | null>(null);

  $effect(() => {
    if (offered === null) return;
    text = offered.text;
    offered = null;
    box?.focus();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MB-1
  // The box grows with its text, one line at a time, up to the smaller of 12 lines and 40% of the
  // conversation pane's height; beyond that it scrolls inside. It shrinks back when emptied.
  function fit(): void {
    if (box === null) return;
    const style = getComputedStyle(box);
    const lineHeight = Number.parseFloat(style.lineHeight) || 20;
    const padding = (Number.parseFloat(style.paddingTop) || 0) + (Number.parseFloat(style.paddingBottom) || 0);
    const pane = box.closest('form')?.parentElement?.clientHeight ?? 0;
    const max = maxBoxHeight(lineHeight, padding, pane);
    box.style.height = 'auto';
    const wanted = box.scrollHeight;
    box.style.height = `${Math.min(wanted, max)}px`;
    box.style.overflowY = wanted > max ? 'auto' : 'hidden';
  }
  $effect(() => {
    void text;
    fit();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MB-2
  // Nothing typed or pasted is cut: over the limit the count is shown and Send is off.
  const length = $derived.by(() => {
    const value = text.trim();
    return value.length > MESSAGE_MAX_CHARS ? [...value].length : value.length;
  });
  const tooLong = $derived(length > MESSAGE_MAX_CHARS);

  export function focus(): void {
    box?.focus();
  }

  async function send(): Promise<void> {
    const value = text.trim();
    if (value === '' || tooLong || busy || disabledBecause !== undefined) return;
    busy = true;
    const accepted = await onsend(value);
    busy = false;
    if (accepted) text = '';
  }
</script>

<form
  class="message-box"
  onsubmit={(e) => {
    e.preventDefault();
    void send();
  }}
>
  <label class="visually-hidden" for="conversation-message-box">{t('conv-header-conversation')}</label>
  <textarea
    id="conversation-message-box"
    bind:this={box}
    bind:value={text}
    aria-invalid={tooLong ? 'true' : undefined}
    aria-describedby={tooLong ? 'conversation-message-too-long' : undefined}
    {placeholder}
    rows="1"
    onkeydown={(e) => {
      if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        void send();
      }
    }}
  ></textarea>
  {#if tooLong}<p class="message-box-note" id="conversation-message-too-long" role="status">{t('conv-message-too-long', { count: length, max: MESSAGE_MAX_CHARS })}</p>{/if}
  {#if disabledBecause !== undefined}<p class="message-box-note">{disabledBecause}</p>{/if}
  <button type="submit" data-default="true" disabled={busy || disabledBecause !== undefined || tooLong || text.trim() === ''}>{t('conv-send')}</button>
</form>

<style>
  /* The composer (cross-cutting/VisualDesign.md V5 "Composer"; scene `long`). */
  .message-box {
    display: flex;
    gap: var(--space-sm);
    align-items: flex-end;
    flex-wrap: wrap;
    border-block-start: 1px solid var(--color-line);
    background: var(--color-surface);
    padding: var(--space-10) var(--space-12) var(--space-06);
    margin-block-start: auto;
  }
  textarea {
    flex: 1;
    min-width: 0;
    resize: none;
    border-radius: var(--radius-lg);
    padding: var(--space-10) var(--space-12);
    min-height: 44px;
  }
  .message-box-note {
    flex-basis: 100%;
    font-size: 13px;
    color: var(--color-text-muted);
  }
</style>
