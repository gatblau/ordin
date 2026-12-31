<script lang="ts">
  // **Show in this workspace** (SM-FN-1, SM-FN-2): the section of ticks in a workspace's ⋯ menu. A tick
  // changes at once and the menu stays open. What is in use is ticked and says why it cannot be hidden.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FN-1
  // spec: ordin-desktop/components/ScreensModule#SM-FN-2
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import { FUNCTION_NAMES, type WorkspaceFunctions } from './workspace-functions.svelte';

  let { functions, team }: { functions: WorkspaceFunctions; team: boolean } = $props();
  const id = $props.id();
</script>

{#if functions.error !== null || (functions.views?.length ?? 0) > 0}
  <div role="group" class="functions" aria-labelledby={`${id}-heading`} data-testid="ws-functions">
    <p id={`${id}-heading`} class="heading">{t('ws-show-heading')}</p>
    {#if team}<p class="menu-note">{t('ws-show-here')}</p>{/if}
    <ErrorLine error={functions.error} onretry={() => void functions.load()} />
    {#each functions.views ?? [] as v (v.function)}
      {@const held = v.shown && v.in_use}
      <button type="button" role="menuitemcheckbox" aria-checked={v.shown} aria-disabled={held} aria-describedby={held ? `${id}-${v.function}` : undefined} data-function={v.function} onclick={() => { if (!held) void functions.set(v.function, !v.shown); }}>
        <span class="tick">{#if v.shown}<Icon name="check" />{/if}</span>{t(FUNCTION_NAMES[v.function])}
      </button>
      {#if held}<p id={`${id}-${v.function}`} class="menu-note">{t(v.function === 'minutes' ? 'ws-show-minutes-busy' : 'ws-show-connected')}</p>{/if}
      {#if v.function === 'knowledge' && !v.shown}<p class="menu-note">{t('ws-show-knowledge-hidden')}</p>{/if}
      {#if functions.refused?.function === v.function}<ErrorLine error={functions.refused.error} />{/if}
    {/each}
  </div>
{/if}

<style>
  .functions {
    display: flex;
    flex-direction: column;
    border-block: 1px solid var(--color-line);
    margin-block: var(--space-04);
    padding-block: var(--space-04);
  }
  .heading,
  .menu-note {
    margin: 0;
    padding: 2px var(--space-10);
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .menu-note {
    padding-inline-start: calc(var(--space-10) + 18px + var(--space-sm));
  }
  .tick {
    inline-size: 18px;
    display: inline-flex;
  }
  button[aria-disabled='true'] {
    cursor: default;
    color: var(--color-text-muted);
  }
</style>
