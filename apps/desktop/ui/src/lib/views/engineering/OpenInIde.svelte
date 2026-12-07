<script lang="ts">
  // Open in [IDE] (11 §5.11, UX-A25; amended January 2026 (user decision)): for a repository, or one file of
  // it, one action per IDE found on this computer and ticked in Settings › Code › *Open code in*. One IDE
  // is one button; two or more are items of the row's More menu. Nothing is drawn when none is ticked. It writes
  // nothing to the conversation; a short notice confirms it.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-SW-7
  import { onMount } from 'svelte';

  import { answers } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { Ide } from '../../service-api/types.gen';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { appOrNull } from '../fixed/util';
  import { OpenInIdeModel } from './open-in-ide.svelte';

  interface Props {
    backend: BackendState;
    projectId: string;
    /** A file of the repository, or `null` for the repository itself. */
    path?: string | null;
    /** What is opened, named in the notice: the repository's or the file's name. */
    name: string;
    model?: OpenInIdeModel;
    /** The icon-button form, for an editor's toolbar (SM-TB-3): the verb is the name and the tooltip. */
    icon?: boolean;
  }
  let { backend, projectId, path = null, name, model: given, icon = false }: Props = $props();
  // svelte-ignore state_referenced_locally
  const model = given ?? new OpenInIdeModel(backend.handle);
  const app = appOrNull();
  const offered = $derived(answers(backend, 'projects.ides') && answers(backend, 'projects.open_in_ide'));
  let menuOpen = $state(false);
  const menuId = `open-in-ide-${Math.random().toString(36).slice(2, 10)}`;

  onMount(() => {
    if (offered && given === undefined) void model.load();
  });

  async function open(ide: Ide): Promise<void> {
    menuOpen = false;
    const notice = t('open-in-ide-opened', { name, ide: ide.name });
    if (await model.open(ide, projectId, path, notice)) app?.shell.announce(notice);
  }
</script>

{#if offered && model.ides.length > 0}
  <span class="open-in-ide">
    {#if model.ides.length === 1}
      {@const ide = model.ides[0]}
      {#if ide !== undefined}
        {#if icon}
          <button type="button" class="icon-btn" aria-label={t('open-in-ide', { ide: ide.name })} title={t('open-in-ide', { ide: ide.name })} onclick={() => void open(ide)}><Icon name="code" size="small" /></button>
        {:else}
          <button type="button" class="small" onclick={() => void open(ide)}>{t('open-in-ide', { ide: ide.name })}</button>
        {/if}
      {/if}
    {:else}
      <button
        type="button"
        class={icon ? 'icon-btn' : 'small'}
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        aria-controls={menuId}
        aria-label={t('open-in-ide-menu')}
        title={icon ? t('open-in-ide-menu') : undefined}
        onclick={() => (menuOpen = !menuOpen)}
        onkeydown={(e) => {
          if (e.key === 'Escape') menuOpen = false;
        }}><Icon name={icon ? 'code' : 'more'} size={icon ? 'small' : undefined} /></button
      >
      {#if menuOpen}
        <ul id={menuId} class="tree-menu-list" role="menu" aria-label={t('open-in-ide-menu')}>
          {#each model.ides as ide (ide.id)}
            <li role="none">
              <button
                type="button"
                role="menuitem"
                onclick={() => void open(ide)}
                onkeydown={(e) => {
                  if (e.key === 'Escape') menuOpen = false;
                }}>{t('open-in-ide', { ide: ide.name })}</button
              >
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
    <span class="notice" role="status" aria-live="polite">{model.notice}</span>
    <ErrorLine error={model.error} />
  </span>
{/if}

<style>
  .open-in-ide {
    position: relative;
    display: inline-flex;
    flex-wrap: wrap;
    gap: var(--space-06);
    align-items: center;
  }
  /* The editor toolbar's icon button (MarkdownEditor.svelte `.md-tool`). */
  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    inline-size: 1.75rem;
    block-size: 1.75rem;
    min-height: 0;
    padding: 0;
  }
  .icon-btn[aria-expanded='true'] {
    background: var(--color-accent-soft);
    color: var(--color-accent-ink);
  }
  /* The wrapper can be as wide as its row (it holds the notice), so the list opens under the button,
     from its start, and draws as a menu, not as a bulleted list (smoke test 2026-12-07, SM-TB-5). */
  .open-in-ide :global(ul.tree-menu-list) {
    inset-inline-start: 0;
    inset-inline-end: auto;
    list-style: none;
    margin: 0;
  }
  .open-in-ide :global(ul.tree-menu-list > li) {
    display: contents;
  }
  .notice {
    font-size: 12px;
    color: var(--color-text-muted);
  }
</style>
