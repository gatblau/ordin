<script lang="ts">
  // Connect to a team… (SM-RG-1's ⋯ menu): the teams this computer belongs to on its connected team
  // servers, one to choose, and one main action, Connect.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-1
  import type { BackendHandle } from '../../backend/backend';
  import { answers } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import type { ServiceError } from '../../service-api/types.gen';
  import { getApp } from '../../shell/context';
  import ErrorLine from '../ErrorLine.svelte';
  import { outcome } from './register-model';

  interface Props {
    handle: BackendHandle;
    /** The connected team, as `register.status` names it. */
    team?: readonly [string, string] | null;
    onclose: () => void;
    onconnected: () => void;
  }
  let { handle, team = null, onclose, onconnected }: Props = $props();
  const app = getApp();

  interface Offered {
    backend: string;
    server: string;
    team_id: string;
    name: string;
  }
  let teams = $state<Offered[] | null>(null);
  let chosen = $state('');
  let error = $state<ServiceError | null>(null);
  let busy = $state(false);
  const keyOf = (backend: string, team_id: string): string => `${backend}|${team_id}`;

  async function load(): Promise<void> {
    const servers = app.stores.all().filter((s) => s.kind === 'server' && s.connection === 'connected' && answers(s, 'team.mine'));
    const lists = await Promise.all(servers.map(async (s) => ({ server: s, got: outcome(await s.handle.call('team.mine', {})) })));
    error = lists.find((l) => l.got.error !== null)?.got.error ?? null;
    teams = lists.flatMap(({ server, got }) =>
      (got.value ?? [])
        .filter((one) => one.functions.includes('register'))
        .map((one) => ({ backend: server.id, server: server.displayName, team_id: one.team_id, name: one.name })));
    chosen = team !== null ? keyOf(team[0], team[1]) : '';
  }
  $effect(() => {
    void load();
  });
  const pick = $derived(teams?.find((one) => keyOf(one.backend, one.team_id) === chosen));
  const current = $derived(team !== null ? keyOf(team[0], team[1]) : '');

  async function connect(): Promise<void> {
    if (pick === undefined) return;
    busy = true;
    const got = outcome(await handle.call('register.connect_team', { backend: pick.backend, team_id: pick.team_id }));
    busy = false;
    error = got.error;
    if (got.error === null) onconnected();
  }
</script>

<div class="dialog" role="dialog" aria-labelledby="register-connect-title">
  <h3 id="register-connect-title">{t('register-connect-title')}</h3>
  {#if teams !== null && teams.length === 0}
    <p class="hint">{t('register-connect-none')}</p>
  {:else if teams !== null}
    <fieldset>
      <legend>{t('register-connect-choose')}</legend>
      {#each teams as one (keyOf(one.backend, one.team_id))}
        <label><input type="radio" name="register-team" value={keyOf(one.backend, one.team_id)} bind:group={chosen} /> {t('register-connect-team', { team: one.name, server: one.server })}</label>
      {/each}
    </fieldset>
    {#if current !== '' && chosen !== current}<p class="hint">{t('register-connect-other')}</p>{/if}
  {/if}
  <ErrorLine {error} />
  <div class="actions">
    {#if teams !== null && teams.length > 0}
      <button type="button" data-default="true" disabled={busy || pick === undefined || chosen === current} onclick={() => void connect()}>{t('register-connect-save')}</button>
    {/if}
    <button type="button" onclick={onclose}>{t('register-close')}</button>
  </div>
</div>

<style>
  .dialog {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    max-width: 32rem;
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
  }
  .actions {
    display: flex;
    gap: var(--space-sm);
  }
  .hint {
    color: var(--color-text-muted);
  }
</style>
