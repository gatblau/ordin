<script lang="ts">
  // A Makefile's targets above the code editor, each with Run (SM-MK-3). Unfolded with 1 to 12 targets,
  // folded with more, until the person folds or unfolds it; not drawn with none. With unsaved edits a line
  // says the run uses the saved Makefile (SM-MK-4).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-MK-3
  // spec: ordin-desktop/components/ScreensModule#SM-MK-4
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';

  interface Props {
    targets: readonly string[];
    dirty: boolean;
    onrun: (target: string) => void;
  }
  let { targets, dirty, onrun }: Props = $props();

  /** The person's own choice; `null` until they fold or unfold the row. */
  let chosen = $state<boolean | null>(null);
  const open = $derived(chosen ?? targets.length <= 12);
</script>

{#if targets.length > 0}
  <div class="make-targets" data-testid="makefile-targets">
    <button type="button" class="make-heading" aria-expanded={open} onclick={() => (chosen = !open)}><Icon name={open ? 'fold' : 'unfold'} size="small" />{t('makefile-targets')}</button>
    {#if open}
      <ul class="make-list">
        {#each targets as target (target)}
          <li><code>{target}</code><button type="button" class="make-run" aria-label={t('makefile-run-target', { target })} onclick={() => onrun(target)}>{t('makefile-run')}</button></li>
        {/each}
      </ul>
      {#if dirty}<p class="make-unsaved" data-testid="makefile-unsaved">{t('makefile-unsaved')}</p>{/if}
    {/if}
  </div>
{/if}

<style>
  .make-targets {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .make-heading {
    display: inline-flex;
    align-items: center;
    gap: var(--space-04);
    align-self: flex-start;
    border: 0;
    background: none;
    padding: 0;
    min-height: 0;
    font-weight: 600;
  }
  .make-list {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .make-list li {
    display: inline-flex;
    align-items: center;
    gap: var(--space-04);
  }
  .make-run {
    min-height: 0;
    padding: 2px 8px;
  }
  .make-unsaved {
    margin: 0;
    color: var(--color-text-muted);
    font-size: 13px;
  }
</style>
