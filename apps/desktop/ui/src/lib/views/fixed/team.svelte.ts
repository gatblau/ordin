// Team knowledge (ADR-103, ADR-110): the workspace's header and panel, the share and read dialogs, and
// the address split. Three rules on screen: no Git word; the sentence, never the code; what is shared is
// said before the first share. The status is read when the workspace opens and on every
// `workspace_changed` for it, which is how the outcome of a check, get or share reaches the screen.
//
// spec: ordin-desktop/components/ScreensModule#ADR-103
// spec: ordin-desktop/components/ScreensModule#SM-NS-13
import type { AdoptEdit, AdoptItem, AdoptResult, ServiceError, SourceLink, TeamFolderChoice, TeamFolderOffer, TeamKnowledgeStatus, TeamResultsChoice, TeamResultsChoices, TeamSyncStatus, TeamWorkspaceSharePreview } from '../../service-api/types.gen';
import { formatLocale, formatNumber } from '../../format/intl';
import { t } from '../../i18n/fluent';
import { Announcer, type Handle } from './util';

export interface ParsedFolder {
  url: string;
  branch: string;
  path: string;
}

/**
 * Splits a folder's web address as the host shows it (`TeamFolderChoice::NewFolder`), so the person never
 * types a branch: GitHub `https://<host>/<owner>/<name>/tree/<branch>/<path>`, GitLab
 * `https://<host>/<group>/<name>/-/tree/<branch>/<path>`. A branch name containing `/` is read as its first
 * segment (chosen here). Any other text is `null`.
 */
export function splitFolderAddress(text: string): ParsedFolder | null {
  let url: URL;
  try {
    url = new URL(text.trim());
  } catch {
    return null;
  }
  if (url.protocol !== 'https:' || url.username !== '' || url.password !== '') return null;
  const segments = url.pathname.split('/').filter((s) => s !== '');
  const dash = segments.indexOf('-');
  let repoEnd: number;
  if (dash >= 2 && segments[dash + 1] === 'tree') repoEnd = dash;
  else if (segments[2] === 'tree') repoEnd = 2;
  else return null;
  const branch = segments[repoEnd + (dash >= 0 && repoEnd === dash ? 2 : 1)];
  if (branch === undefined || branch === '') return null;
  const rest = segments.slice(repoEnd + (dash >= 0 && repoEnd === dash ? 3 : 2));
  if (repoEnd < 2) return null;
  const repo = segments.slice(0, repoEnd).join('/');
  return { url: `https://${url.host}/${repo}`, branch: decodeURIComponent(branch), path: rest.map(decodeURIComponent).join('/') };
}

/**
 * A repository's own address, as its clone button shows it: `https://<host>/<owner>/<name>(.git)?` or
 * `git@<host>:<owner>/<name>(.git)?`. It names the repository's top folder on its default branch, which the
 * service reads (`branch` empty, SM-TW-RA-1). Any other text is `null`.
 */
// spec: ordin-desktop/components/ScreensModule#SM-TW-RA-1
export function splitRepositoryAddress(text: string): ParsedFolder | null {
  const trimmed = text.trim();
  const ssh = /^git@([A-Za-z0-9.-]+):([^/\s]+)\/([^/\s]+?)(?:\.git)?\/?$/.exec(trimmed);
  if (ssh !== null) return { url: `git@${ssh[1]}:${ssh[2]}/${ssh[3]}`, branch: '', path: '' };
  let url: URL;
  try {
    url = new URL(trimmed);
  } catch {
    return null;
  }
  if (url.protocol !== 'https:' || url.username !== '' || url.password !== '' || url.search !== '' || url.hash !== '') return null;
  const segments = url.pathname.split('/').filter((s) => s !== '');
  if (segments.length !== 2) return null;
  const name = (segments[1] ?? '').replace(/\.git$/, '');
  if (name === '') return null;
  return { url: `https://${url.host}/${segments[0]}/${name}`, branch: '', path: '' };
}

/**
 * The sentence for a `last_error` code of the status. The status carries the code only; the sentences
 * below are the Team Knowledge Service's (SM-CU-10).
 */
export function teamErrorMessage(code: string): { id: string; action: ServiceError['action'] | null } {
  switch (code) {
    case 'TEAM_NOTHING_TO_SHARE':
      return { id: 'team-nothing-to-share', action: null };
    case 'TEAM_REMOTE_UNREACHABLE':
      return { id: 'team-error-unreachable', action: 'try_again' };
    case 'TEAM_SIGN_IN_NEEDED':
      return { id: 'team-error-sign-in', action: 'sign_in_again' };
    case 'TEAM_READ_ONLY':
      return { id: 'team-error-read-only', action: null };
    // spec: ordin-desktop/components/ScreensModule#SM-TW-11
    case 'TEAM_WS_FOLDER_TAKEN':
      return { id: 'team-ws-error-folder-taken', action: null };
    // SM-TW-SY-7: drawn by `ErrorLine` with their owner's sentence.
    // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-7
    case 'TEAM_WS_SYNC_PAUSED':
      return { id: 'error-team-ws-sync-paused', action: null };
    case 'TEAM_WS_FOLDER_TOO_LARGE':
      return { id: 'error-team-ws-folder-too-large', action: null };
    default:
      return { id: 'error-svc-internal', action: 'try_again' };
  }
}

/** The text of a fact or page as the Adopt dialog holds it. */
export interface AdoptText {
  statement: string;
  title: string;
  body: string;
}

/** `edit` for `team_knowledge.adopt`: only the fields the person changed; `null` when none. */
export function adoptEdit(kind: AdoptItem['kind'], was: AdoptText, now: AdoptText): AdoptEdit | null {
  const edit: AdoptEdit = {};
  if (kind === 'fact') {
    if (now.statement !== was.statement) edit.statement = now.statement;
  } else {
    if (now.title !== was.title) edit.title = now.title;
    if (now.body !== was.body) edit.body = now.body;
  }
  return Object.keys(edit).length === 0 ? null : edit;
}

/**
 * SM-TW-SY-2: `last_synced_at` as relative time in the person's locale ("2 min ago"), counted in whole
 * minutes (seconds below a minute), hours and days.
 */
export function syncAgo(at: string, now: number = Date.now()): string {
  const seconds = Math.max(0, Math.round((now - Date.parse(at)) / 1000));
  const format = new Intl.RelativeTimeFormat(formatLocale(), { numeric: 'always', style: 'short' });
  if (seconds < 60) return format.format(-seconds, 'second');
  if (seconds < 3600) return format.format(-Math.floor(seconds / 60), 'minute');
  if (seconds < 86400) return format.format(-Math.floor(seconds / 3600), 'hour');
  return format.format(-Math.floor(seconds / 86400), 'day');
}

/** One status line of SM-TW-SY-2: its message id and arguments. */
export interface SyncLine {
  id: string;
  args: Record<string, string>;
}

/**
 * SM-TW-SY-2 (amended 2026-12-14, SM-TW-SY-13): the one status line drawn from `team_workspace.sync`,
 * shown under the workspace's row in the side tree.
 */
// spec: ordin-desktop/components/ScreensModule#SM-TW-SY-2
export function syncLine(sync: TeamSyncStatus, now: number = Date.now()): SyncLine {
  switch (sync.state) {
    case 'in_step':
      return sync.last_synced_at == null ? { id: 'team-sync-in-step-never', args: {} } : { id: 'team-sync-in-step', args: { ago: syncAgo(sync.last_synced_at, now) } };
    case 'syncing':
      return { id: 'team-sync-syncing', args: {} };
    case 'waiting_for_network':
      return { id: 'team-sync-waiting-network', args: {} };
    case 'paused':
      return { id: 'team-sync-paused', args: {} };
    // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-14
    case 'push_refused':
      return { id: 'team-sync-push-refused', args: {} };
    case 'read_only':
      return { id: 'team-sync-read-only', args: {} };
    case 'needs_approval':
      return { id: 'team-sync-needs-approval', args: {} };
    case 'sign_in_needed':
      return { id: 'team-sync-sign-in', args: {} };
  }
}

/** SM-TW-SY-4 / SM-TW-SY-5: a folder's size in the person's locale (kB, MB or GB, one decimal at most). */
export function folderSize(bytes: number): string {
  const [value, unit] = bytes >= 1e9 ? [bytes / 1e9, 'gigabyte'] : bytes >= 1e6 ? [bytes / 1e6, 'megabyte'] : [bytes / 1e3, 'kilobyte'];
  return formatNumber(value, { style: 'unit', unit, unitDisplay: 'short', maximumFractionDigits: 1 });
}

/** SM-TW-SY-4 / SM-TW-SY-5: `team-ws-copy-folder-size` of one offered folder. */
export function folderSizeLine(folder: TeamFolderOffer): string {
  return t('team-ws-copy-folder-size', { files: folder.files, size: folderSize(folder.total_bytes) });
}

/** What a finished share or get carried, for `team-share-outcome` and `team-get-outcome`. */
export interface TeamOutcome {
  kind: 'share' | 'get';
  facts: number;
  pages: number;
}

/**
 * The line a finished share or get leaves, from `last_share` or `last_get` of the status that arrives
 * with `busy` cleared; `null` while the command runs, when it failed, when the report did not change
 * (`before` is the report's text when the command was sent) or when it counts no new or changed item.
 * Removed items are on the approval card only.
 */
// spec: ordin-desktop/components/ScreensModule#SM-TK-3
export function teamOutcome(kind: TeamOutcome['kind'], before: string, status: TeamKnowledgeStatus): TeamOutcome | null {
  if (status.busy != null || status.last_error) return null;
  const report = kind === 'share' ? status.last_share : status.last_get;
  if (report == null || JSON.stringify(report) === before) return null;
  const facts = report.counts.new_facts + report.counts.changed_facts;
  const pages = report.counts.new_pages + report.counts.changed_pages;
  return facts + pages === 0 ? null : { kind, facts, pages };
}

export class TeamController {
  status = $state.raw<TeamKnowledgeStatus | null>(null);
  candidates = $state.raw<SourceLink[]>([]);
  error = $state.raw<ServiceError | null>(null);
  /** SM-TK-3: what the person's latest share or get carried, once it has finished. */
  outcome = $state.raw<TeamOutcome | null>(null);
  /** The share or get the person started, waiting for the status that ends it. */
  #pending: { kind: TeamOutcome['kind']; before: string } | null = null;
  /** The command a Try again re-sends. */
  retry: (() => Promise<void>) | null = null;
  readonly announcer = new Announcer();
  readonly #handle: Handle;
  readonly workspaceId: string;

  constructor(handle: Handle, workspaceId: string) {
    this.#handle = handle;
    this.workspaceId = workspaceId;
  }

  get busy(): boolean {
    return this.status?.busy != null;
  }
  get bound(): boolean {
    return this.status?.binding != null;
  }
  /** Adopt is offered only when the workspace has an own folder with read-write access (step 6). */
  get canAdopt(): boolean {
    return this.status?.binding?.access === 'read_write';
  }
  /** The own folder's name as `team-adopt` and `team-adopt-title` take it: the header line, else the folder. */
  get ownFolderName(): string {
    return this.status?.header_line ?? this.status?.binding?.folder ?? '';
  }

  /** Whether the architecture of the workspace is shared with it; `null` when it shows none. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-74
  async architectureGoes(): Promise<boolean | null> {
    const at = { workspace_id: this.workspaceId };
    const [functions, used, all] = await Promise.all([this.#handle.call('workspaces.functions', at), this.#handle.call('register.workspace', at), this.#handle.call('register.list', {})]);
    if (functions.kind !== 'ok' || used.kind !== 'ok' || all.kind !== 'ok') return null;
    const one = all.result.find((r) => r.id === used.result.main?.id);
    if (one === undefined || !functions.result.some((f) => f.function === 'architecture' && f.shown)) return null;
    return one.main_of.length === 1 && one.shared == null && one.team == null;
  }

  async load(): Promise<void> {
    const out = await this.#handle.call('team_knowledge.status', { ws: this.workspaceId });
    if (out.kind === 'ok') this.#take(out.result);
    else this.error = out.error;
  }

  /** Keeps a status and, once a pending share or get has finished, the line it leaves (SM-TK-3). */
  #take(status: TeamKnowledgeStatus): void {
    this.status = status;
    if (this.#pending === null || status.busy != null) return;
    const { kind, before } = this.#pending;
    this.#pending = null;
    this.outcome = teamOutcome(kind, before, status);
    if (this.outcome !== null) {
      this.announcer.say(t(kind === 'share' ? 'team-share-outcome' : 'team-get-outcome', { facts: this.outcome.facts, pages: this.outcome.pages }));
    }
  }

  /** Remembers the report a share or get will replace, so only its own outcome is said. */
  #expect(kind: TeamOutcome['kind']): void {
    const report = kind === 'share' ? this.status?.last_share : this.status?.last_get;
    this.#pending = { kind, before: JSON.stringify(report ?? null) };
    this.outcome = null;
  }

  async loadCandidates(): Promise<void> {
    const out = await this.#handle.call('team_knowledge.candidate_links', { ws: this.workspaceId });
    if (out.kind === 'ok') this.candidates = out.result;
  }

  /** The command answers at once with the status (`busy` set); the screen waits for `workspace_changed`. */
  async #send(run: () => Promise<{ kind: 'ok'; result: TeamKnowledgeStatus } | { kind: 'error'; error: ServiceError }>): Promise<boolean> {
    const out = await run();
    if (out.kind === 'error') {
      this.error = out.error;
      this.retry = async () => void (await this.#send(run));
      this.#pending = null;
      return false;
    }
    this.error = null;
    this.#take(out.result);
    return true;
  }

  addReadFolder(choice: TeamFolderChoice): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.add_read_folder', { ws: this.workspaceId, choice }));
  }
  /** A get of the own folder ends in `team-get-outcome` (SM-TK-3); `last_get` reports the own folder only. */
  get(folderId?: string): Promise<boolean> {
    if (folderId === undefined) this.#expect('get');
    return this.#send(() => this.#handle.call('team_knowledge.get', { ws: this.workspaceId, ...(folderId === undefined ? {} : { folder_id: folderId }) }));
  }
  /** A share ends in `team-share-outcome` once its card is raised (SM-TK-3). */
  share(): Promise<boolean> {
    this.#expect('share');
    return this.#send(() => this.#handle.call('team_knowledge.share', { ws: this.workspaceId }));
  }
  checkNow(): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.check_now', { ws: this.workspaceId }));
  }
  stopReading(folderId: string): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.stop_reading', { ws: this.workspaceId, folder_id: folderId }));
  }

  /** The recall check answers at once with the status (`busy` = `checking_recall`); `workspace_changed` brings the result. */
  checkRecall(): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.check_recall', { ws: this.workspaceId }));
  }

  /** Saves one description of the own folder; an emptied field sends `text: null` (SM-NS-13, step 4). */
  setDescription(path: string, text: string): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.set_description', { ws: this.workspaceId, path, text: text === '' ? null : text }));
  }

  /**
   * **Adopt** (and **Adopt again** with `again`): `edit` carries only the fields the person changed, none
   * giving `null`. A refusal is returned to the dialog, which keeps the text.
   */
  async adopt(item: AdoptItem, edit: AdoptEdit | null, again = false): Promise<{ ok: true; result: AdoptResult } | { ok: false; error: ServiceError }> {
    const input = { ws: this.workspaceId, item, edit };
    const out = await (again ? this.#handle.call('team_knowledge.adopt_again', input) : this.#handle.call('team_knowledge.adopt', input));
    if (out.kind === 'error') return { ok: false, error: out.error };
    this.announcer.say(t('team-adopted'));
    return { ok: true, result: out.result };
  }

  /** **Keep as it is**. */
  async keepAsIs(item: AdoptItem): Promise<boolean> {
    const out = await this.#handle.call('team_knowledge.keep_as_is', { ws: this.workspaceId, item });
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    this.error = null;
    return true;
  }

  /** SM-TW-2: what the share dialog (the tree's **Share**, SM-TW-13) would share for `choice`; a refusal is kept for the dialog. */
  // spec: ordin-desktop/components/ScreensModule#SM-TW-2
  async sharePreview(choice: TeamFolderChoice): Promise<TeamWorkspaceSharePreview | null> {
    const out = await this.#handle.call('team_knowledge.workspace_share_preview', { ws: this.workspaceId, choice });
    if (out.kind === 'error') {
      this.error = out.error;
      this.retry = async () => void (await this.sharePreview(choice));
      return null;
    }
    this.error = null;
    return out.result;
  }

  /**
   * **Share** of the share dialog: answers at once with `busy: sharing`; the card arrives in *Needs you*.
   * `copyFolders` holds the local folders the person checked (SM-TW-SY-4).
   */
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-4
  shareWorkspace(choice: TeamFolderChoice, results: TeamResultsChoice, copyFolders: string[] = []): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.share_workspace', { ws: this.workspaceId, choice, results, copy_folders: copyFolders }));
  }

  /** SM-TW-SY-1 **Sync with the team now**. */
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-1
  syncNow(): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.sync_now', { ws: this.workspaceId }));
  }
  /** SM-TW-SY-3 **Pause syncing**; no confirmation, **Resume syncing** undoes it. */
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-3
  pauseSync(): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.pause_sync', { ws: this.workspaceId }));
  }
  /** SM-TW-SY-3 **Resume syncing**. */
  resumeSync(): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.resume_sync', { ws: this.workspaceId }));
  }
  /** SM-TW-SY-2 **Keep in step with the team…**: raises the standing card in *Needs you*. */
  keepInStep(): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.keep_in_step', { ws: this.workspaceId }));
  }
  /** SM-TW-SY-5 **Copy to the team folder** (`copy: true`) or **Keep on this computer** (`copy: false`). */
  // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-5
  copyFolder(sourceLinkId: string, copy: boolean): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.copy_folder', { ws: this.workspaceId, source_link_id: sourceLinkId, copy }));
  }

  /**
   * SM-TW-5 **Change…** (amended January 2026, the user's decision): where results may be saved and
   * where they are saved now, read from `team_knowledge.results_choices` — the share preview refuses a
   * team workspace. A refusal is kept for the dialog.
   */
  // spec: ordin-desktop/components/ScreensModule#SM-TW-5
  async resultsChoices(): Promise<TeamResultsChoices | null> {
    const out = await this.#handle.call('team_knowledge.results_choices', { ws: this.workspaceId });
    if (out.kind === 'error') {
      this.error = out.error;
      this.retry = async () => void (await this.resultsChoices());
      return null;
    }
    this.error = null;
    return out.result;
  }

  /** SM-TW-5 **Change…**: where results are saved, shared at the next share as a workspace change. */
  // spec: ordin-desktop/components/ScreensModule#SM-TW-5
  setResultsPlace(results: TeamResultsChoice): Promise<boolean> {
    return this.#send(() => this.#handle.call('team_knowledge.set_results_place', { ws: this.workspaceId, results }));
  }

  /** SM-TW-10 **Leave the team workspace**, after the confirmation; `team-ws-left` is announced. */
  // spec: ordin-desktop/components/ScreensModule#SM-TW-10
  async leaveWorkspace(): Promise<boolean> {
    const out = await this.#handle.call('team_knowledge.leave_workspace', { ws: this.workspaceId });
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    this.error = null;
    this.announcer.say(t('team-ws-left'));
    await this.load();
    return true;
  }

  /** Stop sharing, after the confirmation. */
  async turnOff(): Promise<boolean> {
    const out = await this.#handle.call('team_knowledge.turn_off', { ws: this.workspaceId });
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    this.error = null;
    await this.load();
    return true;
  }
}
