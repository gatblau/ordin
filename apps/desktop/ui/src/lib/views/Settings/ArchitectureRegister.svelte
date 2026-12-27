<script lang="ts">
  // Settings › Architecture registers (SM-RG-37): all of the person's registers, with who uses each and its
  // team; making, renaming and deleting one; and, for the one that is chosen, its team and extra fields.
  //
  // First comes the switch of the whole register, and while it is off nothing else (SM-RG-45).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-37
  // spec: ordin-desktop/components/ScreensModule#SM-RG-45
  import { onMount, tick, untrack } from 'svelte';

  import { answers } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { RegisterSummary } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { getApp } from '../../shell/context';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import DeleteRegisterPage from '../register/DeleteRegisterPage.svelte';
  import type { Entry } from '../register/planning-model';
  import PlanningMenu from '../register/PlanningMenu.svelte';
  import { outcome } from '../register/register-model';
  import RegisterNameForm from '../register/RegisterNameForm.svelte';
  import { registerSwitchOf } from '../register/register-switch.svelte';
  import { registersChanged, workspaceWords } from '../register/registers.svelte';
  import type { OfferedTeam } from './register-teams';
  import RegisterSetUp from './RegisterSetUp.svelte';
  import RegisterSwitchRow from './RegisterSwitchRow.svelte';

  let { backend, onservers }: { backend: BackendState; onservers: () => void } = $props();
  const app = getApp();
  const used = $derived(registerSwitchOf(backend.handle));
  let registers = $state.raw<RegisterSummary[] | null>(null);
  let teams = $state.raw<OfferedTeam[] | null>(null);
  let servers = $state(0);
  let error = $state<ServiceError | null>(null);
  let teamsError = $state<ServiceError | null>(null);
  let chosen = $state<string | null>(null);
  const open = $derived(registers?.find((r) => r.id === chosen) ?? null);
  let page = $state.raw<{ kind: 'name'; was: RegisterSummary | null } | { kind: 'delete'; register: RegisterSummary } | null>(null);
  let plus = $state<HTMLButtonElement | null>(null);

  async function load(): Promise<void> {
    const got = outcome(await backend.handle.call('register.list', {}));
    error = got.error;
    if (got.value !== null) registers = got.value;
  }
  async function loadTeams(): Promise<void> {
    const reached = app.stores.all().filter((s) => s.kind === 'server' && s.connection === 'connected' && answers(s, 'team.mine'));
    const lists = await Promise.all(reached.map(async (s) => ({ server: s, got: outcome(await s.handle.call('team.mine', {})) })));
    servers = reached.length;
    teamsError = lists.find((l) => l.got.error !== null)?.got.error ?? null;
    teams = lists.flatMap(({ server, got }) =>
      (got.value ?? []).filter((one) => one.functions.includes('register')).map((one) => ({ backend: server.id, server: server.displayName, team_id: one.team_id, name: one.name })));
  }
  onMount(() => {
    void used.load();
    void load();
  });
  // Switched on, the section draws the registers as they are now, with none of them open.
  $effect(() => {
    if (used.enabled !== true) return;
    untrack(() => {
      chosen = null;
      if (registers !== null) void load();
      void loadTeams();
    });
  });

  function teamWords(r: RegisterSummary): string {
    if (r.team == null) return '–';
    const [server, id] = r.team;
    const one = teams?.find((x) => x.backend === server && x.team_id === id);
    return one === undefined ? t('register-settings-connected-away') : t('register-connect-team', { team: one.name, server: one.server });
  }
  const entriesOf = (r: RegisterSummary): Entry[] => [
    { label: 'register-rename', run: () => (page = { kind: 'name', was: r }) },
    { label: 'register-delete-many', run: () => (page = { kind: 'delete', register: r }), danger: true },
  ];
  async function close(): Promise<void> {
    page = null;
    await tick();
    plus?.focus();
  }
  /** A register was made, renamed or deleted: this list and every open architecture screen read again. */
  async function done(): Promise<void> {
    registersChanged();
    await load();
    await close();
  }
</script>

<section class="settings-section architecture-registers" aria-labelledby="settings-register-heading">
  {#if page?.kind === 'name'}
    <h3 id="settings-register-heading">{t('settings-section-architecture-register')}</h3>
    <RegisterNameForm handle={backend.handle} was={page.was} onclose={() => void close()} onsaved={() => void done()} />
  {:else if page?.kind === 'delete'}
    <h3 id="settings-register-heading">{t('settings-section-architecture-register')}</h3>
    <DeleteRegisterPage handle={backend.handle} register={page.register} workspaces={backend.workspaces} onclose={() => void close()} ondeleted={() => void done()} />
  {:else}
    <div class="tree-line heading">
      <h3 id="settings-register-heading">{t('settings-section-architecture-register')}</h3>
      {#if used.enabled === true}<button type="button" class="icon-button" data-default="true" bind:this={plus} aria-label={t('register-new')} title={t('register-new')} onclick={() => (page = { kind: 'name', was: null })}><Icon name="plus" /></button>{/if}
    </div>
    <RegisterSwitchRow {used} registers={registers?.length ?? null} />
    {#if used.enabled === true}
    <p class="hint">{t('register-registers-hint')}</p>
    <ErrorLine {error} onretry={() => void load()} />
    <ErrorLine error={teamsError} onretry={() => void loadTeams()} />
    {#if registers !== null && registers.length === 0}<p class="hint">{t('register-registers-empty')}</p>
    {:else if registers !== null}
      <div class="scroll">
        <table>
          <thead><tr><th scope="col">{t('register-col-name')}</th><th scope="col">{t('register-registers-elements')}</th><th scope="col">{t('register-registers-workspaces')}</th><th scope="col">{t('register-settings-team')}</th><td></td></tr></thead>
          <tbody>
            {#each registers as r (r.id)}
              <tr data-register={r.id}>
                <th scope="row"><button type="button" class="link" aria-expanded={chosen === r.id} onclick={() => (chosen = chosen === r.id ? null : r.id)}>{r.name}</button></th>
                <td>{r.elements}</td>
                <td>
                  {#if r.main_of.length + r.shown_in.length === 0}{t('register-unused')}{/if}
                  {#if r.main_of.length > 0}<div>{t('register-used-in', { workspaces: workspaceWords(r.main_of, backend.workspaces) })}</div>{/if}
                  {#if r.shown_in.length > 0}<div>{t('register-shown-in', { workspaces: workspaceWords(r.shown_in, backend.workspaces) })}</div>{/if}
                </td>
                <td>{teamWords(r)}</td>
                <td><PlanningMenu name={r.name} entries={entriesOf(r)} /></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if open !== null && teams !== null}
        {#key open.id}<RegisterSetUp backend={backend.handle} register={open} {registers} {teams} {servers} {onservers} onchanged={() => void load()} />{/key}
      {/if}
    {/if}
    {/if}
  {/if}
</section>

<style>
  .architecture-registers {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  p,
  h3 {
    margin: 0;
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    inline-size: 100%;
    font-size: 14px;
  }
  th,
  td {
    text-align: start;
    vertical-align: top;
    padding: var(--space-06) var(--space-sm);
    border-block-end: 1px solid var(--color-line);
  }
</style>
