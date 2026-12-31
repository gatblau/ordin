// SM-TW-SY-16: a team workspace's documents folders in its Documents group, and the line that says a
// linked local folder became part of the team workspace. Read from `team_knowledge.status`; a line the
// person dismisses is remembered in browser storage on this computer, or until the window is reloaded
// when storage cannot be used.
//
// spec: ordin-desktop/components/ScreensModule#SM-TW-SY-16
import { t } from '../i18n/fluent';
import type { TeamDocumentsFolderView, TeamFolderCopied } from '../service-api/types.gen';
import type { Handle } from '../views/fixed/util';

/** The browser storage key that holds the dismissed lines, as `{workspace_id}:{key}` entries. */
export const DISMISSED_KEY = 'ordin.team-docs-folder-dismissed';

/** Dismissed lines kept for this window when browser storage cannot be used. */
const dismissedHere = new Set<string>();

function readDismissed(): Set<string> {
  const out = new Set(dismissedHere);
  try {
    const raw = globalThis.localStorage?.getItem(DISMISSED_KEY);
    const parsed: unknown = raw == null ? [] : JSON.parse(raw);
    if (Array.isArray(parsed)) for (const entry of parsed) if (typeof entry === 'string') out.add(entry);
  } catch {
    // Storage unreadable: the lines dismissed in this window are still away.
  }
  return out;
}

function writeDismissed(all: Set<string>): void {
  try {
    globalThis.localStorage?.setItem(DISMISSED_KEY, JSON.stringify([...all]));
  } catch {
    // Storage unwritable: the line stays away until the window is reloaded.
  }
}

/** SM-TW-SY-16 item 2: the words of one line. */
export function joinedLine(copied: Pick<TeamFolderCopied, 'name' | 'left_here'>): string {
  const joined = t('team-docs-folder-joined', { name: copied.name });
  return copied.left_here > 0 ? `${joined} ${t('team-docs-folder-left-here', { count: copied.left_here })}` : joined;
}

export class TeamDocuments {
  folders = $state.raw<TeamDocumentsFolderView[]>([]);
  copied = $state.raw<TeamFolderCopied[]>([]);
  #dismissed = $state.raw<Set<string>>(new Set());
  readonly #handle: Pick<Handle, 'call'>;
  readonly workspaceId: string;

  constructor(handle: Pick<Handle, 'call'>, workspaceId: string) {
    this.#handle = handle;
    this.workspaceId = workspaceId;
  }

  /** SM-TW-SY-16 item 3: nothing is drawn without a team workspace or when the status is an error. */
  async load(): Promise<void> {
    const out = await this.#handle.call('team_knowledge.status', { ws: this.workspaceId });
    const team = out.kind === 'ok' ? (out.result.team_workspace ?? null) : null;
    this.folders = team?.documents_folders ?? [];
    this.copied = team?.folders_copied ?? [];
    this.#dismissed = readDismissed();
  }

  /** The lines still to show: copied folders this computer has not dismissed. */
  get lines(): TeamFolderCopied[] {
    return this.copied.filter((c) => !this.#dismissed.has(`${this.workspaceId}:${c.key}`));
  }

  /** SM-TW-SY-16 item 2: **Dismiss** puts one line away on this computer; no command is sent. */
  dismiss(key: string): void {
    const entry = `${this.workspaceId}:${key}`;
    dismissedHere.add(entry);
    const all = readDismissed();
    all.add(entry);
    writeDismissed(all);
    this.#dismissed = all;
  }
}
