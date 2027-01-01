// The import from LeanIX of one workspace's register (SM-CI-1 to SM-CI-5). A screen that is not in front is
// not drawn, so what is chosen, read and looked at is held here and is there again when the person comes back,
// from Settings › LeanIX for one. A read ends when the tab it belongs to is closed.
//
// spec: ordin-desktop/components/ScreensModule#SM-CI-2
// spec: ordin-desktop/components/ScreensModule#SM-CI-3
import { SvelteSet } from 'svelte/reactivity';

import { t } from '../../i18n/fluent';
import type { BackendHandle } from '../../backend/backend';
import type { ConnectorPicks, CoreType, FieldConflict, LeanixChoices, LeanixPreview, LeanixProgress, LinkedItem } from '../../service-api/register.gen';
import type { ServiceError } from '../../service-api/types.gen';
import { codeWords, outcome, type RegisterHandle } from './register-model';

/** What the register's menu needs to offer the import: a build answers both groups or offers nothing. */
// spec: ordin-desktop/components/ScreensModule#SM-CI-1
export const LEANIX_COMMANDS = ['register.leanix_choices', 'leanix.status'] as const;
/** The refusals that only Settings › LeanIX can settle. */
const SETTINGS = new Set(['LEANIX_NOT_CONNECTED', 'LEANIX_SIGN_IN_NEEDED']);
const PROGRESS_EVERY_MS = 1_000;

/** Items that stay as they are unless ticked, one by one or all of them, also those the list does not hold. */
export class Ticks {
  all = $state(false);
  readonly ids = new SvelteSet<string>();
  readonly has = (id: string): boolean => this.all || this.ids.has(id);
  tick(id: string, on: boolean): void {
    if (on) this.ids.add(id);
    else this.ids.delete(id);
  }
  clear(): void {
    this.all = false;
    this.ids.clear();
  }
  count(total: number): number {
    return this.all ? total : this.ids.size;
  }
  get pick(): 'none' | 'all' | { these: string[] } {
    if (this.all) return 'all';
    return this.ids.size === 0 ? 'none' : { these: [...this.ids] };
  }
}

export const conflictKey = (c: FieldConflict): string => `${c.id} ${c.field}`;
const isLink = (item: LinkedItem): boolean => item.item_kind === 'relation';

export class LeanixImportModel {
  phase = $state<'choosing' | 'reading' | 'preview'>('choosing');
  choices = $state.raw<LeanixChoices | null>(null);
  readonly types = new SvelteSet<CoreType>();
  progress = $state.raw<LeanixProgress | null>(null);
  read = $state.raw<LeanixPreview | null>(null);
  error = $state.raw<ServiceError | null>(null);
  /** Which value is kept of each difference: **Yours** unless its key is here. */
  readonly theirs = new Ticks();
  readonly gone = new Ticks();
  readonly back = new Ticks();
  applying = $state(false);
  /** The links that go with the ticked items, beside those that are listed; `null` while they are counted. */
  along = $state<number | null>(0);
  #counts = 0;
  /** The person ticked a type, or read: the ticks are then theirs. */
  #touched = false;
  #handle: BackendHandle;
  #at: RegisterHandle;
  /** Whether the tab is still open. */
  #open: () => boolean;
  /** The register it was started for. */
  readonly register: string;

  constructor(handle: BackendHandle, at: RegisterHandle, register: string, open: () => boolean) {
    this.#handle = handle;
    this.#at = at;
    this.register = register;
    this.#open = open;
  }

  /** The sentence of the refusal that is settled in Settings, or `null`. */
  get barred(): string | null {
    if (this.error !== null && SETTINGS.has(this.error.code)) return this.error.message;
    if (this.choices === null) return null;
    if (this.choices.workspace == null) return codeWords('LEANIX_NOT_CONNECTED');
    return this.choices.needs_sign_in ? codeWords('LEANIX_SIGN_IN_NEEDED') : null;
  }

  async load(): Promise<void> {
    const got = outcome(await this.#at.call('register.leanix_choices', {}));
    if (got.value === null) {
      this.error = got.error;
      return;
    }
    if (this.error !== null && SETTINGS.has(this.error.code)) this.error = null;
    this.choices = got.value;
    if (this.#touched) return;
    this.types.clear();
    for (const type of got.value.types) if (type.chosen) this.types.add(type.core_type);
  }

  choose(type: CoreType, on: boolean): void {
    this.#touched = true;
    if (on) this.types.add(type);
    else this.types.delete(type);
  }

  async start(): Promise<void> {
    if (this.phase === 'reading' || this.types.size === 0) return;
    this.#touched = true;
    this.phase = 'reading';
    this.error = this.progress = this.read = null;
    this.theirs.clear();
    this.gone.clear();
    this.back.clear();
    const timer = setInterval(() => void this.#look(), PROGRESS_EVERY_MS);
    const types = (this.choices?.types ?? []).map((c) => c.core_type).filter((c) => this.types.has(c));
    const got = outcome(await this.#at.call('register.leanix_read', { types }));
    clearInterval(timer);
    this.read = got.value;
    this.phase = got.value === null ? 'choosing' : 'preview';
    this.error = got.error?.code === 'LXI_STOPPED' ? null : got.error;
  }
  async #look(): Promise<void> {
    if (!this.#open()) return this.stop();
    const got = outcome(await this.#handle.call('register.leanix_progress', {}));
    if (this.phase === 'reading' && got.value !== null) this.progress = got.value;
  }
  async stop(): Promise<void> {
    if (this.phase === 'reading') await this.#handle.call('register.leanix_stop', {});
  }

  // ---- the preview ----
  /** Takes the other tool's value of one difference, or keeps the person's own. */
  take(conflict: FieldConflict, on: boolean): void {
    if (!on && this.theirs.all) {
      this.theirs.all = false;
      for (const c of this.read?.preview.conflicts ?? []) this.theirs.tick(conflictKey(c), true);
    }
    this.theirs.tick(conflictKey(conflict), on);
  }
  takeAll(on: boolean): void {
    this.theirs.clear();
    this.theirs.all = on;
  }
  /** Counts the links that go with what is ticked as gone. The register knows them, the list does not. */
  // spec: ordin-desktop/components/RegisterService#RGS-CI-7
  async countLinks(): Promise<void> {
    const mine = ++this.#counts;
    const preview = this.read?.preview;
    const ticked = this.gone.all ? [] : (preview?.gone ?? []).filter((g) => this.gone.has(g.id));
    if (!ticked.some((g) => !isLink(g))) {
      this.along = this.gone.all ? (preview?.gone_with ?? 0) : 0;
      return;
    }
    this.along = null;
    const got = outcome(await this.#at.call('register.count_deletion', { what: { scope: 'items', ids: ticked.map((g) => g.id) } }));
    if (mine !== this.#counts) return;
    this.error = got.error;
    if (got.value !== null) this.along = got.value.relations - ticked.filter(isLink).length;
  }
  /** What is deleted here too: items and links, with the links that go with an item. */
  get leaving(): { items: number; links: number } {
    const preview = this.read?.preview;
    if (preview === undefined) return { items: 0, links: 0 };
    const along = this.along ?? 0;
    if (this.gone.all) return { items: preview.gone_elements, links: preview.gone_relations + along };
    const ticked = preview.gone.filter((g) => this.gone.has(g.id));
    const links = ticked.filter(isLink).length;
    return { items: ticked.length - links, links: links + along };
  }
  /** The items the import changes: an item whose difference is settled is not counted twice. */
  // spec: ordin-desktop/components/ScreensModule#SM-CI-5
  get count(): number {
    const preview = this.read?.preview;
    if (preview === undefined) return 0;
    const counted = new Set(preview.rows.map((r) => r.id));
    const chosen = new Set(preview.conflicts.filter((c) => this.theirs.has(conflictKey(c)) && !counted.has(c.id)).map((c) => c.id));
    const more = this.theirs.all ? preview.conflicts_total - preview.conflicts.length : 0;
    return preview.added + preview.changed + chosen.size + more + this.leaving.items + this.leaving.links + this.back.count(preview.deleted_here_total);
  }

  /** Imports what is shown; the words that say what came in, or `null` when it was refused. */
  async apply(): Promise<string | null> {
    const preview = this.read?.preview;
    if (preview === undefined || this.applying || this.along === null) return null;
    this.applying = true;
    const fields = preview.conflicts.filter((c) => this.theirs.has(conflictKey(c))).map((c): [string, string] => [c.id, c.field]);
    const picks: ConnectorPicks = {
      take_theirs: this.theirs.all ? 'all' : fields.length === 0 ? 'none' : { these: fields },
      delete_gone: this.gone.pick,
      bring_back: this.back.pick,
    };
    const got = outcome(await this.#at.call('register.leanix_apply', { import_id: preview.import_id, picks }));
    this.applying = false;
    this.error = got.error;
    if (got.value === null) {
      // It has to be read again; everything else can be tried once more as it stands.
      if (got.error?.code === 'RGS_IMPORT_STALE') this.phase = 'choosing';
      return null;
    }
    const { added, changed, deleted, brought_back, kept } = got.value;
    const done = t('register-import-done', { count: added + changed + deleted + brought_back });
    return kept === 0 ? done : `${done} ${t('register-leanix-kept', { count: kept })}`;
  }
}

/** The imports that are open, by workspace. */
const imports = new Map<string, LeanixImportModel>();
const keyOf = (backend: string, workspaceId: string): string => `${backend}:${workspaceId}`;
export const leanixImportOf = (backend: string, workspaceId: string): LeanixImportModel | null => imports.get(keyOf(backend, workspaceId)) ?? null;
export function openLeanixImport(backend: string, workspaceId: string, model: LeanixImportModel): LeanixImportModel {
  imports.set(keyOf(backend, workspaceId), model);
  return model;
}
/** The page was left: nothing is written, and a read that is under way ends. */
export function leaveLeanixImport(backend: string, workspaceId: string): void {
  void leanixImportOf(backend, workspaceId)?.stop();
  imports.delete(keyOf(backend, workspaceId));
}
