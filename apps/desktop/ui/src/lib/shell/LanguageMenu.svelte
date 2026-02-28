<script lang="ts">
  // The Language icon button in the side rail's top row (ScreensModule.md SM-RAIL-2, amended February 2026;
  // user decision). It opens a menu of the languages Ordin offers, the one in use checked, as Settings ›
  // Language draws them (SM-LG-2): Same as this computer, then each language by its own name; choosing one
  // sends `localisation.set_locale`. A last entry, Language settings…, opens Settings at Language.
  import { tick } from 'svelte';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { BackendHandle } from '../backend/backend';
  import { languageLabel, LanguageSettingsModel } from '../views/Settings/language-model.svelte';

  interface Props {
    handle: BackendHandle;
    /** Opens Settings at its Language section. */
    onsettings: () => void;
  }
  let { handle, onsettings }: Props = $props();

  // svelte-ignore state_referenced_locally
  const model = new LanguageSettingsModel(handle);
  let open = $state(false);
  let button = $state<HTMLButtonElement | null>(null);
  let list = $state<HTMLDivElement | null>(null);

  async function toggle(): Promise<void> {
    if (open) {
      close(true);
      return;
    }
    open = true;
    await model.load();
    await tick();
    (list?.querySelector<HTMLElement>('[aria-checked="true"]') ?? list?.querySelector<HTMLElement>('[role^="menuitem"]'))?.focus();
  }

  function close(refocus: boolean): void {
    open = false;
    if (refocus) button?.focus();
  }

  async function choose(locale: string | null): Promise<void> {
    close(true);
    await model.choose(locale);
  }

  function key(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close(true);
      return;
    }
    if (event.key === 'Tab') {
      close(false);
      return;
    }
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    const items = [...(list?.querySelectorAll<HTMLElement>('[role^="menuitem"]') ?? [])];
    if (items.length === 0) return;
    event.preventDefault();
    const at = items.indexOf(document.activeElement as HTMLElement);
    items[event.key === 'ArrowDown' ? (at + 1) % items.length : (at - 1 + items.length) % items.length]?.focus();
  }
</script>

<svelte:window
  onpointerdown={(e) => {
    if (open && e.target instanceof Node && !list?.contains(e.target) && !button?.contains(e.target)) close(false);
  }}
/>

<span class="language-menu">
  <button
    bind:this={button}
    type="button"
    class="icon-btn rail-language"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-label={t('rail-language')}
    title={t('rail-language')}
    onclick={() => void toggle()}><Icon name="globe" size="small" /></button
  >
  {#if open}
    <div bind:this={list} role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('rail-language')} onkeydown={key}>
      <button type="button" role="menuitemradio" tabindex="-1" aria-checked={model.following} onclick={() => void choose(null)}>{t('language-follow-computer')}</button>
      {#each model.choices as choice (choice.locale)}
        <button type="button" role="menuitemradio" tabindex="-1" lang={choice.locale} aria-checked={!model.following && model.active === choice.locale} onclick={() => void choose(choice.locale)}
          >{languageLabel(choice)}</button
        >
      {/each}
      <span class="menu-sep" role="separator"></span>
      <button
        type="button"
        role="menuitem"
        tabindex="-1"
        onclick={() => {
          close(false);
          onsettings();
        }}>{t('rail-language-settings')}</button
      >
    </div>
  {/if}
</span>

<style>
  .language-menu {
    position: relative;
    display: inline-flex;
  }
  .language-menu :global(.tree-menu-list) {
    inset-inline-start: 0;
    inset-inline-end: auto;
  }
  .language-menu [aria-checked='true'] {
    background: var(--color-accent-soft);
    color: var(--color-accent-ink);
  }
  .menu-sep {
    block-size: 1px;
    margin-block: var(--space-04);
    background: var(--color-line-strong);
  }
</style>
