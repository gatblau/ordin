<script lang="ts">
  // A screen of a function while its workspace shows it, and the words that it is not shown while it does not
  // (SM-FN-3). Hiding takes the screen away with whatever was open or half typed in it.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-FN-3
  import { t } from '../i18n/fluent';
  import type { WorkspaceFunction } from '../service-api/types.gen';
  import ErrorLine from '../views/ErrorLine.svelte';
  import type { ScreenDef, ScreenProps } from './screens';
  import { FUNCTION_NAMES, functionsOf } from './workspace-functions.svelte';

  let { screen, of, props }: { screen: ScreenDef; of: WorkspaceFunction; props: ScreenProps } = $props();
  const Screen = $derived(screen.component);
  const functions = $derived(props.workspaceId === null ? null : functionsOf(props.backend, props.workspaceId));
  const revision = $derived(props.workspaceId === null ? 0 : props.backend.workspaceRevision(props.workspaceId));
  $effect(() => functions?.follow(revision));
  const name = $derived(t(FUNCTION_NAMES[of]));
</script>

{#if functions === null || functions.shown(of)}
  <Screen {...props} />
{:else if functions.views !== null || functions.error !== null}
  <section class="screen-section" aria-labelledby="function-heading">
    <h2 id="function-heading">{name}</h2>
    {#if functions.views !== null}
      <p role="status">{t('function-not-shown', { name })}</p>
      <button type="button" data-default="true" onclick={() => void functions.set(of, true)}>{t('function-show')}</button>
      <ErrorLine error={functions.refused?.function === of ? functions.refused.error : null} />
    {:else}
      <ErrorLine error={functions.error} onretry={() => void functions.load()} />
    {/if}
  </section>
{/if}
