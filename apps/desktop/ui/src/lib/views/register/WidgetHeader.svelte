<script lang="ts">
  // Every register widget's header: its title, its tier with the date of the shared one (SM-RG-2, SM-RG-64), and the fields that
  // choose what it shows (SM-RG-7: fields, not actions). Title and tier sit on the left; the fields sit
  // on the right in one row, each with its label above it (SM-RG-12).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-7
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  // spec: ordin-desktop/components/ScreensModule#SM-RG-64
  import type { Snippet } from 'svelte';

  import type { Tier } from '../../service-api/register.gen';
  import { sharedAsOf } from './as-of';
  import { tierWords } from './register-model';

  let { title, tier, id, controls }: { title: string; tier: Tier; id: string; controls?: Snippet } = $props();
  const asOf = sharedAsOf();
</script>

<header class="widget-header">
  <div class="name">
    <h3 {id}>{title}</h3>
    <span class="tier" data-testid="widget-tier">{tierWords(tier, asOf())}</span>
  </div>
  {#if controls}<div class="controls">{@render controls()}</div>{/if}
</header>

<style>
  .widget-header {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm) var(--space-md);
    align-items: end;
    justify-content: space-between;
  }
  .name {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-sm);
    align-items: baseline;
    min-height: 36px;
    align-content: end;
  }
  h3 {
    margin: 0;
  }
  .tier {
    color: var(--color-text-muted);
    font-size: 14px;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm) var(--space-md);
    align-items: end;
  }
  .controls :global(label.field) {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .controls :global(label.field > select),
  .controls :global(label.field > input) {
    font-size: 14px;
    color: var(--color-text);
    block-size: 36px;
    max-inline-size: 18rem;
  }
  /* Drawn flat like the date fields beside them, not as the system's own list button. */
  .controls :global(label.field > select) {
    appearance: none;
    padding-inline: var(--space-sm) 1.75rem;
    border: 1px solid var(--color-border-control);
    border-radius: var(--radius-md);
    background:
      linear-gradient(45deg, transparent 50%, currentColor 50%) right 0.85rem center / 5px 5px no-repeat,
      linear-gradient(-45deg, transparent 50%, currentColor 50%) right 0.55rem center / 5px 5px no-repeat,
      var(--color-background);
  }
</style>
