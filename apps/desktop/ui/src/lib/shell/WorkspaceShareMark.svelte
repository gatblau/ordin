<script lang="ts">
  // The sharing parts of a workspace's row in the tree (SM-TW-13, amended January 2026, user decision;
  // Approved by the user January 2026). The row holds no share control: **Share with your team…**,
  // **Shared with your team** and **Leave the team workspace** live in the row's ⋯ menu (WorkspaceTree.svelte).
  // This part reads the status when the row is drawn and on every `workspace_changed` for the workspace,
  // draws a team workspace's small team icon (not a control; its accessible name `tree-shared`), the card
  // **Shared with your team** opens, and the dialogs the menu opens.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-TW-13
  // spec: ordin-desktop/components/ScreensModule#SM-TW-12
  //
  // SM-TW-SY-13 (2026-12-14, decision 113): a team workspace's one sync status line is drawn here, under
  // its row, and nowhere else; with the action its state offers (Turn on syncing, Open the review, Sign in).
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-13
  import { onMount } from 'svelte';
  import { t } from '../i18n/fluent';
  import Icon from '../icons/Icon.svelte';
  import type { BackendState } from '../store/backend-state.svelte';
  import ConfirmDialog from '../views/ConfirmDialog.svelte';
  import ErrorLine from '../views/ErrorLine.svelte';
  import TeamWorkspaceShareDialog from '../views/fixed/TeamWorkspaceShareDialog.svelte';
  import { answers } from '../backend/groups';
  import { getApp } from './context';
  import { openScreen } from './open-item';
  import { makeKey, SCREEN_IDS } from './screens';
  import { sharingOffered, type WorkspaceShare } from './workspace-share.svelte';
  import { syncLine } from '../views/fixed/team.svelte';
  import { carrierLine } from '../views/fixed/team-servers.svelte';
  import MoveTeamWorkspaceDialog from '../views/fixed/MoveTeamWorkspaceDialog.svelte';

  interface Props {
    backend: BackendState;
    share: WorkspaceShare;
    /** The workspace's name, for the dialogs' titles. */
    workspaceName: string;
    /** Where the card and the dialogs are drawn: `mark` on the row, `panels` below it. */
    part: 'mark' | 'panels';
  }
  let { backend, share, workspaceName, part }: Props = $props();

  const app = getApp();
  const offered = $derived(sharingOffered(backend));
  const revision = $derived(backend.workspaceRevision(share.controller.workspaceId));
  const c = $derived(share.controller);

  // SM-TW-SY-2: the relative time is drawn again every 60 s.
  let now = $state(Date.now());
  onMount(() => {
    const timer = setInterval(() => (now = Date.now()), 60_000);
    return () => clearInterval(timer);
  });
  const teamSync = $derived(share.syncs ? (c.status?.team_workspace?.sync ?? null) : null);
  const line = $derived(teamSync !== null ? syncLine(teamSync, now) : null);

  // Read when the row is drawn (or the groups arrive) and again on every `workspace_changed` for it.
  $effect(() => {
    if (part !== 'mark') return;
    void revision;
    if (offered) void c.load();
  });
</script>

{#if offered && part === 'mark'}
  {#if share.shared}
    <span class="team-mark" role="img" aria-label={t('tree-shared')} title={t('tree-shared')}><Icon name="crew" size="small" /></span>
  {/if}
  <span class="visually-hidden" aria-live="polite" role="status">{c.announcer.text}</span>
{:else if offered && part === 'panels'}
  {#if line !== null && teamSync !== null}
    <p class="sync-line" role="status" data-testid="workspace-sync-line">
      {t(line.id, line.args)}
      {#if teamSync.state === 'needs_approval' && answers(backend, 'team_knowledge.keep_in_step')}
        <button type="button" class="link" onclick={() => void c.keepInStep()}>{t('team-sync-keep-in-step')}</button>
      {:else if teamSync.state === 'sign_in_needed'}
        <button type="button" class="link" onclick={() => openScreen(app, app.local.id, null, makeKey(SCREEN_IDS.settings, 'sign-ins'))}>{t('error-sign-in-again')}</button>
      {/if}
    </p>
  {/if}
  {#if share.showing && share.shared}
    <div class="shared-card" role="group" aria-label={t('tree-shared')} tabindex="-1" onkeydown={(e) => { if (e.key === 'Escape') share.showing = false; }}>
      <p>{t('team-ws-header', { folder: share.folder })}</p>
      <p>{t('team-ws-shared-with', { folder: share.folder })}</p>
      <!-- spec: ordin-desktop/components/ScreensModule#SM-TSV-2
      -->
      {#if share.carrier !== null}<p data-testid="team-ws-carrier">{carrierLine(share.carrier)}</p>{/if}
    </div>
  {/if}
  {#if share.sharing}
    <TeamWorkspaceShareDialog
      controller={c}
      {workspaceName}
      onsignin={() => openScreen(app, app.local.id, null, makeKey(SCREEN_IDS.settings, 'sign-ins'))}
      onclose={() => (share.sharing = false)}
    />
  {/if}
  {#if share.moving !== null}
    <MoveTeamWorkspaceDialog
      handle={backend.handle}
      workspaceId={c.workspaceId}
      {workspaceName}
      to={share.moving}
      teams={share.teams}
      onmoved={() => {
        c.announcer.say(t('team-ws-moved'));
        void c.load().then(() => share.loadCarrier(app.stores.all()));
      }}
      onsignin={() => openScreen(app, app.local.id, null, makeKey(SCREEN_IDS.settings, 'sign-ins'))}
      onclose={() => (share.moving = null)}
    />
  {/if}
  {#if share.leaving}
    <ConfirmDialog
      title={t('team-ws-leave-title', { workspace: workspaceName })}
      body={t('team-ws-leave-body')}
      verb={t('team-ws-leave-verb')}
      initialFocus="cancel"
      onconfirm={() => void c.leaveWorkspace().then((ok) => ok && (share.leaving = false))}
      oncancel={() => {
        c.error = null;
        share.leaving = false;
      }}
    >
      <ErrorLine error={c.error} />
    </ConfirmDialog>
  {/if}
{/if}

<style>
  .team-mark {
    display: inline-flex;
    flex: none;
    color: var(--color-text-muted);
  }
  .sync-line {
    margin: 0;
    padding: 0 var(--space-10) var(--space-04);
    padding-inline-start: calc(2px + 18px + 5px + 22px);
    font-size: 12px;
    color: var(--color-text-muted);
  }
  button.link {
    border: none;
    background: none;
    color: var(--color-accent);
    text-decoration: underline;
    padding: 0;
    margin-inline-start: var(--space-04);
    font: inherit;
  }
  .shared-card {
    padding: var(--space-04) var(--space-10);
    padding-inline-start: calc(2px + 18px + 5px + 22px);
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .shared-card p {
    margin: var(--space-04) 0;
  }
</style>
