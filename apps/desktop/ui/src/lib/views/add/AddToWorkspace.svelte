<script lang="ts">
  // *Add to this workspace* (scenes `newWs`, `addCode`): a screen of the workspace's screen area, one per
  // workspace. It opens on *Where it lives*; SharePoint and Confluence search and add a location, a folder on
  // this computer is chosen with the system picker, Jira issue… opens the Jira dialog, and a successful add
  // draws *Added*. A GitHub repository is downloaded first (SM-CL); GitLab is not offered (SA-CL-01).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AW-1
  // spec: ordin-desktop/components/ScreensModule#SM-AW-2
  // spec: ordin-desktop/components/ScreensModule#SM-AW-3
  // spec: ordin-desktop/components/ScreensModule#SM-AW-4
  // spec: ordin-desktop/components/ScreensModule#SM-AW-6
  //
  // SM-FO-7: **Copy files from this computer…** picks files and places them in a folder chosen in the folder
  // picker, opened on the own folder's root.
  // spec: ordin-desktop/components/ScreensModule#SM-FO-7
  //
  // A code repository on GitHub (SM-CL-1 to SM-CL-6, SM-CL-9).
  // spec: ordin-desktop/components/ScreensModule#SM-CL-1
  // spec: ordin-desktop/components/ScreensModule#SM-CL-9
  import { onMount } from 'svelte';

  import { answers } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { IconName } from '../../icons/sprite';
  import { openScreen } from '../../shell/open-item';
  import { ScreenAreaState } from '../../shell/screen-area.svelte';
  import { makeKey, SCREEN_IDS, type ScreenProps } from '../../shell/screens';
  import ErrorLine from '../ErrorLine.svelte';
  import FolderAccess from '../fixed/FolderAccess.svelte';
  import JiraAddDialog from '../fixed/JiraAddDialog.svelte';
  import { jiraOffered } from '../fixed/jira.svelte';
  import { appOrNull } from '../fixed/util';
  import { FolderActions } from '../../shell/folder-actions.svelte';
  import FolderDialogs from '../../shell/FolderDialogs.svelte';
  import FolderLine from '../../shell/FolderLine.svelte';
  import { ADD_TO_WORKSPACE_SCREEN, AddToWorkspaceModel, CLONE_PROGRESS_EVERY_MS, LINK_PROGRESS_EVERY_MS, placeAddress, placeName, type AddEntry } from './add-model.svelte';

  let { backend, workspaceId, instance = null, model: given }: ScreenProps & { model?: AddToWorkspaceModel } = $props();

  // SM-FA-2: the workspace's agents, read when a link is added, for the access choice of the new folder.
  // spec: ordin-desktop/components/ScreensModule#SM-FA-2
  let addedAgents = $state<{ id: string; name: string }[]>([]);

  const app = appOrNull();
  // svelte-ignore state_referenced_locally
  // SM-LF-6: opened from a folder's Add link…, the key's instance is that folder.
  const model = given ?? new AddToWorkspaceModel(backend.handle, workspaceId ?? '', instance ?? '');
  const revision = $derived(backend.workspaceRevision(workspaceId ?? ''));

  // The entries of *Where it lives* (SM-AW-1), each drawn only where its commands are answered: Confluence,
  // a folder on this computer and Jira on the desktop's own backend only. Email and Slack have no dialog of
  // their own to open yet, so their entries are not drawn.
  const ENTRIES: ReadonlyArray<{ entry: AddEntry; name: string; line: string; icon: IconName; tint: string; offered: () => boolean }> = [
    { entry: 'sharepoint', name: 'add-sharepoint', line: 'add-sharepoint-line', icon: 'sp', tint: 'sharepoint', offered: () => answers(backend, 'sharepoint.find') },
    { entry: 'confluence', name: 'add-confluence', line: 'add-confluence-line', icon: 'cf', tint: 'confluence', offered: () => backend.kind === 'local' && answers(backend, 'confluence.find') },
    { entry: 'local', name: 'add-local', line: 'add-local-line', icon: 'folder', tint: 'local', offered: () => backend.kind === 'local' && answers(backend, 'app.pick_folder') },
    { entry: 'code', name: 'add-code', line: 'add-code-line', icon: 'code', tint: 'github', offered: () => backend.kind === 'local' && answers(backend, 'app.pick_folder') },
    { entry: 'github', name: 'add-github', line: 'add-github-line', icon: 'code', tint: 'github', offered: () => backend.kind === 'local' && answers(backend, 'projects.start_clone') },
  ];
  const entries = $derived(ENTRIES.filter((e) => e.offered()));
  // svelte-ignore state_referenced_locally
  const copying = new FolderActions(backend, app, workspaceId ?? '');
  const ownFolder = $derived((backend.trees.get(workspaceId ?? '')?.places ?? []).find((p) => p.kind === 'workspace_folder') ?? null);
  const canCopy = $derived(backend.kind === 'local' && ownFolder !== null && copying.canAdd);
  const jira = $derived(jiraOffered(backend.handle) && answers(backend, 'jira.find_issues'));
  const chosen = $derived(ENTRIES.find((e) => e.entry === model.entry) ?? null);
  // SM-AW-6: SharePoint through the folder OneDrive syncs, where a folder can be picked.
  const oneDrive = $derived(model.entry === 'sharepoint' && backend.kind === 'local' && answers(backend, 'app.pick_folder'));

  // The screen is in front: its workspace is open and its tab is the front one.
  const inFront = $derived(
    app === null ||
      (app.shell.openWorkspace === workspaceId && app.screens.front(ScreenAreaState.scope(backend.id, workspaceId)) === makeKey(ADD_TO_WORKSPACE_SCREEN, instance)),
  );

  onMount(() => {
    void model.loadLinks();
  });
  let first = true;
  $effect(() => {
    void revision;
    if (first) {
      first = false;
      return;
    }
    void model.loadLinks();
  });

  $effect(() => {
    const link = model.added;
    if (model.step !== 'added' || link === null || workspaceId === null || !answers(backend, 'agents.list')) {
      addedAgents = [];
      return;
    }
    void backend.handle.call('agents.list', { workspace_id: workspaceId }).then((out) => {
      if (out.kind === 'ok' && model.added?.id === link.id) addedAgents = out.result.map((a) => ({ id: a.instance.id, name: a.instance.display_name }));
    });
  });

  // SM-AW-4: `workspaces.link_progress` every 2 s while the screen is in front, stopping at `done`.
  $effect(() => {
    if (model.step !== 'added' || model.added === null || !inFront) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tick = async (): Promise<void> => {
      const more = await model.pollProgress();
      if (more && !stopped) timer = setTimeout(() => void tick(), LINK_PROGRESS_EVERY_MS);
    };
    void tick();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });

  // SM-CL-4: `projects.clone_progress` every 500 ms while the screen is open; closing it stops the polling only.
  $effect(() => {
    if (model.cloneId === null) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tick = async (): Promise<void> => {
      const more = await model.pollClone();
      if (more && !stopped) timer = setTimeout(() => void tick(), CLONE_PROGRESS_EVERY_MS);
    };
    timer = setTimeout(() => void tick(), CLONE_PROGRESS_EVERY_MS);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  });

  const percent = $derived(model.clone !== null && model.clone.total_objects > 0 ? Math.round((100 * model.clone.received_objects) / model.clone.total_objects) : null);

  function openSettings(section: string): void {
    if (app !== null) openScreen(app, app.local.id, null, makeKey(SCREEN_IDS.settings, section));
  }

  function showDocuments(): void {
    if (app !== null && workspaceId !== null) openScreen(app, backend.id, workspaceId, SCREEN_IDS.documents);
  }
</script>

<section class="screen add-to-workspace" aria-labelledby="add-title">
  <h2 id="add-title" tabindex="-1" data-region-focus>{t('add-title')}</h2>

  {#if model.step === 'where'}
    <p class="muted add-intro">{t('add-intro')}</p>
    <ul class="list-rows" aria-labelledby="add-title">
      {#each entries as e (e.entry)}
        <li>
          <button type="button" class="list-row add-entry" onclick={() => model.choose(e.entry)}>
            <span class="icon-tile" data-tint={e.tint}><Icon name={e.icon} /></span>
            <span class="grow"><b>{t(e.name)}</b><small>{t(e.line)}</small></span>
            {#if model.linked(e.entry)}<span class="state-label done"><span aria-hidden="true">✓</span>{t('add-linked')}</span>{/if}
          </button>
        </li>
      {/each}
      {#if jira}
        <li>
          <button type="button" class="list-row add-entry" onclick={() => model.openJira()}>
            <span class="icon-tile"><Icon name="task" /></span>
            <span class="grow"><b>{t('jira-add-to-workspace')}</b></span>
            {#if model.linked('jira')}<span class="state-label done"><span aria-hidden="true">✓</span>{t('add-linked')}</span>{/if}
          </button>
        </li>
      {/if}
      {#if canCopy && ownFolder !== null}
        {@const own = ownFolder}
        <li>
          <button type="button" class="list-row add-entry" onclick={() => void copying.startAdd({ placeId: own.id, folder: '', name: t('tree-own-folder') })}>
            <span class="icon-tile"><Icon name="plus" /></span>
            <span class="grow"><b>{t('add-copy-files')}</b></span>
          </button>
          <FolderLine actions={copying} placeId={own.id} folder="" />
        </li>
      {/if}
    </ul>
    <FolderDialogs {backend} workspaceId={workspaceId ?? ''} actions={copying} />
  {:else if model.step === 'search'}
    <label class="add-search">
      {t('add-search-label')}
      <input type="search" value={model.query} oninput={(e) => model.type(e.currentTarget.value)} />
    </label>
    {#if model.errorAt === 'field'}<ErrorLine error={model.error} onretry={() => void model.search()} onsignin={() => openSettings('sign-ins')} />{/if}
    {#if model.results.length > 0}
      <ul class="list-rows" aria-label={t('add-search-label')}>
        {#each model.results as place (placeAddress(place))}
          <li class="list-row">
            <span class="icon-tile" data-tint={place.kind}><Icon name={place.kind === 'sharepoint' ? 'sp' : 'cf'} /></span>
            <span class="grow"><b>{placeName(place)}</b><small>{placeAddress(place)}</small></span>
            <button type="button" class="small" onclick={() => void model.addPlace(place)}>{t('add-add')}</button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if model.results.length === 0 && model.error === null && model.searched !== null && model.searched === model.query.trim()}
      <!-- SM-AW-5: an answer with nothing in it says so. -->
      <p class="add-none" role="status">{t('add-search-none', { query: model.searched })}</p>
    {/if}
    {#if model.errorAt === 'add'}<ErrorLine error={model.error} onsignin={() => openSettings('sign-ins')} />{/if}
    <div class="add-row">
      <button type="button" class="small" onclick={() => model.back()}>{t('add-back')}</button>
      {#if oneDrive}<button type="button" class="small" onclick={() => model.openOneDrive()}>{t('add-onedrive-open')}</button>{/if}
    </div>
  {:else if model.step === 'sign_in'}
    {@const heading = model.signInKind === 'confluence' ? t('add-sign-in-confluence') : t('add-sign-in-microsoft')}
    <div class="add-panel">
      <h3>{heading}</h3>
      <p>{t('add-sign-in-line')}</p>
      <div class="add-row">
        <button type="button" class="primary" disabled={model.signingIn} onclick={() => void model.signIn(t('add-sign-in-reason'))}>{heading}</button>
        <button type="button" class="small" onclick={() => model.back()}>{t('add-back')}</button>
      </div>
      <ErrorLine error={model.error} onretry={() => void model.signIn(t('add-sign-in-reason'))} />
      {#if oneDrive}<div class="add-row"><button type="button" class="small" onclick={() => model.openOneDrive()}>{t('add-onedrive-open')}</button></div>{/if}
    </div>
  {:else if model.step === 'onedrive'}
    <div class="add-panel">
      <h3><span class="icon-tile" data-tint="sharepoint"><Icon name="sp" /></span>{t('add-onedrive-title')}</h3>
      <p>{t('add-onedrive-line')}</p>
      <ol class="add-steps">
        <li>{t('add-onedrive-step-1')}</li>
        <li>{t('add-onedrive-step-2')}</li>
        <li>{t('add-onedrive-step-3')}</li>
      </ol>
      <div class="add-row">
        <button type="button" class="primary" onclick={() => void model.chooseFolder()}>{t('add-onedrive-choose')}</button>
        <button type="button" class="small" onclick={() => model.back()}>{t('add-back')}</button>
      </div>
      <ErrorLine error={model.error} />
    </div>
  {:else if model.step === 'not_configured'}
    <div class="add-panel">
      <p>{t('add-confluence-not-configured')}</p>
      <div class="add-row">
        <button type="button" onclick={() => openSettings('sign-ins')}>{t('add-open-settings')}</button>
        <button type="button" class="small" onclick={() => model.back()}>{t('add-back')}</button>
      </div>
    </div>
  {:else if model.step === 'folder' && chosen !== null}
    <div class="add-panel">
      <h3><span class="icon-tile" data-tint={chosen.tint}><Icon name={chosen.icon} /></span>{t(chosen.name)}</h3>
      <p class="muted small">{t(chosen.line)}</p>
      <div class="add-row">
        <button type="button" class="primary" onclick={() => void model.chooseFolder()}>{t('add-choose-folder')}</button>
        <button type="button" class="small" onclick={() => model.back()}>{t('add-back')}</button>
      </div>
      <ErrorLine error={model.error} />
    </div>
  {:else if model.step === 'github'}
    <div class="add-panel">
      <h3><span class="icon-tile" data-tint="github"><Icon name="code" /></span>{t('add-github-title')}</h3>
      <form
        class="add-github-address"
        onsubmit={(e) => {
          e.preventDefault();
          void model.showBranches();
        }}
      >
        <label>
          {t('add-github-address-label')}
          <input
            type="text"
            value={model.address}
            placeholder={t('add-github-address-placeholder')}
            disabled={model.cloneId !== null}
            oninput={(e) => model.typeAddress(e.currentTarget.value)}
          />
        </label>
        <div class="add-row">
          <button type="submit" class={model.found === null ? 'primary' : 'small'} disabled={model.address.trim() === '' || model.cloneId !== null} aria-busy={model.finding}>{t('add-github-show-branches')}</button>
          <button type="button" class="small" disabled={model.cloneId !== null} onclick={() => model.back()}>{t('add-back')}</button>
        </div>
      </form>
      {#if model.githubSignIn}
        <p>{t('add-github-sign-in-line')}</p>
        <div class="add-row"><button type="button" onclick={() => openSettings('sign-ins')}>{t('add-open-settings')}</button></div>
      {/if}
      {#if model.found !== null}
        {@const found = model.found}
        <p>{t('add-github-found', { repository: found.repository })}</p>
        <label>
          {t('add-github-branch-label')}
          <select bind:value={model.branch} disabled={model.cloneId !== null}>
            {#each found.branches as name (name)}
              <option value={name}>{name === found.default_branch ? `${name} ${t('add-github-branch-default')}` : name}</option>
            {/each}
          </select>
        </label>
        {#if found.truncated}<p class="muted small">{t('add-github-branches-truncated')}</p>{/if}
        <p>{t('add-github-destination', { path: model.destination })}</p>
        <div class="add-row">
          {#if model.cloneId === null}
            <button type="button" class="primary" onclick={() => void model.getRepository()}>{t('add-github-get')}</button>
            <button type="button" class="small" onclick={() => void model.chooseCloneFolder()}>{t('add-github-choose-folder')}</button>
          {/if}
        </div>
        {#if model.clone !== null}
          {@const getting = t('add-github-getting', { repository: found.repository, branch: model.branch })}
          <p role="status">{getting}</p>
          <div
            class="add-progress"
            role="progressbar"
            aria-label={getting}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent ?? undefined}
            data-indeterminate={percent === null}
          >
            <span style:inline-size={percent === null ? '30%' : `${percent}%`}></span>
          </div>
          <div class="add-row"><button type="button" class="small" onclick={() => void model.stopClone()}>{t('add-github-stop')}</button></div>
        {/if}
        {#if model.stopped}<p class="muted small" role="status">{t('add-github-stopped')}</p>{/if}
      {/if}
      <ErrorLine error={model.error} onretry={() => void model.showBranches()} onsignin={() => openSettings('sign-ins')} />
    </div>
  {:else if model.step === 'jira' && workspaceId !== null}
    <div class="add-panel">
      <JiraAddDialog {backend} {workspaceId} folder={model.folder} onadded={(link) => model.jiraAdded(link)} onclose={() => model.back()} onopensettings={() => openSettings('jira')} />
    </div>
  {:else if model.step === 'added' && model.added !== null}
    <div class="add-panel">
      <h3>{t('add-added')}</h3>
      <p>{t('add-added-line', { name: model.added.display_name })}</p>
      {#if model.existingPath !== null}<p class="muted small">{t('add-github-existing', { path: model.existingPath })}</p>{/if}
      {#if model.progress !== null && !model.progress.done}
        <p class="muted small" role="status">{t('add-reading', { read: model.progress.read, listed: model.progress.listed })}</p>
      {/if}
      <!-- SM-FA-2: who may use the new folder, for the agents already in the workspace. -->
      {#if workspaceId !== null && addedAgents.length > 0}
        <FolderAccess {backend} {workspaceId} agents={addedAgents} links={[model.added]} by="agent" />
      {/if}
      <div class="add-row">
        <button type="button" onclick={showDocuments}>{t('add-show-documents')}</button>
        <button type="button" onclick={() => model.back()}>{t('add-more')}</button>
      </div>
    </div>
  {/if}
</section>

<style>
  /* Add to this workspace (scenes `newWs`, `addCode`): the prototype's `.libl` rows and `.libd` panel. */
  .add-intro {
    font-size: 16px;
  }
  .add-entry {
    inline-size: 100%;
    min-height: 0;
    text-align: start;
    font-size: 14px;
  }
  .add-entry:hover {
    border-color: var(--color-line-strong);
  }
  .add-entry b {
    font-size: 16px;
  }
  .add-entry .icon-tile {
    padding-block-start: 3px;
  }
  .add-entry .state-label {
    margin-inline-start: auto;
  }
  .add-none {
    margin: 0;
    color: var(--color-text-muted);
  }
  .add-search {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .add-panel {
    background: var(--color-surface);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-lg);
    padding: var(--space-14);
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .add-panel h3 {
    display: flex;
    align-items: center;
    gap: var(--space-06);
    font-size: 16px;
    margin: 0;
  }
  .add-steps {
    margin: 0;
    padding-inline-start: var(--space-24);
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .add-github-address label {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .add-progress {
    block-size: 6px;
    border-radius: var(--radius-lg);
    background: var(--color-line);
    overflow: hidden;
  }
  .add-progress span {
    display: block;
    block-size: 100%;
    background: var(--color-accent);
  }
  .add-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-sm);
  }
</style>
