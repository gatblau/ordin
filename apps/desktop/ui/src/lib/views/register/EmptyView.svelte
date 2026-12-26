<script lang="ts">
  // What a register view says when it has nothing to draw: what would appear, and how to add it (SM-RG-12).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';

  let { message, how = 'register-empty-how' }: { message: string; how?: string | null } = $props();
</script>

<div class="empty" data-testid="empty-view">
  <span class="icon"><Icon name="chart" /></span>
  <p class="what">{t(message)}</p>
  {#if how !== null}<p class="how">{t(how)}</p>{/if}
</div>

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-06);
    padding: var(--space-32) var(--space-md);
    border: 1px dashed var(--color-line-strong);
    border-radius: var(--radius-md);
    text-align: center;
  }
  .icon {
    color: var(--color-accent);
  }
  p {
    margin: 0;
    max-inline-size: 60ch;
  }
  .how {
    color: var(--color-text-muted);
    font-size: 14px;
  }
</style>
