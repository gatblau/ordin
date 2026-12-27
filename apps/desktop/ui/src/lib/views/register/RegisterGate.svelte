<script lang="ts">
  // An architecture screen while the register is switched on, and the words that it is off while it is not
  // (SM-RG-47). Switching off takes the screen away with whatever was open or half typed in it, so switched on
  // again it draws as when it is first opened.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-47
  import { t } from '../../i18n/fluent';
  import { getApp } from '../../shell/context';
  import { openScreen } from '../../shell/open-item';
  import { makeKey, SCREEN_IDS, type ScreenProps } from '../../shell/screens';
  import ErrorLine from '../ErrorLine.svelte';
  import { REGISTER_VIEWS } from './register-model';
  import { registerSwitchOf } from './register-switch.svelte';
  import RegisterScreen from './RegisterScreen.svelte';

  let props: ScreenProps = $props();
  const app = getApp();
  const used = $derived(registerSwitchOf(props.backend.handle));
  $effect(() => void used.load());
</script>

{#if used.enabled === true}
  <RegisterScreen {...props} />
{:else if used.enabled === false || used.error !== null}
  <section class="screen-section" aria-labelledby="register-heading">
    <h2 id="register-heading">{t(REGISTER_VIEWS.find((v) => v.view === props.instance)?.label ?? 'register-heading')}</h2>
    {#if used.enabled === false}
      <p role="status">{t('register-off')}</p>
      <button type="button" data-default="true" onclick={() => openScreen(app, app.local.id, null, makeKey(SCREEN_IDS.settings, 'architecture-register'))}>{t('register-off-settings')}</button>
    {:else}
      <ErrorLine error={used.error} onretry={() => void used.load()} />
    {/if}
  </section>
{/if}
