<script lang="ts">
  // One button drawn as an icon alone, its verb as its name and tooltip: a list row's own control, a pane's
  // **Close**, a **Copy** beside the text it copies, or a lone **Cancel** (SM-IB-2).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-IB-2
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/sprite';

  interface Props {
    icon: IconName;
    /** The verb, in the person's language. */
    label: string;
    onclick: () => unknown;
    disabled?: boolean;
    danger?: boolean;
    /** Marks the button that closes an enlarged picture, for the focus. */
    close?: boolean;
  }
  let { icon, label, onclick, disabled = false, danger = false, close = false }: Props = $props();
</script>

<button type="button" class:danger data-close={close ? '' : undefined} {disabled} aria-label={label} title={label} onclick={() => void onclick()}><Icon name={icon} size="small" /></button>

<style>
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    inline-size: 28px;
    block-size: 28px;
    min-height: 28px;
    padding: 0;
  }
</style>
