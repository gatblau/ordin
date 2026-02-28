<script lang="ts">
  // spec: ordin-desktop/components/ScreensModule#SM-FD-3
  // spec: ordin-desktop/components/ScreensModule#SM-FD-4
  // A run of decided approval cards as one line, "N approved · M declined", that opens to each card's decided line.
  // Whether it is open lives only in this component, so switching workspace or reopening folds it.
  import { t } from '../i18n/fluent';
  import type { BackendState } from '../store/backend-state.svelte';
  import type { FoldedCard } from './fold';

  interface Props {
    backend: BackendState;
    cards: FoldedCard[];
  }
  let { backend, cards }: Props = $props();
  let open = $state(false);
  const approved = $derived(cards.filter((c) => c.state === 'approved').length);
  const declined = $derived(cards.length - approved);
  const label = $derived(
    approved > 0 && declined > 0
      ? t('card-fold', { approved, declined })
      : approved > 0
        ? t('card-fold-approved', { approved })
        : t('card-fold-declined', { declined }),
  );
  function decidedLine(c: FoldedCard): string {
    if (c.state === 'rejected') return t('card-declined', { verb: c.card.verb });
    return t(backend.approvedForTask.has(c.card.approval_id) ? 'card-decided-for-task' : 'card-decided', { verb: c.card.verb });
  }
</script>

<div class="approval-fold">
  <button type="button" class="small fold-line" aria-expanded={open} onclick={() => (open = !open)}>{label}</button>
  {#if open}
    <ul class="fold-cards">
      {#each cards as c (c.card.approval_id)}
        <li><span class="title">{c.card.question}</span> <span class="decided">{decidedLine(c)}</span></li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .approval-fold {
    inline-size: 100%;
    max-inline-size: 780px;
    font-size: 12px;
  }
  .fold-cards {
    list-style: none;
    margin: var(--space-sm) 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .title {
    font-weight: 700;
    overflow-wrap: anywhere;
  }
</style>
