<script lang="ts">
  // The Architecture screens (SM-RG-1, SM-RG-11): without an instance, the element list; with one, the
  // planning view it names. Each has a header with a switch between "Your draft" and the shared tier, one
  // main action **Publish** shown only when a team is connected and there are local changes, and the ⋯
  // menu: Pull from the team server, Connect to a team…, Declare an extra field…. The planning widgets are
  // content, not actions (SM-RG-7).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-1
  // spec: ordin-desktop/components/ScreensModule#SM-RG-3
  // spec: ordin-desktop/components/ScreensModule#SM-RG-7
  // spec: ordin-desktop/components/ScreensModule#SM-RG-11
  import { onMount, tick } from 'svelte';

  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { RegisterStatus, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import type { ScreenProps } from '../../shell/screens';
  import { makeKey } from '../../shell/screens';
  import ErrorLine from '../ErrorLine.svelte';
  import { appOrNull } from '../fixed/util';
  import ApplicationPortfolio from './ApplicationPortfolio.svelte';
  import ChangeSetReview from './ChangeSetReview.svelte';
  import ConnectTeamDialog from './ConnectTeamDialog.svelte';
  import DeclareFieldDialog from './DeclareFieldDialog.svelte';
  import DependencyMap from './DependencyMap.svelte';
  import ElementCard from './ElementCard.svelte';
  import ElementList from './ElementList.svelte';
  import LandscapeMap from './LandscapeMap.svelte';
  import MaturityAssessment from './MaturityAssessment.svelte';
  import { everything, outcome, REGISTER_SCREEN, REGISTER_VIEWS } from './register-model';
  import RegisterMatrix from './RegisterMatrix.svelte';
  import ReportFigure from './ReportFigure.svelte';
  import RoadmapWidget from './RoadmapWidget.svelte';
  import TechnologyRadar from './TechnologyRadar.svelte';

  let { backend, instance }: ScreenProps = $props();
  // The tab is drawn afresh for each key, so the view is fixed for the screen's life.
  // svelte-ignore state_referenced_locally
  const view = REGISTER_VIEWS.find((v) => v.view === instance) ?? null;
  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  const handle = backend.handle;

  let status = $state<RegisterStatus | null>(null);
  let error = $state<ServiceError | null>(null);
  let tier = $state<Tier>('local');
  let menuOpen = $state(false);
  let pane = $state<'none' | 'review' | 'connect' | 'declare'>('none');
  let request = $state<SearchRequest | undefined>(undefined);
  let open = $state<{ id: string; relatedTo: { id: string; name: string } | null } | null>(null);
  let card = $state<HTMLElement | null>(null);
  let list = $state<HTMLElement | null>(null);
  let dependencies = $state<{ id: string; name: string } | null>(null);

  async function loadStatus(): Promise<void> {
    const got = outcome(await handle.call('register.status', {}));
    status = got.value;
    error = got.error;
  }
  const connected = $derived(status?.team !== null && status?.team !== undefined);
  const canPublish = $derived(connected && (status?.changes ?? 0) > 0);

  /** Counts the pulls and publishes, so what is drawn is read again after each. */
  let stamp = $state(0);
  let pulling = false;
  async function pull(): Promise<void> {
    menuOpen = false;
    if (pulling) return;
    pulling = true;
    const got = outcome(await handle.call('register.pull', {}));
    pulling = false;
    if (got.value !== null && (got.value.updated > 0 || got.value.new_conflicts > 0)) stamp += 1;
    await loadStatus();
    if (got.error !== null) error = got.error;
  }

  // While the view is open a newer shared revision is pulled as soon as the status names it (DSK-RG-1);
  // a pull never discards a local edit. A failed pull waits for the next newer revision or the person.
  // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-1
  const LOOK_EVERY_MS = 5_000;
  let tried = 0;
  async function look(): Promise<void> {
    const got = outcome(await handle.call('register.status', {}));
    if (got.value === null) {
      if (status === null) error = got.error;
      return;
    }
    status = got.value;
    const newer = got.value.newer_revision ?? 0;
    if (newer > tried) {
      tried = newer;
      await pull();
    }
  }
  onMount(() => {
    // A tab opened again after a restart has only its key, so the screen gives it the view's name.
    if (view !== null) app?.screens.retitle(makeKey(REGISTER_SCREEN, view.view), t(view.label));
    void look();
    const timer = setInterval(() => void look(), LOOK_EVERY_MS);
    return () => clearInterval(timer);
  });

  function choose(next: typeof pane): void {
    menuOpen = false;
    pane = next;
  }
  /** The element whose card is still being read, and is brought into view once it is drawn. */
  let arriving: string | null = null;
  /** Opens the element card. It can be below what opened it, so the focus and the view move to it. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  async function openCard(id: string, relatedTo: { id: string; name: string } | null = null): Promise<void> {
    arriving = open?.id === id ? null : id;
    open = { id, relatedTo };
    dependencies = null;
    await tick();
    card?.focus();
  }
  // The card is empty until its values are read, so the focus alone would leave most of it out of view.
  function drawn(id: string): void {
    if (arriving !== id) return;
    arriving = null;
    // Opened at a relation, the card has already moved the focus and the view to that relation.
    if (open?.relatedTo == null) card?.scrollIntoView?.({ block: 'nearest' });
  }
  /** Lists the elements behind a figure under the view, and takes the person to them. */
  async function drill(next: SearchRequest): Promise<void> {
    request = { ...next, tier };
    open = null;
    await tick();
    list?.focus();
    list?.scrollIntoView?.({ block: 'nearest' });
  }
</script>

<section class="register screen-section" aria-labelledby="register-heading">
  <header class="screen-header">
    <h2 id="register-heading">{t('register-heading')}</h2>
    <label>{t('register-tier-switch')}
      <select bind:value={tier} aria-label={t('register-tier-switch')}>
        <option value="local">{t('register-tier-local')}</option>
        {#if connected}<option value="shared">{t('register-tier-shared', { revision: status?.shared_revision ?? 0 })}</option>{/if}
      </select>
    </label>
    {#if canPublish}<button type="button" data-default="true" class="publish" onclick={() => (pane = 'review')}>{t('register-publish')}</button>{/if}
    <div class="menu-host">
      <button type="button" class="icon-button" aria-label={t('register-menu')} title={t('register-menu')} aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" /></button>
      {#if menuOpen}
        <div role="menu">
          <button type="button" role="menuitem" disabled={!connected} onclick={() => void pull()}>{t('register-pull')}</button>
          <button type="button" role="menuitem" onclick={() => choose('connect')}>{t('register-connect')}</button>
          <button type="button" role="menuitem" onclick={() => choose('declare')}>{t('register-declare')}</button>
        </div>
      {/if}
    </div>
  </header>
  <p class="notice">{t('register-one-for-all')}</p>
  <ErrorLine {error} />
  {#if status?.newer_revision}<p class="notice" role="status">{t('register-newer', { revision: status.newer_revision })}</p>{/if}
  {#if (status?.conflicts ?? 0) > 0 && pane !== 'review'}
    <p class="notice" role="status">{t('register-conflicts', { count: status?.conflicts ?? 0 })} <button type="button" onclick={() => (pane = 'review')}>{t('register-conflicts-open')}</button></p>
  {/if}

  {#if pane === 'review'}
    {#key stamp}
      <ChangeSetReview {handle} tier="local" onpublished={() => { pane = 'none'; stamp += 1; void loadStatus(); }} onresolved={() => void loadStatus()} onpull={() => void pull()} />
    {/key}
  {:else if pane === 'connect'}
    <ConnectTeamDialog {handle} team={status?.team ?? null} onclose={() => (pane = 'none')} onconnected={() => { pane = 'none'; tried = 0; void loadStatus().then(pull); }} />
  {:else if pane === 'declare'}
    <DeclareFieldDialog {handle} onclose={() => (pane = 'none')} />
  {/if}

  {#if view !== null}
    {#key stamp}
      {#if view.view === 'inventory'}
        <ReportFigure {handle} {tier} report="inventory" ondrill={(r) => void drill(r)} />
      {:else if view.view === 'landscape'}
        <LandscapeMap {handle} {tier} ondrill={(r) => void drill(r)} />
      {:else if view.view === 'portfolio'}
        <ApplicationPortfolio {handle} {tier} onopen={(id) => void openCard(id)} />
      {:else if view.view === 'matrix'}
        <RegisterMatrix {handle} {tier} onopen={(id, relatedTo) => void openCard(id, relatedTo)} />
      {:else if view.view === 'radar'}
        <TechnologyRadar {handle} {tier} />
      {:else if view.view === 'roadmap'}
        <RoadmapWidget {handle} {tier} />
      {:else}
        <MaturityAssessment {handle} {tier} />
      {/if}
    {/key}
  {/if}

  <div class="content">
    {#if view === null || request !== undefined}
      <div class="list" bind:this={list} tabindex="-1">
        {#key stamp}<ElementList {handle} {tier} request={request ?? everything(tier)} onopen={(item) => void openCard(item.element.id)} />{/key}
      </div>
    {/if}
    {#if open !== null}
      <aside class="pane" bind:this={card} tabindex="-1">
        <ElementCard {handle} {tier} id={open.id} relatedTo={open.relatedTo} ondrawn={drawn} ondependencies={(id, name) => (dependencies = { id, name })} />
        {#if dependencies !== null}<DependencyMap {handle} {tier} id={dependencies.id} name={dependencies.name} />{/if}
      </aside>
    {/if}
  </div>
</section>

<style>
  .register {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  .screen-header {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
  }
  .screen-header h2 {
    margin: 0;
    margin-right: auto;
  }
  .content {
    display: grid;
    /* side by side where both fit, else the card below the list */
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr));
    gap: var(--space-md);
  }
  .list {
    min-width: 0;
  }
  .notice {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .menu-host {
    position: relative;
  }
  [role='menu'] {
    position: absolute;
    right: 0;
    display: flex;
    flex-direction: column;
    background: var(--color-surface);
    border: 1px solid var(--color-line);
    z-index: 2;
  }
</style>
