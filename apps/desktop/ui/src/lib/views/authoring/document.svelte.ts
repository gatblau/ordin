// The document page and its editor (SM-NS-4; screen `document:<place id>:<path>`): the preview, the versions,
// the published copies of a Markdown document, Open in its app, the editor, restore and Move to Bin.
// Send back… is drawn on a linked page the person has changed (SM-SB-1); Publish a copy… and a copy's own
// actions are not drawn here (G-CU-3).
//
// spec: ordin-desktop/components/ScreensModule#SM-NS-4
// spec: ordin-desktop/components/ScreensModule#FILE_CHANGED_MEANWHILE
// spec: ordin-desktop/components/ScreensModule#SM-SB-1
// spec: ordin-desktop/components/ScreensModule#SM-CG-5
import { exact, hasDiagrams, wellFormed, type DiagramPreview } from '../../editor/confluence-storage';
import { formatDate } from '../../format/intl';
import { t } from '../../i18n/fluent';
import { gitStateChanged } from '../../shell/code-tree.svelte';
import type { FileVersion, FileVersionOrigin, Preview, PublishedCopy, ServiceError } from '../../service-api/types.gen';
import { Announcer, lastSegment, type Handle } from '../fixed/util';

/** Who changed a version, in words (SM-NS-4.2). */
export function originWords(origin: FileVersionOrigin): string {
  if (origin.kind === 'person') return t('doc-origin-person');
  if (origin.kind === 'run') return t('doc-origin-agent');
  return t('doc-origin-app', { app: origin.app });
}

/**
 * The endings of a document that is text and nothing else, as the File Service knows them (`is_text_kind`,
 * without the web pages it cleans). Only these are edited as plain text: the preview of a Word file can be
 * its words too, and saving those would destroy the file.
 */
// spec: ordin-desktop/components/ScreensModule#SM-ND-3
const PLAIN_KINDS: ReadonlySet<string> = new Set(['txt', 'csv', 'json', 'yaml', 'yml', 'toml', 'xml', 'log', 'rs', 'go', 'py', 'js', 'ts', 'tsx', 'jsx', 'java', 'kt', 'swift', 'c', 'h', 'cpp', 'hpp', 'cs', 'rb', 'php', 'sh', 'sql', 'css', 'svelte']);

export type OpenState = 'idle' | 'no_editor';

export class DocumentController {
  preview = $state.raw<Preview | null>(null);
  versions = $state.raw<FileVersion[]>([]);
  copies = $state.raw<PublishedCopy[]>([]);
  error = $state.raw<ServiceError | null>(null);
  saveError = $state.raw<ServiceError | null>(null);
  openState = $state<OpenState>('idle');
  editing = $state(false);
  draft = $state('');
  savedNotSent = $state(false);
  askingDiscard = $state(false);
  saving = $state(false);
  /** The written Confluence page is not well-formed XML; nothing was saved (SM-CE-5). */
  notSavedFormat = $state(false);
  /** The page's working-copy item is `changed`, so **Send back…** is offered (SM-SB-1). */
  itemChanged = $state(false);
  /** The summary field of **Send back…** is open (SM-SB-2). */
  sendingBack = $state(false);
  summary = $state('');
  sendBackBusy = $state(false);
  sendBackError = $state.raw<ServiceError | null>(null);
  /** The push was proposed; it waits for the person's approval on the card (SM-SB-2). */
  sentBack = $state(false);
  /** The name of the linked location the document lives in, once read (`workspaces.links`); else null. */
  placeName = $state<string | null>(null);
  /**
   * The project of the code repository the document lives in (SM-CG-5.2), once read; else null. Such a
   * document saves through `projects.save_file` and draws no send-back or publish button (SM-CG-5.3).
   */
  repositoryProjectId = $state<string | null>(null);
  readonly announcer = new Announcer();
  readonly #handle: Handle;
  readonly #onclosed: () => void;
  #original = '';
  // The exactness check's answer for the page source it was run on (SM-CE-3).
  #exact: { source: string; ok: boolean } | null = null;

  constructor(
    handle: Handle,
    readonly placeId: string,
    readonly path: string,
    readonly workspaceId: string | null,
    onclosed: () => void = () => undefined,
  ) {
    this.#handle = handle;
    this.#onclosed = onclosed;
  }

  get name(): string {
    return lastSegment(this.path);
  }

  /**
   * Where the document lives, under its name (SM-NS-4, amended January 2026, user decision; Approved by the
   * user January 2026): the location's name, then the folders of `path`, joined by › ; null when neither is known.
   */
  get location(): string | null {
    const folders = this.path.split('/').slice(0, -1).filter((s) => s !== '');
    const parts = [...(this.placeName === null ? [] : [this.placeName]), ...folders];
    return parts.length === 0 ? null : parts.join(' › ');
  }

  /** Reads the name of the location the document lives in; a refusal leaves the folders alone. */
  async loadPlaceName(): Promise<void> {
    if (this.workspaceId === null) return;
    const out = await this.#handle.call('workspaces.links', { workspace_id: this.workspaceId });
    if (out.kind !== 'ok') return;
    const link = out.result.find((l) => l.place_id === this.placeId) ?? null;
    this.placeName = link?.display_name ?? null;
    if (link?.kind !== 'git_repository_folder') return;
    const project = await this.#handle.call('projects.for_place', { place_id: this.placeId });
    this.repositoryProjectId = project.kind === 'ok' && project.result != null ? project.result.id : null;
  }

  /** Versions newest first. */
  get ordered(): FileVersion[] {
    return [...this.versions].sort((a, b) => b.version - a.version);
  }
  get newest(): FileVersion | null {
    return this.ordered[0] ?? null;
  }
  get glance(): string | null {
    const v = this.newest;
    return v === null ? null : t('doc-glance', { date: formatDate(v.created_at), who: originWords(v.origin) });
  }
  get isMarkdown(): boolean {
    return this.preview?.kind === 'text' && this.preview.markdown;
  }
  /** A linked Confluence page drawn as a page and not cut (SM-CE-1, first two conditions). */
  get isConfluencePage(): boolean {
    return this.preview?.kind === 'page' && !this.preview.truncated && /\.confluence\.xhtml$/i.test(this.path);
  }
  /** The page splits and comes back exactly (SM-CE-1, SM-CE-3); run once per source. */
  get confluenceExact(): boolean {
    if (this.preview?.kind !== 'page') return false;
    const source = this.preview.source;
    if (this.#exact?.source !== source) this.#exact = { source, ok: exact(source) };
    return this.#exact.ok;
  }
  /** A linked Confluence page holding a Mermaid or draw.io macro: its reading view draws them (SM-CE-DG-7). */
  // spec: ordin-desktop/components/ScreensModule#SM-CE-DG-7
  get confluenceDiagrams(): boolean {
    return this.isConfluencePage && this.preview?.kind === 'page' && hasDiagrams(this.preview.source);
  }
  /** One file of the page's place, for a diagram on the page (SM-CE-DG-2): its preview, or null when it cannot be read. */
  readonly readFile = async (path: string): Promise<DiagramPreview | null> => {
    const answer = await this.#handle.call('files.preview', { place_id: this.placeId, path });
    return answer.kind === 'ok' ? answer.result : null;
  };
  /** **Edit** is offered on a Markdown text preview that is not cut (SM-NS-4.6) and on a linked Confluence page that comes back exactly (SM-CE-1). */
  get canEdit(): boolean {
    if (this.isConfluencePage) return this.confluenceExact;
    return this.preview?.kind === 'text' && !this.preview.truncated && (this.preview.markdown || this.isPlainText);
  }
  /** SM-ND-3: a text document that is not Markdown, edited in a plain text field. One whose characters could not all be read is not: saving would lose them. */
  // spec: ordin-desktop/components/ScreensModule#SM-ND-3
  get isPlainText(): boolean {
    const p = this.preview;
    return p?.kind === 'text' && !p.markdown && PLAIN_KINDS.has(/\.([^./]+)$/.exec(this.path)?.[1]?.toLowerCase() ?? '') && !p.text.includes('\ufffd');
  }
  /** `doc-edit-not-exact` is drawn in place of **Edit** (SM-CE-1). */
  get notExact(): boolean {
    return this.isConfluencePage && !this.confluenceExact;
  }
  /** The editor open is the Confluence page editor (SM-CE-4). */
  get editsStorage(): boolean {
    return this.isConfluencePage;
  }
  /** **Send back…** is drawn while the item is changed and the editor is closed (SM-SB-1). */
  get canSendBack(): boolean {
    return this.itemChanged && !this.editing && this.repositoryProjectId === null;
  }
  /** **Send** is enabled for a summary of 1–120 characters on one line (SM-SB-2). */
  get summaryValid(): boolean {
    const n = [...this.summary].length;
    return n >= 1 && n <= 120 && !/[\r\n]/.test(this.summary);
  }
  get truncated(): boolean {
    return this.preview?.kind === 'text' && this.preview.truncated;
  }
  get dirty(): boolean {
    return this.editing && this.draft !== this.#original;
  }

  /** On opening: the preview, the versions and `home.document_opened` (SM-NS-4.1), then the copies of a Markdown document. */
  async load(): Promise<void> {
    const item = { kind: 'place_file' as const, place_id: this.placeId, relative_path: this.path };
    const [preview, versions] = await Promise.all([
      this.#handle.call('files.preview', { place_id: this.placeId, path: this.path }),
      this.#handle.call('files.versions', { place_id: this.placeId, path: this.path }),
      this.workspaceId === null ? Promise.resolve(null) : this.#handle.call('home.document_opened', { item, workspace_id: this.workspaceId }),
    ]);
    this.error = null;
    if (preview.kind === 'ok') this.preview = preview.result;
    else this.error = preview.error;
    if (versions.kind === 'ok') this.versions = versions.result;
    else this.error ??= versions.error;
    if (this.isMarkdown) await this.loadCopies();
    if (this.isConfluencePage) await this.loadItem();
  }

  /** Reads the page's working-copy item; a failed read draws no button and no sentence (SM-SB-1). */
  // spec: ordin-desktop/components/ScreensModule#SM-SB-1
  async loadItem(): Promise<void> {
    const out = await this.#handle.call('workspaces.working_copy_item_at', { place_id: this.placeId, path: this.path });
    this.itemChanged = out.kind === 'ok' && out.result !== null && out.result.state === 'changed';
  }

  openSendBack(): void {
    if (!this.canSendBack) return;
    this.summary = '';
    this.sendBackError = null;
    this.sentBack = false;
    this.sendingBack = true;
  }
  cancelSendBack(): void {
    this.sendingBack = false;
    this.sendBackError = null;
  }

  /** **Send** sends `push.send_back`; the card that follows is the Push Service's (SM-SB-2, error table). */
  // spec: ordin-desktop/components/ScreensModule#SM-SB-2
  async sendBack(): Promise<boolean> {
    if (!this.sendingBack || this.sendBackBusy || !this.summaryValid) return false;
    this.sendBackBusy = true;
    const out = await this.#handle.call('push.send_back', { place_id: this.placeId, path: this.path, summary: this.summary });
    this.sendBackBusy = false;
    if (out.kind === 'error') {
      this.sendBackError = out.error;
      // The summary refused keeps the field open with the text; any other refusal closes it.
      if (out.error.code !== 'PUSH_SUMMARY_INVALID') this.sendingBack = false;
      if (out.error.code === 'WS_WORKING_COPY_ITEM_NOT_FOUND' || out.error.code === 'PUSH_ITEM_NOT_CHANGED') await this.loadItem();
      return false;
    }
    this.sendBackError = null;
    this.sendingBack = false;
    this.itemChanged = false;
    this.savedNotSent = false;
    this.sentBack = true;
    this.announcer.say(t('doc-send-back-sent'));
    return true;
  }

  async loadCopies(): Promise<void> {
    const out = await this.#handle.call('files.published_copies', { original: { kind: 'place_file', place_id: this.placeId, path: this.path } });
    if (out.kind === 'ok') this.copies = out.result;
    else this.error = out.error;
  }

  /** **Open in [app]**: `opened_in_app` and `opened_with_system_default` draw nothing; `no_editor` asks (SM-NS-4.2). */
  async openInApp(): Promise<void> {
    const out = await this.#handle.call('craft.open', { place_id: this.placeId, path: this.path });
    if (out.kind === 'error') return void (this.error = out.error);
    this.openState = out.result.kind === 'no_editor' ? 'no_editor' : 'idle';
  }

  async openUsualApp(): Promise<void> {
    const out = await this.#handle.call('craft.open_with_system_default', { place_id: this.placeId, path: this.path });
    if (out.kind === 'error') return void (this.error = out.error);
    this.openState = 'idle';
  }

  /** **Restore** after the confirmation (SM-NS-4.4). */
  async restore(version: FileVersion): Promise<void> {
    const out = await this.#handle.call('files.restore_version', { file_version_id: version.id });
    if (out.kind === 'error') return void (this.error = out.error);
    this.error = null;
    await this.load();
  }

  startEdit(): void {
    if (!this.canEdit) return;
    const text = this.preview?.kind === 'page' ? this.preview.source : this.preview?.kind === 'text' ? this.preview.text : null;
    if (text === null) return;
    // The text field knows `\n` only; the File Service puts back the line ends the file had (FS-ND-4).
    this.#original = this.isPlainText ? text.replaceAll('\r\n', '\n') : text;
    this.draft = this.#original;
    this.saveError = null;
    this.notSavedFormat = false;
    this.savedNotSent = false;
    this.askingDiscard = false;
    this.sendingBack = false;
    this.editing = true;
  }

  /** **Save** sends `files.save_edit`; `FILE_CHANGED_MEANWHILE` keeps the editor open with the text typed (SM-NS-4.6). */
  async save(): Promise<boolean> {
    if (!this.editing || this.saving) return false;
    // SM-CE-5: a Confluence page that does not parse as XML is not saved; the editor stays open.
    if (this.editsStorage && !wellFormed(this.draft)) {
      this.notSavedFormat = true;
      return false;
    }
    this.notSavedFormat = false;
    this.saving = true;
    // SM-CG-5.2: a repository's document is written into the working copy, never through files.save_edit, so it
    // joins Changes waiting as the engineer's own change; PROJ_FILES_FAILED keeps the text typed.
    const project = this.repositoryProjectId;
    const out =
      project === null
        ? await this.#handle.call('files.save_edit', { place_id: this.placeId, path: this.path, text: this.draft })
        : await this.#handle.call('projects.save_file', { project_id: project, path: this.path, text: this.draft, expected_hash: this.newest?.hash ?? null });
    this.saving = false;
    if (out.kind === 'error') {
      this.saveError = out.error;
      return false;
    }
    this.saveError = null;
    // spec: ordin-desktop/components/ScreensModule#SM-CT-3
    if (project !== null) gitStateChanged();
    this.editing = false;
    this.askingDiscard = false;
    this.savedNotSent = true;
    this.announcer.say(t('doc-saved-not-sent'));
    await this.load();
    return true;
  }

  /** **Cancel**: with changes it asks on the bar; without, the editor closes. */
  cancel(): void {
    if (this.dirty) this.askingDiscard = true;
    else this.editing = false;
  }
  discardChanges(): void {
    this.askingDiscard = false;
    this.editing = false;
    this.saveError = null;
    this.notSavedFormat = false;
  }
  keepChanging(): void {
    this.askingDiscard = false;
  }

  /** **Move to Bin** after the confirmation; the tab closes on `ok` (SM-NS-4.7). */
  async moveToBin(): Promise<boolean> {
    const out = await this.#handle.call('files.move_to_bin', { place_id: this.placeId, path: this.path });
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    this.#onclosed();
    return true;
  }
}
