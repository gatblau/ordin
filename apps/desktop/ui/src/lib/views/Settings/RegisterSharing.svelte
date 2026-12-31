<script lang="ts">
  // **Sharing with your team** of one register (SM-RG-63): where it is shared and how current it is, or a form
  // that looks at a place before anything is connected. Nothing here publishes.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-63
  import { tick } from 'svelte';

  import { answers } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import type { FolderLook, RegisterStatus, RegisterSummary } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import type { BackendState } from '../../store/backend-state.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import { momentWords } from '../register/as-of';
  import PlanningForm from '../register/PlanningForm.svelte';
  import PlanningMenu from '../register/PlanningMenu.svelte';
  import { lookBarred, outcome, registerAt } from '../register/register-model';

  interface Props {
    backend: BackendState;
    register: RegisterSummary;
    status: RegisterStatus;
    onsignin?: () => void;
    /** The place changed; the status is read again. */
    onchanged: () => Promise<void>;
  }
  let { backend, register, status, onsignin, onchanged }: Props = $props();
  const handle = $derived(registerAt(backend.handle, { in: 'named', register: register.id }));
  const shared = $derived(status.shared ?? null);
  const uid = `register-sharing-${Math.random().toString(36).slice(2)}`;

  let heading = $state<HTMLElement | null>(null);
  let sharing = $state(false);
  let stopping = $state(false);
  let address = $state('');
  let look = $state.raw<FolderLook | null>(null);
  let error = $state<ServiceError | null>(null);
  let busy = $state(false);
  /** The team workspaces that use the register: their repositories are offered, and they can offer it on. */
  let teams = $state.raw<{ id: string; name: string; repository: string; address: string; writes: boolean }[]>([]);
  let offered = $state.raw(new Set<string>());

  const repositories = $derived([...new Map(teams.map((w) => [w.address, w.repository]))]);
  /** Why the place cannot be used; `null` when it can. */
  const barred = $derived(look === null ? null : lookBarred(look));

  async function openForm(): Promise<void> {
    sharing = true;
    address = '';
    look = null;
    error = null;
    if (!answers(backend, 'team_knowledge.status')) return;
    const read = await Promise.all(register.main_of.map(async (id) => ({ id, got: outcome(await backend.handle.call('team_knowledge.status', { ws: id })).value })));
    teams = read.flatMap(({ id, got }) => {
      const name = backend.workspaces.find((w) => w.id === id)?.name;
      const own = got?.binding;
      if (name === undefined || own == null || got?.team_workspace?.state !== 'team') return [];
      return [{ id, name, repository: own.repository, address: `https://${own.host}/${own.repository}`, writes: own.access === 'read_write' }];
    });
    offered = new Set(teams.filter((w) => w.writes).map((w) => w.id));
  }
  /** What was looked at is no longer what the field says. */
  function changed(): void {
    look = null;
    error = null;
  }
  async function lookAt(): Promise<void> {
    const asked = address.trim();
    if (busy || asked === '') return;
    busy = true;
    const got = outcome(await backend.handle.call('register.look_at_folder', { address: asked }));
    busy = false;
    if (address.trim() !== asked) return;
    look = got.value;
    error = got.error;
  }
  async function connect(): Promise<ServiceError | null | 'stay'> {
    if (busy || look === null) return 'stay';
    busy = true;
    const got = outcome(await handle.call('register.connect_folder', { address: address.trim(), offer_in: [...offered] }));
    busy = false;
    error = got.error;
    return got.error;
  }
  async function done(): Promise<void> {
    sharing = false;
    await onchanged();
    await tick();
    heading?.focus();
  }
  async function close(): Promise<void> {
    sharing = false;
    await tick();
    heading?.focus();
  }
  async function stop(): Promise<void> {
    stopping = false;
    const got = outcome(await handle.call('register.stop_sharing', {}));
    error = got.error;
    if (got.error === null) await done();
  }
  function offer(id: string, on: boolean): void {
    const next = new Set(offered);
    if (on) next.add(id);
    else next.delete(id);
    offered = next;
  }
</script>

<section class="sharing" aria-labelledby="{uid}-heading" data-testid="register-sharing">
  <div class="head">
    <h5 id="{uid}-heading" bind:this={heading} tabindex="-1">{t('register-sharing')}</h5>
    {#if shared !== null && !sharing}
      <PlanningMenu name={t('register-sharing')} entries={[{ label: 'register-sharing-change', run: () => void openForm() }, { label: 'register-sharing-stop', run: () => (stopping = true) }]} />
    {/if}
  </div>
  {#if sharing}
    <PlanningForm title={t('register-share-title', { name: register.name })} verb={t('register-connect-save')} ready={look !== null && barred === null && !busy} shown save={connect} onclose={() => void close()} onsaved={() => void done()}>
      <label class="wide">{t('register-share-address')}
        <input type="text" data-field="address" bind:value={address} oninput={changed} aria-invalid={error !== null} aria-describedby="{uid}-hint {uid}-error"
          onkeydown={(e) => { if (e.key !== 'Enter') return; e.preventDefault(); void lookAt(); }} />
      </label>
      <p class="hint wide" id="{uid}-hint">{t('register-share-address-hint')}</p>
      {#if repositories.length > 0}
        <div class="known wide" role="group" aria-label={t('register-share-known')}>
          <span class="hint">{t('register-share-known')}</span>
          {#each repositories as [url, name] (url)}<button type="button" onclick={() => { address = url; changed(); }}>{name}</button>{/each}
        </div>
      {/if}
      <div class="wide"><button type="button" disabled={busy || address.trim() === ''} onclick={() => void lookAt()}>{t('register-share-look')}</button></div>
      <div class="wide" id="{uid}-error">
        <ErrorLine {error} {onsignin} actionLabel={error?.action === 'sign_in_again' ? t('signin-sign-in') : undefined} onretry={() => void (look === null ? lookAt() : connect().then((e) => (e === null ? done() : undefined)))} />
      </div>
      <div class="wide" role="status" data-testid="register-look">
        {#if busy}<p>{t('register-share-working')}</p>
        {:else if look !== null}
          {#if barred !== null}<p>{barred}</p>
          {:else if look.holds == null}<p>{t('register-share-empty', { place: look.place.repository })}</p>
          {:else}
            <p>{t('register-share-holds', { name: look.holds.name, count: look.holds.items })}
              {#if look.access === 'read_only'}{t('register-sharing-read-only')}{:else}{t('register-share-gets', { count: register.elements })}{/if}</p>
          {/if}
        {/if}
      </div>
      {#each teams.filter((w) => w.writes) as w (w.id)}
        <label class="wide tick"><input type="checkbox" checked={offered.has(w.id)} onchange={(e) => offer(w.id, e.currentTarget.checked)} /> {t('register-share-offer', { workspace: w.name })}</label>
      {/each}
    </PlanningForm>
  {:else}
    <ErrorLine {error} {onsignin} onretry={() => void stop()} />
    {#if shared === null}
      <p>{t('register-sharing-alone')}</p>
      <div class="row-actions"><button type="button" onclick={() => void openForm()}>{t('register-share')}</button></div>
    {:else}
      <p>{t('register-sharing-place', { place: shared.label })} {shared.as_of ? t('register-sharing-as-of', { when: momentWords(shared.as_of) }) : t('register-sharing-never')}</p>
      {#if shared.access === 'read_only'}<p>{t('register-sharing-read-only')}</p>{/if}
    {/if}
  {/if}
</section>

{#if stopping}
  <ConfirmDialog title={t('register-sharing-stop-title', { name: register.name })} body={t('register-sharing-stop-body')} verb={t('register-sharing-stop-verb')} initialFocus="cancel" onconfirm={() => void stop()} oncancel={() => (stopping = false)} />
{/if}

<style>
  .sharing {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .head,
  .known {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-sm);
  }
  .head {
    justify-content: space-between;
  }
  .tick {
    display: flex;
    align-items: baseline;
    gap: var(--space-sm);
  }
  p,
  h5 {
    margin: 0;
  }
  h5:focus {
    outline: none;
  }
</style>
