<script lang="ts">
  // The ⋯ menu of a target, a line, a pattern, a role or a table cell (SM-RG-17, SM-RG-18). It takes the
  // focus when it opens; the arrow keys move in it, and Escape closes it and gives the focus back. The part
  // it belongs to opens it from the keyboard, or by a right click, through `openMenu`.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-20
  import { tick } from 'svelte';

  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { Entry } from './planning-model';

  let { name, entries }: { name: string; entries: Entry[] } = $props();
  let open = $state(false);
  let place = $state({ left: 0, top: 0 });
  let host = $state<HTMLElement | null>(null);

  const items = (): HTMLElement[] => Array.from(host?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? []);
  const button = (): HTMLElement | null => host?.querySelector<HTMLElement>('[aria-haspopup]') ?? null;
  export async function openMenu(): Promise<void> {
    if (entries.length === 0) return;
    // Placed on the window, so that a table that scrolls does not cut it off.
    place = { left: 0, top: 0 };
    open = true;
    await tick();
    const at = button()?.getBoundingClientRect();
    const menu = host?.querySelector('[role="menu"]')?.getBoundingClientRect();
    if (at !== undefined && menu !== undefined) {
      // Measured where it was drawn first: what a fixed place counts from is not the window everywhere.
      const top = at.bottom + menu.height > window.innerHeight ? Math.max(0, at.top - menu.height) : at.bottom;
      place = { left: Math.max(0, at.right - menu.width) - menu.left, top: top - menu.top };
    }
    items()[0]?.focus({ preventScroll: true });
  }
  function close(): void {
    open = false;
    button()?.focus();
  }
  function onkeydown(e: KeyboardEvent): void {
    if (!open) return;
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const to = { ArrowDown: (at + 1) % all.length, ArrowUp: (at - 1 + all.length) % all.length, Home: 0, End: all.length - 1 }[e.key];
    if (e.key !== 'Escape' && to === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    if (to === undefined) close();
    else all[to]?.focus();
  }
  function onfocusout(e: FocusEvent): void {
    if (open && e.relatedTarget instanceof Node && !host?.contains(e.relatedTarget)) open = false;
  }
</script>

<svelte:window onscrollcapture={() => (open = false)} onresize={() => (open = false)} />

{#if entries.length > 0}
  <!-- A press must not move the focus: WebKit gives a pressed button none, but gives it to the pane around,
       which would close the menu before the click arrives and so run nothing. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <span class="menu-host" bind:this={host} {onkeydown} {onfocusout} onmousedown={(e) => e.preventDefault()}>
    <button type="button" class="icon-button" aria-label={t('more-actions-for', { name })} title={t('more-actions-for', { name })} aria-haspopup="menu" aria-expanded={open} onclick={() => (open ? close() : void openMenu())}><Icon name="more" /></button>
    {#if open}
      <span role="menu" style:left="{place.left}px" style:top="{place.top}px" aria-label={t('more-actions-for', { name })}>
        {#each entries as e (e.label)}<button type="button" role="menuitem" class:danger={e.danger} aria-disabled={e.unavailable !== undefined} onclick={() => { if (e.unavailable !== undefined) return; close(); e.run(); }}>{t(e.label)}{#if e.unavailable !== undefined}<small>{e.unavailable}</small>{/if}</button>{/each}
      </span>
    {/if}
  </span>
{/if}

<style>
  .menu-host {
    display: inline-block;
  }
  [role='menu'] {
    position: fixed;
    display: flex;
    flex-direction: column;
    background: var(--color-surface);
    border: 1px solid var(--color-line);
    z-index: 3;
  }
  [role='menu'] button {
    text-align: start;
    white-space: nowrap;
  }
  [aria-disabled='true'] {
    color: var(--color-text-muted);
    cursor: default;
  }
  small {
    display: block;
  }
</style>
