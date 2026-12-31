<script lang="ts">
  // **Move to team server…** and **Move to repository…** of a team workspace's ⋯ menu (SM-TSV-2): where it
  // goes, what happens to the old place, and **Move**. A refusal stays in the dialog through `ErrorLine`.
  // **Cancel** is first in focus; Escape is **Cancel**, except while the move runs.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-TSV-2
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { TeamCarrierRef } from '../../service-api/team-server.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { focusableIn, trapIndex } from '../../shell/focus';
  import ErrorLine from '../ErrorLine.svelte';
  import { moveWorkspace, repositoryCarrier, teamKey, teamLine, type TeamOnServer } from './team-servers.svelte';
  import type { Handle } from './util';

  interface Props {
    handle: Handle;
    workspaceId: string;
    workspaceName: string;
    to: 'to_server' | 'to_repository';
    /** The teams of the connected team servers; the person's own are offered. */
    teams: readonly TeamOnServer[];
    onmoved: () => void;
    /** Opens Settings › Sign-ins (the `sign_in_again` action of `TEAM_SIGN_IN_NEEDED`). */
    onsignin?: () => void;
    onclose: () => void;
  }
  let { handle, workspaceId, workspaceName, to, teams, onmoved, onsignin, onclose }: Props = $props();

  const headingId = `team-ws-move-${Math.random().toString(36).slice(2, 10)}`;
  let root = $state<HTMLElement | null>(null);
  let heading = $state<HTMLElement | null>(null);
  let cancelButton = $state<HTMLElement | null>(null);
  let opener: Element | null = null;

  const owned = $derived(teams.filter((x) => x.role === 'owner'));
  // svelte-ignore state_referenced_locally
  let picked = $state(owned.length === 1 ? teamKey(owned[0] as TeamOnServer) : '');
  let address = $state('');
  let addressInvalid = $state(false);
  let error = $state.raw<ServiceError | null>(null);
  let busy = $state(false);

  const ready = $derived(!busy && (to === 'to_server' ? picked !== '' : address.trim() !== ''));

  onMount(() => {
    opener = document.activeElement;
    cancelButton?.focus();
    return () => {
      if (opener instanceof HTMLElement) opener.focus();
    };
  });

  function destination(): TeamCarrierRef | null {
    if (to === 'to_repository') return repositoryCarrier(address);
    const team = owned.find((x) => teamKey(x) === picked);
    return team === undefined ? null : { kind: 'team_server', backend: team.backend, team_id: team.team_id, server_name: team.server };
  }

  async function move(): Promise<void> {
    if (!ready) return;
    const where = destination();
    addressInvalid = to === 'to_repository' && where === null;
    if (where === null) return;
    busy = true;
    error = await moveWorkspace(handle, workspaceId, where);
    busy = false;
    if (error !== null) return;
    onclose();
    onmoved();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      if (!busy) onclose();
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
  <div bind:this={root} class="dialog" role="dialog" aria-modal="true" aria-labelledby={headingId}>
    <form
      class="team-ws-dialog"
      onsubmit={(e) => {
        e.preventDefault();
        void move();
      }}
    >
      <h2 id={headingId} bind:this={heading} tabindex="-1">{t('team-ws-move-title', { workspace: workspaceName })}</h2>
      {#if to === 'to_server'}
        <label>
          {t('team-ws-pick-team')}
          <select value={picked} disabled={busy} onchange={(e) => (picked = e.currentTarget.value)}>
            <option value=""></option>
            {#each owned as team (teamKey(team))}<option value={teamKey(team)}>{teamLine(team)}</option>{/each}
          </select>
        </label>
        <p>{t('team-ws-move-to-server-body')}</p>
      {:else}
        <label>
          {t('team-ws-open-address')}
          <input type="text" bind:value={address} disabled={busy} aria-invalid={addressInvalid} aria-describedby={addressInvalid ? `${headingId}-invalid` : undefined} />
        </label>
        {#if addressInvalid}<p id="{headingId}-invalid">{t('team-ws-open-address-invalid')}</p>{/if}
        <p>{t('team-ws-move-to-repository-body')}</p>
      {/if}
      <p role="status">{busy ? t('team-ws-moving') : ''}</p>

      <ErrorLine {error} onretry={() => void move()} {onsignin} />

      <div class="dialog-buttons">
        <button type="button" bind:this={cancelButton} disabled={busy} onclick={onclose}>{t('confirm-cancel')}</button>
        <button type="submit" class="go" disabled={!ready}>{t('team-ws-move-verb')}</button>
      </div>
    </form>
  </div>
</div>

<style>
  .team-ws-dialog {
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
  }
  .team-ws-dialog label {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .team-ws-dialog p {
    margin: 0;
  }
</style>
