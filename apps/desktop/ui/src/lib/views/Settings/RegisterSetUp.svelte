<script lang="ts">
  // One register in Settings › Architecture registers (SM-RG-37): where it is shared (SM-RG-63), and the extra
  // fields of each kind of element (SM-RG-27). It is the one place for both. The team server's part is drawn
  // only by a build that still carries registers through one.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  import { onMount, tick } from 'svelte';

  import type { BackendState } from '../../store/backend-state.svelte';
  import { i18n, t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import SaveButtons from '../SaveButtons.svelte';
  import type { FieldUse, RegisterStatus } from '../../service-api/register.gen';
  import type { RegisterSummary, ServiceError } from '../../service-api/types.gen';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import ExtraFieldForm from '../register/ExtraFieldForm.svelte';
  import type { Entry } from '../register/planning-model';
  import PlanningMenu from '../register/PlanningMenu.svelte';
  import { CORE_TYPES, kebab, outcome, registerAt } from '../register/register-model';
  import { carriesThroughServers } from '../fixed/team-servers.svelte';
  import type { OfferedTeam } from './register-teams';
  import RegisterSharing from './RegisterSharing.svelte';

  interface Props {
    backend: BackendState;
    register: RegisterSummary;
    registers: RegisterSummary[];
    /** The teams that share registers, on the servers that can be reached now. */
    teams: OfferedTeam[];
    servers: number;
    onservers: () => void;
    /** Opens Settings › Sign-ins. */
    onsignin?: () => void;
    /** The register's team changed. */
    onchanged: () => void;
  }
  let { backend, register, registers, teams, servers, onservers, onsignin, onchanged }: Props = $props();
  const handle = $derived(registerAt(backend.handle, { in: 'named', register: register.id }));

  // ---- the team ----
  let status = $state.raw<RegisterStatus | null>(null);
  let choosing = $state(false);
  let chosen = $state('');
  let teamError = $state<ServiceError | null>(null);
  let busy = $state(false);
  const keyOf = (server: string, team: string): string => `${server}|${team}`;
  const current = $derived(status?.team ? keyOf(status.team[0], status.team[1]) : '');
  /** The other register a team is connected to, by name: a team has one. */
  const takenBy = (one: OfferedTeam): string | null => registers.find((r) => r.id !== register.id && r.team != null && keyOf(r.team[0], r.team[1]) === keyOf(one.backend, one.team_id))?.name ?? null;
  const connected = $derived(teams.find((one) => keyOf(one.backend, one.team_id) === current) ?? null);
  const pick = $derived(teams.find((one) => keyOf(one.backend, one.team_id) === chosen));

  async function loadTeam(): Promise<void> {
    const got = outcome(await handle.call('register.status', {}));
    status = got.value;
    teamError = got.error;
    chosen = current;
  }
  async function connect(): Promise<void> {
    if (pick === undefined) return;
    busy = true;
    const got = outcome(await handle.call('register.connect_team', { backend: pick.backend, team_id: pick.team_id }));
    if (got.error === null) {
      choosing = false;
      // What the team already shares is on this computer when the person next looks.
      // A pull is made from a workspace that uses the register; without one, the first to use it pulls.
      const workspace_id = register.main_of[0];
      const pulled = workspace_id === undefined ? null : outcome(await registerAt(backend.handle, { in: 'main', workspace_id }).call('register.pull', {}));
      await loadTeam();
      teamError ??= pulled?.error ?? null;
      onchanged();
    } else teamError = got.error;
    busy = false;
  }

  // svelte-ignore state_referenced_locally
  const byServer = carriesThroughServers(backend);

  // ---- the extra fields ----
  let fields = $state.raw<FieldUse[] | null>(null);
  let fieldError = $state<ServiceError | null>(null);
  let form = $state.raw<{ was: FieldUse | null } | null>(null);
  let removing = $state.raw<FieldUse | null>(null);
  let plus = $state<HTMLButtonElement | null>(null);
  const order = (f: FieldUse): number => CORE_TYPES.indexOf(f.decl.core_type);
  async function loadFields(): Promise<void> {
    const got = outcome(await handle.call('register.field_use', {}));
    fieldError = got.error;
    if (got.value !== null) fields = [...got.value].sort((a, b) => order(a) - order(b) || a.decl.label.localeCompare(b.decl.label));
  }
  const used = (f: FieldUse): string => t('register-field-used', { count: f.elements });
  const entriesOf = (f: FieldUse): Entry[] => [
    { label: 'register-edit-element', run: () => (form = { was: f }) },
    { label: 'register-field-remove', run: () => (removing = f), danger: true, ...(f.elements > 0 ? { unavailable: used(f) } : {}) },
  ];
  async function closeForm(): Promise<void> {
    form = null;
    await tick();
    plus?.focus();
  }
  async function remove(f: FieldUse): Promise<void> {
    removing = null;
    const got = outcome(await handle.call('register.remove_field', { core_type: f.decl.core_type, key: f.decl.key }));
    await loadFields();
    fieldError ??= got.error;
  }

  let heading = $state<HTMLElement | null>(null);
  onMount(() => {
    heading?.focus();
    void loadTeam();
    void loadFields();
  });
</script>

{#snippet choose()}
  <fieldset>
    <legend>{t('register-connect-choose')}</legend>
    {#each teams as one (keyOf(one.backend, one.team_id))}
      {@const taken = takenBy(one)}
      <label><input type="radio" name="register-team" value={keyOf(one.backend, one.team_id)} disabled={taken !== null} bind:group={chosen} /> {t('register-connect-team', { team: one.name, server: one.server })}{#if taken !== null}{' '}<small>{t('register-team-taken', { name: taken })}</small>{/if}</label>
    {/each}
  </fieldset>
  {#if current !== '' && chosen !== current}<p class="hint">{t('register-connect-other')}</p>{/if}
  <div class="row-actions">
    <SaveButtons verb={t('register-connect-save')} doing="" blocked={busy || pick === undefined || chosen === current} onsave={connect} oncancel={current === '' ? undefined : () => { choosing = false; chosen = current; }} />
  </div>
{/snippet}

<section class="register-set-up" aria-labelledby="settings-register-one" data-testid="register-set-up">
  <h4 id="settings-register-one" bind:this={heading} tabindex="-1">{register.name}</h4>

  <ErrorLine error={teamError} onretry={() => void loadTeam()} />
  {#if status !== null && (!byServer || status.team == null)}
    <RegisterSharing {backend} {register} {status} {onsignin} onchanged={async () => { await loadTeam(); onchanged(); }} />
  {/if}
  {#if status !== null && byServer && status.shared == null}
    <h5>{t('register-settings-team')}</h5>
    <div data-testid="register-team">
      {#if current === ''}
        <p>{t('register-settings-alone')}</p>
        {#if servers === 0}
          <p class="hint">{t('register-settings-no-server')}</p>
          <div class="row-actions"><button type="button" onclick={onservers}>{t('register-settings-open-servers')}</button></div>
        {:else if teams.length === 0}<p class="hint">{t('register-connect-none')}</p>
        {:else}{@render choose()}{/if}
      {:else}
        <p>{connected !== null ? t('register-settings-connected', { team: connected.name, server: connected.server }) : t('register-settings-connected-away')}</p>
        {#if choosing}{@render choose()}
        {:else if teams.length > 0}<div class="row-actions"><button type="button" onclick={() => (choosing = true)}>{t('register-settings-change')}</button></div>{/if}
      {/if}
    </div>
  {/if}

  {#if form !== null}
    <ExtraFieldForm {handle} was={form.was?.decl ?? null} onclose={() => void closeForm()} onsaved={() => { void loadFields(); void closeForm(); }} />
  {:else}
    <div class="tree-line heading">
      <h5>{t('register-card-extra')}</h5>
      <button type="button" class="icon-button" bind:this={plus} aria-label={t('register-field-add')} title={t('register-field-add')} onclick={() => (form = { was: null })}><Icon name="plus" /></button>
    </div>
    <p class="hint">{t('register-settings-fields')}</p>
    <ErrorLine error={fieldError} onretry={() => void loadFields()} />
    {#if fields !== null && fields.length > 0}
      <div class="scroll">
        <table>
          <thead><tr><th scope="col">{t('register-declare-type')}</th><th scope="col">{t('register-declare-label')}</th><th scope="col">{t('register-declare-kind')}</th><th scope="col">{t('register-field-values')}</th><th scope="col">{t('register-field-use')}</th><td></td></tr></thead>
          <tbody>
            {#each fields as f (`${f.decl.core_type}.${f.decl.key}`)}
              <tr data-key="{f.decl.core_type}.{f.decl.key}">
                <td>{t(`register-type-${kebab(f.decl.core_type)}`)}</td>
                <th scope="row">{f.decl.label}</th>
                <td>{t(`register-kind-${kebab(f.decl.kind)}`)}</td>
                <td>{(f.decl.enum_values ?? []).length > 0 ? new Intl.ListFormat(i18n.locale, { type: 'unit' }).format(f.decl.enum_values ?? []) : '–'}</td>
                <td>{used(f)}</td>
                <td><PlanningMenu name={f.decl.label} entries={entriesOf(f)} /></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/if}
</section>

{#if removing !== null}
  {@const f = removing}
  <ConfirmDialog title={t('register-field-remove-title', { name: f.decl.label })} body={t('register-field-remove-body')} verb={t('register-field-remove-verb')} initialFocus="cancel" onconfirm={() => void remove(f)} oncancel={() => (removing = null)} />
{/if}

<style>
  .register-set-up,
  .register-set-up > div {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .register-set-up > .heading {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    margin-block-start: var(--space-md);
  }
  p,
  h4,
  h5 {
    margin: 0;
  }
  h4:focus {
    outline: none;
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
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
