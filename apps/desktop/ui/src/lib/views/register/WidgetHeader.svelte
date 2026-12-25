<script lang="ts">
  // Every register widget's header: its title, its tier and revision (SM-RG-2), and the fields that
  // choose what it shows (SM-RG-7: fields, not actions).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-7
  import type { Snippet } from 'svelte';

  import type { SharedRevision, Tier } from '../../service-api/register.gen';
  import { tierWords } from './register-model';

  let { title, tier, revision = null, id, controls }: { title: string; tier: Tier; revision?: SharedRevision | null; id: string; controls?: Snippet } = $props();
</script>

<header class="widget-header">
  <h3 {id}>{title}</h3>
  <span class="tier" data-testid="widget-tier">{tierWords(tier, revision)}</span>
  {#if controls}<div class="controls">{@render controls()}</div>{/if}
</header>

<style>
  .widget-header {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    align-items: baseline;
  }
  h3 {
    margin: 0;
  }
  .tier {
    color: var(--color-text-muted);
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    margin-left: auto;
    align-items: center;
  }
</style>
