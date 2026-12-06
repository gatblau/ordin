<script lang="ts">
  // The Text size icon button in the side rail's top row, after Language (ScreensModule.md SM-TS-1). It
  // opens a menu of every size, the one in use checked, then Default size. Choosing a size keeps the menu
  // open so the person sees the change and can choose another; Default size closes it. The button's name
  // says the size in use.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-TS-1
  import { tick } from 'svelte';
  import { formatNumber } from '../format/intl';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import { TEXT_SIZES } from '../store/view-prefs';
  import type { TextSize } from './text-size.svelte';

  let { size }: { size: TextSize } = $props();

  const mac = typeof navigator !== 'undefined' && /Mac|iP(hone|ad|od)/.test(navigator.platform);
  const mod = mac ? 'Meta' : 'Control';
  const label = $derived(t('rail-text-size', { percent: formatNumber(size.percent) }));

  let open = $state(false);
  let button = $state<HTMLButtonElement | null>(null);
  let list = $state<HTMLDivElement | null>(null);

  async function toggle(): Promise<void> {
    if (open) {
      close(true);
      return;
    }
    open = true;
    await tick();
    (list?.querySelector<HTMLElement>('[aria-checked="true"]') ?? list?.querySelector<HTMLElement>('[role^="menuitem"]'))?.focus();
  }

  function close(refocus: boolean): void {
    open = false;
    if (refocus) button?.focus();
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

<span class="text-size-menu">
  <button
    bind:this={button}
    type="button"
    class="icon-btn rail-text-size"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-label={label}
    title={label}
    onclick={() => void toggle()}><Icon name="heading" size="small" /></button
  >
  {#if open}
    <div bind:this={list} role="menu" tabindex="-1" class="tree-menu-list" aria-label={t('rail-text-size-menu')} onkeydown={key}>
      {#each TEXT_SIZES as percent (percent)}
        <button type="button" role="menuitemradio" tabindex="-1" aria-checked={size.percent === percent} onclick={() => size.set(percent)}><span class="check" aria-hidden="true">{size.percent === percent ? '✓' : ''}</span>{t('text-size-percent', { percent: formatNumber(percent) })}</button>
      {/each}
      <span class="menu-sep" role="separator"></span>
      <button
        type="button"
        role="menuitem"
        tabindex="-1"
        aria-keyshortcuts={`${mod}+0`}
        onclick={() => {
          size.reset();
          close(true);
        }}>{t('text-size-default')}</button
      >
    </div>
  {/if}
</span>

<style>
  .text-size-menu {
    position: relative;
    display: inline-flex;
  }
  .text-size-menu :global(.tree-menu-list) {
    inset-inline-start: 0;
    inset-inline-end: auto;
  }
  .text-size-menu [aria-checked='true'] {
    font-weight: 600;
  }
  .check {
    display: inline-block;
    inline-size: 1.2em;
  }
  .menu-sep {
    block-size: 1px;
    margin-block: var(--space-04);
    background: var(--color-line-strong);
  }
</style>
