<script lang="ts">
  // **Departures from principles** (SM-RG-42) on a target's page and on an initiative's card, each in one
  // sentence. With none, nothing is drawn. It only shows; what can be done is on the item's own card.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  import { t } from '../../i18n/fluent';
  import { departureWords, type PrincipleRow } from './planning-model';

  let { rows, truncated = false }: { rows: readonly PrincipleRow[]; truncated?: boolean } = $props();
</script>

{#if rows.length > 0}
  <h4>{t('register-departures')}</h4>
  {#if truncated}<p class="note">{t('register-principle-first')}</p>{/if}
  <ul data-testid="departures">{#each rows as r (`${r.principle.id}|${r.element.id}`)}<li>{departureWords(r)}</li>{/each}</ul>
{/if}

<style>
  h4,
  p,
  ul {
    margin: 0;
  }
  ul {
    padding-inline-start: var(--space-md);
  }
  .note {
    color: var(--color-text-muted);
    font-size: 13px;
  }
</style>
