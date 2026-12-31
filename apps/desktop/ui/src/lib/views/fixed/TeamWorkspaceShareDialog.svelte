<script lang="ts">
  // The share dialog (SM-TW-2), opened by the tree's **Share** (SM-TW-13) or by **Share the whole
  // workspace** (SM-TW-14): what is shared is said before it is shared. Step one is the folder: the
  // workspace's own team folder when it already shares knowledge (shown as `team-header`, not
  // changeable, and upgraded in place), otherwise a repository's address (SM-TW-RA-2). Choosing one sends
  // `team_knowledge.workspace_share_preview`; the places, what stays here, the agents and their access, the
  // knowledge and the results place are drawn before **Share** is offered. With `resultsOnly` the dialog
  // is **Change…** of the panel (SM-TW-5): the results radio buttons alone, read from
  // `team_knowledge.results_choices` with the current place checked, and sent with `set_results_place`.
  // A refusal stays in the dialog through `ErrorLine`. **Cancel** is first in focus; Escape is **Cancel**.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-TW-2
  // spec: ordin-desktop/components/ScreensModule#SM-TW-5
  //
  // SM-TW-SY-4: each of the preview's `local_folders` is one row under *Stays on this computer*, with an
  // unchecked box; **Share** sends the checked ids as `copy_folders`.
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-4
  // spec: ordin-desktop/components/ScreensModule#SM-TW-RA-2
  import { onMount } from 'svelte';

  import { formatList } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import type { TeamFolderChoice, TeamResultsChoice, TeamResultsChoices, TeamWorkspaceSharePreview } from '../../service-api/types.gen';
  import { focusableIn, trapIndex } from '../../shell/focus';
  import ErrorLine from '../ErrorLine.svelte';
  // spec: ordin-desktop/components/ScreensModule#SM-IB-1
  import SaveButtons from '../SaveButtons.svelte';
  import { folderSizeLine, splitRepositoryAddress, type ParsedFolder, type TeamController } from './team.svelte';
  import { accessPhrase } from './team-workspace.svelte';
  import { teamChoice, teamKey, teamLine, teamsOnServers, type TeamOnServer } from './team-servers.svelte';
  import { appOrNull } from './util';

  interface Props {
    controller: TeamController;
    /** The workspace's name (`team-ws-share-title`). */
    workspaceName: string;
    /** **Change…** of the panel: the results radio buttons alone (SM-TW-5). */
    resultsOnly?: boolean;
    /** Opens Settings › Sign-ins (the `sign_in_again` action of `TEAM_SIGN_IN_NEEDED`). */
    onsignin?: () => void;
    onclose: () => void;
  }
  let { controller: c, workspaceName, resultsOnly = false, onsignin, onclose }: Props = $props();

  const headingId = `team-ws-share-${Math.random().toString(36).slice(2, 10)}`;
  let root = $state<HTMLElement | null>(null);
  let heading = $state<HTMLElement | null>(null);
  let cancelButton = $state<HTMLElement | null>(null);
  let opener: Element | null = null;

  let address = $state('');
  let addressInvalid = $state(false);
  let looking = $state(false);
  let typed: ReturnType<typeof setTimeout> | undefined;
  let choice = $state.raw<TeamFolderChoice | null>(null);
  let preview = $state.raw<TeamWorkspaceSharePreview | null>(null);
  let resultsChoices = $state.raw<TeamResultsChoices | null>(null);
  let resultsAt = $state(0);
  let busy = $state(false);
  // spec: ordin-desktop/components/ScreensModule#SM-RG-74
  let architecture = $state<boolean | null>(null);
  /** SM-TW-SY-4: the local folders the person checked, by their link's id. */
  let copying = $state<Record<string, boolean>>({});

  // SM-TSV-1: with a team server connected, the dialog asks first how the workspace is shared.
  // spec: ordin-desktop/components/ScreensModule#SM-TSV-1
  const app = appOrNull();
  let teams = $state.raw<TeamOnServer[]>([]);
  let through = $state<'repository' | 'server'>('repository');
  let pickedTeam = $state('');

  function goThrough(next: 'repository' | 'server'): void {
    through = next;
    choice = null;
    preview = null;
    clearTimeout(typed);
    address = '';
    addressInvalid = false;
    pickedTeam = '';
    c.error = null;
    const only = teams.length === 1 ? teams[0] : undefined;
    if (next === 'server' && only !== undefined) pickTeam(teamKey(only));
  }

  function pickTeam(value: string): void {
    pickedTeam = value;
    const team = teams.find((x) => teamKey(x) === value);
    if (team !== undefined) void previewFor(teamChoice(team));
  }

  // The workspace already shares knowledge: its own folder is the folder, shown and not changeable; the
  // own binding's link names it (TeamKnowledgeService.md TW-A step 2: "a `Link` to the bound link").
  // spec: ordin-desktop/components/TeamKnowledgeService#TW-A
  const ownLink = $derived(c.status?.binding?.source_link_id ?? null);
  const ownFolderName = $derived(c.status?.header_line ?? c.status?.binding?.folder ?? '');
  const options = $derived(resultsOnly ? (resultsChoices?.choices ?? null) : (preview?.results_choices ?? null));
  const chosen = $derived(options?.[resultsAt] ?? null);

  function same(a: TeamResultsChoice, b: TeamResultsChoice): boolean {
    if (a.kind === 'team_folder' || b.kind === 'team_folder') return a.kind === b.kind;
    return a.source_link_id === b.source_link_id;
  }

  onMount(() => {
    opener = document.activeElement;
    cancelButton?.focus();
    c.error = null;
    if (!resultsOnly) void c.architectureGoes().then((goes) => (architecture = goes));
    if (resultsOnly) void loadChoices();
    else if (ownLink !== null) void previewFor({ kind: 'link', source_link_id: ownLink });
    else {
      // A team the person can only read cannot take a workspace.
      if (app !== null) void teamsOnServers(app.stores.all()).then((all) => (teams = all.filter((x) => x.role !== 'reader')));
    }
    return () => {
      clearTimeout(typed);
      if (opener instanceof HTMLElement) opener.focus();
    };
  });

  /** **Change…**: the choices with the current place checked (`current` absent → the first). */
  async function loadChoices(): Promise<void> {
    resultsChoices = null;
    const read = await c.resultsChoices();
    const current = read?.current ?? null;
    const at = current === null ? -1 : (read?.choices.findIndex((o) => same(o.choice, current)) ?? -1);
    resultsAt = at < 0 ? 0 : at;
    resultsChoices = read;
  }

  async function previewFor(next: TeamFolderChoice): Promise<void> {
    choice = next;
    preview = null;
    resultsAt = 0;
    copying = {};
    looking = true;
    const got = await c.sharePreview(next);
    // Another place was given meanwhile: its own answer counts.
    if (choice !== next) return;
    looking = false;
    preview = got;
  }

  /** The repository is looked at once its address is whole: a moment after the last key, or on leaving the field. */
  function look(parsed: ParsedFolder): void {
    if (choice?.kind === 'new_folder' && choice.url === parsed.url && (looking || preview !== null)) return;
    void previewFor({ kind: 'new_folder', url: parsed.url, branch: parsed.branch, path: parsed.path });
  }

  function addressTyped(): void {
    clearTimeout(typed);
    addressInvalid = false;
    c.error = null;
    const parsed = splitRepositoryAddress(address);
    if (choice?.kind === 'new_folder' && choice.url !== parsed?.url) {
      choice = null;
      preview = null;
      looking = false;
    }
    if (parsed !== null) typed = setTimeout(() => look(parsed), 600);
  }

  function addressChosen(): void {
    clearTimeout(typed);
    if (address.trim() === '') return;
    const parsed = splitRepositoryAddress(address);
    addressInvalid = parsed === null;
    if (parsed !== null) look(parsed);
  }

  async function submit(): Promise<void> {
    if (busy || chosen === null || (!resultsOnly && choice === null)) return;
    busy = true;
    const ok = resultsOnly || choice === null ? await c.setResultsPlace(chosen.choice) : await c.shareWorkspace(
            choice,
            chosen.choice,
            (preview?.local_folders ?? []).filter((f) => !f.folder_too_large && copying[f.source_link_id] === true).map((f) => f.source_link_id),
          );
    busy = false;
    if (ok) onclose();
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') {
      event.preventDefault();
      onclose();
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
      if (!resultsOnly) void submit();
    }}
  >
    <h2 id={headingId} bind:this={heading} tabindex="-1">{resultsOnly ? t('team-ws-results-label') : t('team-ws-share-title', { workspace: workspaceName })}</h2>

    {#if !resultsOnly}
      {#if ownLink !== null}
        <p class="team-header">{t('team-header', { folder: ownFolderName })}</p>
      {:else}
        {#if teams.length > 0}
          <fieldset class="results">
            <legend>{t('team-ws-share-through')}</legend>
            <label class="radio">
              <input type="radio" name="{headingId}-through" checked={through === 'repository'} onchange={() => goThrough('repository')} />
              {t('team-ws-share-through-repository')}
            </label>
            <label class="radio">
              <input type="radio" name="{headingId}-through" checked={through === 'server'} onchange={() => goThrough('server')} />
              {t('team-ws-share-through-server')}
            </label>
          </fieldset>
        {/if}
        {#if through === 'server'}
        <label>
          {t('team-ws-pick-team')}
          <select value={pickedTeam} onchange={(e) => pickTeam(e.currentTarget.value)}>
            <option value=""></option>
            {#each teams as team (teamKey(team))}<option value={teamKey(team)}>{teamLine(team)}</option>{/each}
          </select>
        </label>
        {:else}
        <label>
          {t('team-ws-share-address')}
          <input
            type="text"
            bind:value={address}
            oninput={addressTyped}
            onchange={addressChosen}
            aria-invalid={addressInvalid}
            aria-describedby="{headingId}-hint{addressInvalid ? ` ${headingId}-invalid` : ''}"
          />
        </label>
        <p id="{headingId}-hint">{t('team-ws-share-address-hint')}</p>
        {#if addressInvalid}<p id="{headingId}-invalid">{t('team-ws-share-address-invalid')}</p>{/if}
        {/if}
      {/if}
    {/if}

    {#if options !== null}
      <fieldset class="results">
        <legend>{t('team-ws-results-label')}</legend>
        {#each options as option, i (i)}
          <label class="radio">
            <input type="radio" name="{headingId}-results" value={i} checked={resultsAt === i} onchange={() => (resultsAt = i)} />
            {option.choice.kind === 'team_folder' ? t('team-ws-results-team-folder') : option.name}
          </label>
        {/each}
      </fieldset>

      {#if !resultsOnly && preview !== null}
        <div class="preview">
          {#if preview.places.length > 0}
            <p>{t('team-ws-preview-places', { places: formatList(preview.places.map((p) => p.display_name)) })}</p>
          {:else}
            <p>{t('team-ws-preview-no-places')}</p>
          {/if}
          {#if preview.stays_here.length > 0}
            <p>{t('team-ws-preview-stays', { names: formatList(preview.stays_here) })}</p>
          {/if}
          <!-- SM-TW-SY-4: local folders that can be copied for the team, each unchecked. -->
          {#each preview.local_folders as folder (folder.source_link_id)}
            <div class="local-folder">
              {#if folder.folder_too_large}
                <p>{t('team-ws-copy-folder-too-large', { folder: folder.display_name })}</p>
              {:else}
                <label class="radio">
                  <input type="checkbox" bind:checked={copying[folder.source_link_id]} />
                  {t('team-ws-copy-folder', { folder: folder.display_name })} · {folderSizeLine(folder)}
                </label>
                {#if folder.too_large_count > 0}
                  <details>
                    <summary>{t('team-ws-copy-folder-some-stay', { count: folder.too_large_count })}</summary>
                    <ul>
                      {#each folder.too_large_files.slice(0, 20) as file (file)}<li>{file}</li>{/each}
                    </ul>
                  </details>
                {/if}
              {/if}
            </div>
          {/each}
          <h3>{t('team-ws-preview-agents')}</h3>
          <ul>
            {#each preview.agents as agent (agent.key)}
              <li>{t('team-ws-agent-access', { agent: agent.name, access: accessPhrase(agent.access) })}</li>
            {/each}
          </ul>
          <p>{t('team-ws-preview-knowledge', { facts: preview.knowledge.new_facts, pages: preview.knowledge.new_pages })}</p>
          {#if architecture !== null && choice?.kind !== 'team_server'}<p>{t(architecture ? 'team-ws-preview-architecture' : 'team-ws-preview-architecture-not')}</p>{/if}
          {#if chosen !== null}<p>{t('team-ws-preview-results', { place: chosen.name })}</p>{/if}
          {#if choice?.kind === 'team_server'}
            <p>{t('team-ws-share-intro-server')}</p>
          {:else}
            <p>{t('team-ws-share-intro')}</p>
            <p>{t('team-share-dialog-history')}</p>
          {/if}
        </div>
      {/if}
    {/if}

    <p role="status">{looking ? t('team-ws-share-looking') : ''}</p>
    <ErrorLine error={c.error} onretry={() => void c.retry?.()} {onsignin} />

    <div class="dialog-buttons">
      {#if resultsOnly}
        <SaveButtons bind:cancelButton verb={t('engineering-save')} blocked={options === null || chosen === null} onsave={submit} oncancel={onclose} />
      {:else}
        <button type="button" bind:this={cancelButton} onclick={onclose}>{t('confirm-cancel')}</button>
        <button type="submit" class="go" disabled={busy || options === null || chosen === null}>{t('team-ws-share-verb')}</button>
      {/if}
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
  .team-ws-dialog label.radio {
    flex-direction: row;
    align-items: center;
  }
  .results {
    border: 0;
    padding: 0;
    margin: 0;
  }
  .preview p,
  .preview ul {
    margin: var(--space-04) 0;
  }
  .preview h3 {
    margin: var(--space-06) 0 0;
    font-size: 13px;
  }
</style>
