<script lang="ts">
  // Settings › Architecture register (SM-RG-27), in two parts: the team the register is shared with, and the
  // extra fields of each kind of element. It is the one place for both; no architecture screen offers them.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  import { onMount, tick } from 'svelte';

  import { answers } from '../../backend/groups';
  import { i18n, t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { FieldUse, RegisterStatus, RegisterSummary } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { getApp } from '../../shell/context';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import ExtraFieldForm from '../register/ExtraFieldForm.svelte';
  import type { Entry } from '../register/planning-model';
  import PlanningMenu from '../register/PlanningMenu.svelte';
  import { CORE_TYPES, kebab, outcome, registerAt } from '../register/register-model';

  let { backend, onservers }: { backend: BackendState; onservers: () => void } = $props();
  const app = getApp();
  /** The register that is set up here: the first by name. */
  // spec: ordin-desktop/components/ServiceApi#SVC-RG-7
  let register = $state.raw<RegisterSummary | null>(null);
  const handle = $derived(registerAt(backend.handle, { in: 'named', register: register?.id ?? '' }));

  // ---- the team ----
  interface Offered { backend: string; server: string; team_id: string; name: string }
  let status = $state.raw<RegisterStatus | null>(null);
  let teams = $state.raw<Offered[] | null>(null);
  let servers = $state(0);
  let choosing = $state(false);
  let chosen = $state('');
  let teamError = $state<ServiceError | null>(null);
  let busy = $state(false);
  const keyOf = (server: string, team: string): string => `${server}|${team}`;
  const current = $derived(status?.team ? keyOf(status.team[0], status.team[1]) : '');
  const connected = $derived(teams?.find((one) => keyOf(one.backend, one.team_id) === current) ?? null);
  const pick = $derived(teams?.find((one) => keyOf(one.backend, one.team_id) === chosen));

  async function loadTeam(): Promise<void> {
    if (register === null) return;
    const got = outcome(await handle.call('register.status', {}));
    status = got.value;
    const reached = app.stores.all().filter((s) => s.kind === 'server' && s.connection === 'connected' && answers(s, 'team.mine'));
    const lists = await Promise.all(reached.map(async (s) => ({ server: s, got: outcome(await s.handle.call('team.mine', {})) })));
    servers = reached.length;
    teamError = got.error ?? lists.find((l) => l.got.error !== null)?.got.error ?? null;
    teams = lists.flatMap(({ server, got: mine }) =>
      (mine.value ?? []).filter((one) => one.functions.includes('register')).map((one) => ({ backend: server.id, server: server.displayName, team_id: one.team_id, name: one.name })));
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
      const workspace_id = register?.main_of[0];
      const pulled = workspace_id === undefined ? null : outcome(await registerAt(backend.handle, { in: 'main', workspace_id }).call('register.pull', {}));
      await loadTeam();
      teamError ??= pulled?.error ?? null;
    } else teamError = got.error;
    busy = false;
  }

  // ---- the extra fields ----
  let fields = $state.raw<FieldUse[] | null>(null);
  let fieldError = $state<ServiceError | null>(null);
  let form = $state.raw<{ was: FieldUse | null } | null>(null);
  let removing = $state.raw<FieldUse | null>(null);
  let plus = $state<HTMLButtonElement | null>(null);
  const order = (f: FieldUse): number => CORE_TYPES.indexOf(f.decl.core_type);
  async function loadFields(): Promise<void> {
    if (register === null) return;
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

  async function load(): Promise<void> {
    const got = outcome(await backend.handle.call('register.list', {}));
    teamError = got.error;
    register = got.value?.[0] ?? null;
    await Promise.all([loadTeam(), loadFields()]);
  }
  onMount(() => void load());
</script>

{#snippet choose()}
  <fieldset>
    <legend>{t('register-connect-choose')}</legend>
    {#each teams ?? [] as one (keyOf(one.backend, one.team_id))}
      <label><input type="radio" name="register-team" value={keyOf(one.backend, one.team_id)} bind:group={chosen} /> {t('register-connect-team', { team: one.name, server: one.server })}</label>
    {/each}
  </fieldset>
  {#if current !== '' && chosen !== current}<p class="hint">{t('register-connect-other')}</p>{/if}
  <div class="row-actions">
    <button type="button" data-default="true" disabled={busy || pick === undefined || chosen === current} onclick={() => void connect()}>{t('register-connect-save')}</button>
    {#if current !== ''}<button type="button" onclick={() => { choosing = false; chosen = current; }}>{t('register-form-cancel')}</button>{/if}
  </div>
{/snippet}

<section class="settings-section architecture-register" aria-labelledby="settings-register-heading">
  <h3 id="settings-register-heading">{t('settings-section-architecture-register')}</h3>

  <h4>{t('register-settings-team')}</h4>
  <ErrorLine error={teamError} onretry={() => void (register === null ? load() : loadTeam())} />
  {#if status !== null && teams !== null}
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
  {:else if register !== null}
    <div class="tree-line heading">
      <h4>{t('register-card-extra')}</h4>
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
  .architecture-register,
  .architecture-register > div {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .architecture-register > .heading {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    margin-block-start: var(--space-md);
  }
  p,
  h4 {
    margin: 0;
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
