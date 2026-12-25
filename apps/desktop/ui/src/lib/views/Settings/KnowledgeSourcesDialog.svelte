<script lang="ts">
  // **Knowledge sources…** of a team in Settings › Servers (TKN-BD-8): what the team's server reads, with
  // its state, who stated that everyone may read it and when. An owner adds and removes; a member sees the
  // same list without the actions. **Add** stays off until the owner ticks that everyone may read it.
  // Escape goes back from the form or the question first, then closes.
  //
  // spec: ordin-desktop/components/TeamKnowledgeServer#TKN-BD-8
  import { onMount } from 'svelte';

  import { formatTime } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import type { SourceSpec, SourceState, TeamKnowledgeSource } from '../../service-api/team-server.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { focusableIn, trapIndex } from '../../shell/focus';
  import ErrorLine from '../ErrorLine.svelte';
  import type { TeamOnServer } from '../fixed/team-servers.svelte';
  import type { Handle } from '../fixed/util';

  interface Props {
    /** The team server's own handle. */
    handle: Handle;
    team: TeamOnServer;
    onclose: () => void;
  }
  let { handle, team, onclose }: Props = $props();

  const headingId = `knowledge-sources-${Math.random().toString(36).slice(2, 10)}`;
  /** While a first read runs, the list is asked for again this often. */
  const READING_AGAIN_MS = 3_000;
  const STATE_MESSAGE: Readonly<Record<SourceState, string>> = {
    reading: 'knowledge-source-reading',
    ready: 'knowledge-source-ready',
    refused: 'knowledge-source-refused',
    unreachable: 'knowledge-source-unreachable',
  };

  let root = $state<HTMLElement | null>(null);
  let heading = $state<HTMLElement | null>(null);
  let opener: Element | null = null;

  let sources = $state.raw<TeamKnowledgeSource[] | null>(null);
  let listError = $state.raw<ServiceError | null>(null);
  let actionError = $state.raw<ServiceError | null>(null);
  let adding = $state(false);
  let removing = $state.raw<TeamKnowledgeSource | null>(null);
  let busy = $state(false);

  let kind = $state<'git' | 'confluence'>('git');
  let address = $state('');
  let part = $state('');
  let credential = $state('');
  let everyone = $state(false);

  const owner = $derived(team.role === 'owner');
  const ready = $derived(!busy && everyone && address.trim() !== '' && part.trim() !== '');
  const reading = $derived(sources?.some((s) => s.state === 'reading') ?? false);

  async function load(): Promise<void> {
    const out = await handle.call('team_knowledge.sources', { team_id: team.team_id });
    if (out.kind === 'ok') {
      sources = out.result;
      listError = null;
    } else listError = out.error;
  }

  onMount(() => {
    opener = document.activeElement;
    heading?.focus();
    void load();
    return () => {
      if (opener instanceof HTMLElement) opener.focus();
    };
  });

  $effect(() => {
    if (!reading) return;
    const again = setInterval(() => void load(), READING_AGAIN_MS);
    return () => clearInterval(again);
  });

  const placeOf = (spec: SourceSpec): string => (spec.kind === 'git' ? spec.url : spec.site).replace(/^https:\/\//, '');
  const partOf = (spec: SourceSpec): string => (spec.kind === 'git' ? spec.branch : spec.kind === 'confluence' ? spec.space : spec.library);

  function back(): void {
    adding = false;
    removing = null;
    actionError = null;
    heading?.focus();
  }

  function openForm(): void {
    kind = 'git';
    address = '';
    part = '';
    credential = '';
    everyone = false;
    actionError = null;
    adding = true;
  }

  async function add(): Promise<void> {
    if (!ready) return;
    busy = true;
    const [where, inIt, signIn] = [address.trim(), part.trim(), credential.trim()];
    const out = await handle.call('team_knowledge.add_source', {
      team_id: team.team_id,
      source: kind === 'git' ? { kind, url: where, branch: inIt } : { kind, site: where, space: inIt },
      readable_by_every_member: everyone,
      ...(signIn === '' ? {} : { credential: signIn }),
    });
    busy = false;
    if (out.kind === 'error') {
      actionError = out.error;
      return;
    }
    back();
    await load();
  }

  async function remove(): Promise<void> {
    const source = removing;
    if (source === null || busy) return;
    busy = true;
    const out = await handle.call('team_knowledge.remove_source', { team_id: team.team_id, source_id: source.id });
    busy = false;
    if (out.kind === 'error') {
      actionError = out.error;
      return;
    }
    back();
    await load();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      if (busy) return;
      if (adding || removing !== null) back();
      else onclose();
    } else if (event.key === 'Tab' && root !== null) {
      const items = [heading, ...focusableIn(root)].filter((x): x is HTMLElement => x !== null);
      const next = trapIndex(items.indexOf(document.activeElement as HTMLElement), items.length, event.shiftKey);
      if (next >= 0) {
        event.preventDefault();
        items[next]?.focus();
      }
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="dialog-backdrop">
  <div bind:this={root} class="dialog knowledge-sources" role="dialog" aria-modal="true" aria-labelledby={headingId}>
    {#if removing !== null}
      <h2 id={headingId} bind:this={heading} tabindex="-1">{t('knowledge-source-remove-title', { source: placeOf(removing.spec) })}</h2>
      <p>{t('knowledge-source-remove-body')}</p>
      <ErrorLine error={actionError} onretry={() => void remove()} />
      <div class="dialog-buttons">
        <button type="button" disabled={busy} onclick={back}>{t('confirm-cancel')}</button>
        <button type="button" class="danger" disabled={busy} onclick={() => void remove()}>{t('knowledge-source-remove-verb')}</button>
      </div>
    {:else if adding}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void add();
        }}
      >
        <h2 id={headingId} bind:this={heading} tabindex="-1">{t('knowledge-source-add-title', { team: team.team })}</h2>
        <label>
          {t('knowledge-source-kind')}
          <select bind:value={kind} disabled={busy}>
            <option value="git">{t('knowledge-source-kind-git')}</option>
            <option value="confluence">{t('knowledge-source-kind-confluence')}</option>
          </select>
        </label>
        <label>
          {t(kind === 'git' ? 'knowledge-source-git-address' : 'knowledge-source-confluence-address')}
          <input type="text" bind:value={address} disabled={busy} />
        </label>
        <label>
          {t(kind === 'git' ? 'knowledge-source-git-branch' : 'knowledge-source-confluence-space')}
          <input type="text" bind:value={part} disabled={busy} />
        </label>
        <label>
          {t('knowledge-source-credential')}
          <input type="text" bind:value={credential} disabled={busy} aria-describedby="{headingId}-credential" />
        </label>
        <p id="{headingId}-credential" class="hint">{t('knowledge-source-credential-hint')}</p>
        <label class="tick">
          <input type="checkbox" bind:checked={everyone} disabled={busy} />
          {t('knowledge-source-everyone')}
        </label>
        <ErrorLine error={actionError} onretry={() => void add()} />
        <div class="dialog-buttons">
          <button type="button" disabled={busy} onclick={back}>{t('confirm-cancel')}</button>
          <button type="submit" class="go" disabled={!ready}>{t('knowledge-source-add-verb')}</button>
        </div>
      </form>
    {:else}
      <h2 id={headingId} bind:this={heading} tabindex="-1">{t('knowledge-sources-title', { team: team.team })}</h2>
      <p>{t('knowledge-sources-intro')}</p>
      <ErrorLine error={listError} onretry={() => void load()} />
      {#if sources !== null && sources.length === 0}
        <p>{t('knowledge-sources-none')}</p>
      {:else if sources !== null}
        <ul class="list-rows">
          {#each sources as source (source.id)}
            <li class="list-row">
              <span class="grow">
                <b>{placeOf(source.spec)}</b>
                <small>{partOf(source.spec)} · {t(STATE_MESSAGE[source.state], { count: source.documents })}</small>
                {#if source.left_out > 0}<small>{t('knowledge-source-left-out', { count: source.left_out })}</small>{/if}
                <small>{t('knowledge-source-stated', { person: source.stated_by, time: formatTime(source.stated_at) })}</small>
              </span>
              {#if owner}
                <button
                  type="button"
                  class="small"
                  aria-label={t('knowledge-source-remove-named', { source: placeOf(source.spec) })}
                  onclick={() => {
                    actionError = null;
                    removing = source;
                  }}>{t('knowledge-source-remove')}</button
                >
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
      <div class="dialog-buttons">
        <button type="button" onclick={onclose}>{t('card-close')}</button>
        {#if owner}<button type="button" class="go" disabled={sources === null} onclick={openForm}>{t('knowledge-source-add')}</button>{/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .knowledge-sources,
  .knowledge-sources form {
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
  }
  .knowledge-sources p {
    margin: 0;
  }
  .knowledge-sources label {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .knowledge-sources label.tick {
    flex-direction: row;
    align-items: baseline;
  }
  .knowledge-sources small {
    display: block;
  }
</style>
