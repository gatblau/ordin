// Documents by where they live, under a workspace's Documents row (SM-RL-1), and removing one of those
// links (SM-RL-2). `workspaces.links` is read when the row is first opened and again on each
// `workspace_changed` for the workspace while it is open; `proposed` links are not drawn.
//
// spec: ordin-desktop/components/ScreensModule#SM-RL-1
// spec: ordin-desktop/components/ScreensModule#SM-RL-2
//
// SM-CL-7: a copy Ordin downloaded offers to keep it or move it to the bin.
import type { BackendHandle } from '../../backend/backend';
import type { IconName } from '../../icons/sprite';
import type { CloneRemovalFacts, ServiceError, SourceLink, SourceLinkKind } from '../../service-api/types.gen';

/** The order of the kinds under Documents: SharePoint, Confluence, This computer, code repositories, Jira. */
const KIND_ORDER: readonly SourceLinkKind[] = ['sharepoint_location', 'confluence_location', 'local_folder', 'git_repository_folder', 'jira_issue'];

/** Each kind's icon (V8: where documents live is the origin's icon, tinted; code `i-code`; Jira `i-task`). */
export const LINK_KIND_ICON: Readonly<Partial<Record<SourceLinkKind, { icon: IconName; tint?: string }>>> = {
  sharepoint_location: { icon: 'sp', tint: 'sharepoint' },
  confluence_location: { icon: 'cf', tint: 'confluence' },
  local_folder: { icon: 'lc', tint: 'local' },
  git_repository_folder: { icon: 'code' },
  jira_issue: { icon: 'task' },
};

/** The active links in the tree's order, grouped by kind; a kind the tree does not draw is left out. */
export function orderedLinks(links: readonly SourceLink[]): SourceLink[] {
  return KIND_ORDER.flatMap((kind) => links.filter((l) => l.kind === kind && l.state === 'active'));
}

export class DocumentLinksModel {
  links = $state.raw<SourceLink[]>([]);
  error = $state.raw<ServiceError | null>(null);
  /** The link whose removal is being confirmed, and the error of the last try (drawn in the dialog). */
  removing = $state.raw<SourceLink | null>(null);
  removeError = $state.raw<ServiceError | null>(null);
  /** SM-CL-7: the facts of the copy being removed, when Ordin downloaded it; null draws SM-RL-2 as it is. */
  copyFacts = $state.raw<CloneRemovalFacts | null>(null);
  /** **Move the copy to the bin** is selected. */
  deleteCopy = $state(false);
  /** What happened to the copy at the last removal: moved to the bin, or kept with the refusal. */
  copyOutcome = $state.raw<{ kind: 'deleted' } | { kind: 'kept'; error: ServiceError } | null>(null);
  readonly workspaceId: string;
  readonly #handle: Pick<BackendHandle, 'call'>;

  constructor(handle: Pick<BackendHandle, 'call'>, workspaceId: string) {
    this.#handle = handle;
    this.workspaceId = workspaceId;
  }

  async load(): Promise<void> {
    const out = await this.#handle.call('workspaces.links', { workspace_id: this.workspaceId });
    if (out.kind === 'ok') {
      this.links = orderedLinks(out.result);
      this.error = null;
    } else this.error = out.error;
  }

  /** **Remove from this workspace…** opens the confirmation. */
  askRemove(link: SourceLink): void {
    this.removing = link;
    this.removeError = null;
    this.copyFacts = null;
    this.deleteCopy = false;
    if (link.kind === 'git_repository_folder') void this.#readFacts(link);
  }

  /** SM-CL-7: `projects.clone_removal_facts { source_link_id }`; a failure leaves SM-RL-2's dialog. */
  // spec: ordin-desktop/components/ScreensModule#SM-CL-7
  async #readFacts(link: SourceLink): Promise<void> {
    const out = await this.#handle.call('projects.clone_removal_facts', { source_link_id: link.id });
    if (this.removing?.id !== link.id || out.kind === 'error') return;
    this.copyFacts = out.result.downloaded_by_ordin ? out.result : null;
  }

  /** The unsaved work the warning names, when there is any. */
  get unsavedWork(): boolean {
    const f = this.copyFacts;
    return f !== null && (f.uncommitted_files > 0 || f.unpushed_commits > 0 || f.stashes > 0);
  }

  /** **Cancel** sends nothing. */
  cancelRemove(): void {
    this.removing = null;
    this.removeError = null;
    this.copyFacts = null;
    this.deleteCopy = false;
  }

  /**
   * The confirmation's verb: `workspaces.remove_link { source_link_id }`. Returns the removed link's name on
   * success (the row goes on the next `workspace_changed`); an error stays in the dialog, which stays open.
   */
  async confirmRemove(): Promise<string | null> {
    const link = this.removing;
    if (link === null) return null;
    const deleting = this.copyFacts !== null && this.deleteCopy;
    this.copyOutcome = null;
    const out = await this.#handle.call('workspaces.remove_link', { source_link_id: link.id });
    if (out.kind === 'error') {
      this.removeError = out.error;
      return null;
    }
    // SM-CL-7: the second command only after the link is gone; its refusal keeps the copy.
    if (deleting) {
      const deleted = await this.#handle.call('projects.delete_downloaded_copy', { path: link.origin_location });
      this.copyOutcome = deleted.kind === 'ok' ? { kind: 'deleted' } : { kind: 'kept', error: deleted.error };
    }
    this.removing = null;
    this.removeError = null;
    this.copyFacts = null;
    this.deleteCopy = false;
    return link.display_name;
  }
}
