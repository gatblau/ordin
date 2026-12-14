<script lang="ts">
  // `choice`: a decision Ordin made for a crew member, drawn in the conversation as a note, never in
  // *Needs you* (SM-AU-5). While it can still change, **Choose differently** offers each option not chosen and
  // **Something else…**; the answer goes to `crews.choose_differently` (SM-AU-6). When Ordin re-sends the
  // block with `can_change: false` it is drawn again in place without the control (SM-AU-8).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AU-5
  // spec: ordin-desktop/components/ScreensModule#SM-AU-6
  // spec: ordin-desktop/components/ScreensModule#SM-AU-9
  import { answers } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import type { ChangedChoice, ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../../views/ErrorLine.svelte';
  import type { KindProps } from '../types';

  let { backend, blockId, block }: KindProps<'choice'> = $props();

  const MAX_OTHER = 500;
  let menuOpen = $state(false);
  let writing = $state(false);
  let other = $state('');
  let busy = $state(false);
  /** The line added after the person chose (told, redone or closed); the control is then gone. */
  let outcome = $state<string | null>(null);
  let error = $state<ServiceError | null>(null);
  const canChange = $derived(block.can_change && outcome === null && answers(backend, 'crews.choose_differently'));
  const headingId = $derived(`choice-${blockId}`);

  async function choose(label: string, choice: ChangedChoice): Promise<void> {
    if (busy) return;
    busy = true;
    const out = await backend.handle.call('crews.choose_differently', { crew_run_id: block.crew_run_id, decision_id: block.decision_id, choice });
    busy = false;
    menuOpen = false;
    writing = false;
    if (out.kind === 'ok') {
      error = null;
      outcome = out.result.delivered === 'told' ? t('choice-told', { member: block.member_name, choice: label }) : t('choice-redone', { member: block.member_name });
    } else if (out.error.code === 'CREW_DECISION_CLOSED') {
      error = null;
      outcome = t('choice-closed');
    } else error = out.error;
  }

  // SVC-AU-CH-1: the block carries each rejected option's place, so a picked option is sent as
  // `{ kind: "option" }` and the orchestrator checks it is not the chosen one. A block stored before the
  // places has none, and the option's own label is sent as `{ kind: "other" }`.
  // spec: ordin-desktop/components/ScreensModule#SM-AU-15
  function pick(index: number, label: string): void {
    const option = block.rejected_options?.[index];
    void choose(label, option != null ? { kind: 'option', option } : { kind: 'other', text: label });
  }

  function send(event: SubmitEvent): void {
    event.preventDefault();
    const text = other.trim();
    if (text !== '') void choose(text, { kind: 'other', text });
  }
</script>

<div class="block-choice" role="note" aria-label={t('choice-note-label')} aria-describedby={headingId}>
  <p id={headingId} class="chosen">{t('choice-chosen', { chosen: block.chosen, member: block.member_name })}</p>
  <p>{t('choice-question', { question: block.question })}</p>
  {#if block.deciding_principle != null && block.deciding_principle !== ''}<p>{t('choice-because', { principle: block.deciding_principle })}</p>{/if}
  <p>{block.reason}</p>
  {#if block.rejected.length > 0}<p class="secondary">{t('choice-not-chosen', { options: block.rejected.join(', ') })}</p>{/if}
  {#if outcome !== null}<p class="outcome" role="status">{outcome}</p>{/if}
  {#if canChange}
    <div class="change">
      <button type="button" aria-haspopup="menu" aria-expanded={menuOpen} disabled={busy} onclick={() => (menuOpen = !menuOpen)}>{t('choice-change')}</button>
      {#if menuOpen}
        <div role="menu" class="choice-menu" tabindex="-1" onkeydown={(e) => { if (e.key === 'Escape') menuOpen = false; }}>
          {#each block.rejected as label, index (label)}
            <button type="button" role="menuitem" disabled={busy} onclick={() => pick(index, label)}>{label}</button>
          {/each}
          <button type="button" role="menuitem" disabled={busy} onclick={() => { writing = true; menuOpen = false; }}>{t('choice-other')}</button>
        </div>
      {/if}
      {#if writing}
        <form class="other" onsubmit={send}>
          <input type="text" aria-label={t('choice-other')} bind:value={other} maxlength={MAX_OTHER} disabled={busy} />
          <button type="submit" disabled={busy || other.trim() === ''}>{t('choice-send')}</button>
        </form>
      {/if}
    </div>
  {/if}
  <ErrorLine {error} />
</div>

<style>
  /* A note, not a card that waits: quieter than a question (SM-AU-5). */
  .block-choice {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    border-inline-start: 3px solid var(--color-line);
    padding-inline-start: var(--space-sm);
  }
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .secondary {
    color: var(--color-text-muted);
  }
  .change {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-sm);
  }
  .choice-menu {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-sm);
  }
  .other {
    display: flex;
    gap: var(--space-sm);
    flex-wrap: wrap;
  }
</style>
