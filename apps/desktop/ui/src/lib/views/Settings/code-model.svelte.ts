// Settings › Code (11 §4, §5.11, UX-A25, UX-A26, UX-A100): which IDEs "Open code in" offers, and each
// language's helper: its health, checked when the section opens, and Install with the person's own
// toolchain (ScreensModule.md SM-LHS-1 to SM-LHS-7; ProjectService.md PRJ-LHC-1 to PRJ-LHC-4). A language
// helper's own settings are not drawn (G-CU-7); a change to a row sends the row's `server_settings` back
// unchanged.
//
// spec: ordin-desktop/components/ScreensModule#SM-NS-1
// spec: ordin-desktop/components/ScreensModule#SM-LHS-1
import type { BackendHandle } from '../../backend/backend';
import { t } from '../../i18n/fluent';
import type { Ide, LanguageHelperHealth, LanguagePlugin, ServiceError, WebPage } from '../../service-api/types.gen';

/** The helper a row uses: the chosen one, else the default. */
export const serverInUse = (plugin: LanguagePlugin): string => plugin.chosen_server ?? plugin.default_server;

/** The language's name as people write it. */
export const languageName = (language: string): string =>
  ({ go: 'Go', rust: 'Rust', typescript: 'TypeScript' })[language] ?? language;

/** A row's health: an answer, or `checking` while one is awaited (SM-LHS-1). */
export type HelperRow = LanguageHelperHealth | 'checking';

export class CodeModel {
  ides = $state.raw<Ide[]>([]);
  plugins = $state.raw<LanguagePlugin[]>([]);
  error = $state<ServiceError | null>(null);
  /** The line that says what the last action did. */
  done = $state('');
  /** Per language, its helper's health (SM-LHS-2). */
  health = $state.raw<Record<string, HelperRow>>({});
  /** Per language, whether **More** is unfolded (SM-LHS-6) and whether the install's details are (SM-LHS-4). */
  more = $state.raw<Record<string, boolean>>({});
  details = $state.raw<Record<string, boolean>>({});
  /** A refusal under its row (SM-LHS-7). */
  pathErrors = $state.raw<Record<string, ServiceError>>({});
  readonly #handle: BackendHandle;
  readonly #pollMs: number;
  #timers = new Map<string, ReturnType<typeof setTimeout>>();
  #closed = false;

  constructor(handle: BackendHandle, pollMs = 1000) {
    this.#handle = handle;
    this.#pollMs = pollMs;
  }

  async load(): Promise<void> {
    const [ides, plugins] = await Promise.all([this.#handle.call('projects.ides', {}), this.#handle.call('projects.language_plugins', {})]);
    if (ides.kind === 'ok') this.ides = ides.result;
    else this.error = ides.error;
    if (plugins.kind === 'ok') this.plugins = plugins.result;
    else this.error = plugins.error;
    if (ides.kind === 'ok' && plugins.kind === 'ok') this.error = null;
  }

  /** The switch keeps the person's choice while the command is in flight and returns on a refusal. */
  async setIde(ide: Ide, enabled: boolean): Promise<boolean> {
    const stored = this.ides;
    this.ides = stored.map((i) => (i.id === ide.id ? { ...i, enabled } : i));
    const out = await this.#handle.call('projects.set_ide_enabled', { ide_id: ide.id, enabled });
    if (out.kind === 'ok') {
      this.error = null;
      return true;
    }
    this.ides = stored;
    this.error = out.error;
    return false;
  }

  /** The offered languages Settings lists: Java never (PRJ-LSF-1). */
  get languages(): LanguagePlugin[] {
    return this.plugins.filter((p) => p.language !== 'java');
  }

  /** SM-LHS-1: every language that is on is checked at once when the section opens. */
  async checkAll(): Promise<void> {
    await Promise.all(this.languages.filter((p) => p.enabled).map((p) => this.check(p)));
  }

  /** SM-LHS-5: **Check again**, "Checking…" until the answer. */
  // spec: ordin-desktop/components/ScreensModule#SM-LHS-5
  async check(plugin: LanguagePlugin): Promise<void> {
    this.#set(plugin.language, 'checking');
    const out = await this.#handle.call('projects.check_language_helper', { language: plugin.language });
    this.#answer(plugin, out);
  }

  /** SM-LHS-3: **Install** or **Reinstall**, then a check once a second while it installs. */
  // spec: ordin-desktop/components/ScreensModule#SM-LHS-3
  async install(plugin: LanguagePlugin): Promise<void> {
    this.done = '';
    const out = await this.#handle.call('projects.install_language_helper', { language: plugin.language });
    this.#answer(plugin, out);
  }

  /** **Get Go** and the like: the toolchain's official page (SM-LHS-2). */
  async openToolchainPage(page: string): Promise<void> {
    const out = await this.#handle.call('app.open_web_page', { page: page as WebPage });
    this.error = out.kind === 'error' ? out.error : null;
  }

  toggleMore(language: string): void {
    this.more = { ...this.more, [language]: !this.more[language] };
  }

  toggleDetails(language: string): void {
    this.details = { ...this.details, [language]: !this.details[language] };
  }

  /** Whether a check of `language` is due while it installs (SM-LHS-3). */
  polling(language: string): boolean {
    return this.#timers.has(language);
  }

  /** The polling ends when Settings closes (SM-LHS-3). */
  close(): void {
    this.#closed = true;
    for (const timer of this.#timers.values()) clearTimeout(timer);
    this.#timers.clear();
  }

  #set(language: string, row: HelperRow): void {
    this.health = { ...this.health, [language]: row };
  }

  #answer(plugin: LanguagePlugin, out: { kind: 'ok'; result: LanguageHelperHealth } | { kind: 'error'; error: ServiceError }): void {
    const language = plugin.language;
    if (out.kind === 'error') {
      this.pathErrors = { ...this.pathErrors, [language]: out.error };
      const { [language]: _, ...rest } = this.health;
      this.health = rest;
      return;
    }
    const { [language]: _, ...rest } = this.pathErrors;
    this.pathErrors = rest;
    const health = out.result;
    this.#set(language, health);
    // spec: ordin-desktop/components/ScreensModule#SM-LHS-4
    if (health.install_failed === false && health.state === 'ready') this.done = installedLine(plugin);
    if (health.state === 'installing' && !this.#closed) {
      clearTimeout(this.#timers.get(language));
      this.#timers.set(
        language,
        setTimeout(() => {
          this.#timers.delete(language);
          void this.check(plugin);
        }, this.#pollMs),
      );
    }
  }

  /** Sends the row with the one field changed and its `chosen_server` and `server_settings` otherwise as they are. */
  async configure(plugin: LanguagePlugin, change: { enabled?: boolean; chosen_server?: string }): Promise<boolean> {
    const stored = this.plugins;
    const enabled = change.enabled ?? plugin.enabled;
    const chosen = change.chosen_server ?? plugin.chosen_server;
    this.plugins = stored.map((p) => (p.id === plugin.id ? { ...p, enabled, chosen_server: chosen ?? null } : p));
    const out = await this.#handle.call('projects.configure_language', {
      language: plugin.language,
      enabled,
      chosen_server: chosen ?? null,
      // The backend takes only an object here; a row that came back without settings sends an empty one.
      server_settings: plugin.server_settings !== null && typeof plugin.server_settings === 'object' && !Array.isArray(plugin.server_settings) ? plugin.server_settings : {},
    });
    if (out.kind === 'ok') {
      this.plugins = stored.map((p) => (p.id === plugin.id ? out.result : p));
      this.error = null;
      if (out.result.enabled) await this.check(out.result);
      else this.#set(plugin.language, { language: plugin.language, state: 'off', install_lines: [] });
      return true;
    }
    this.plugins = stored;
    this.error = out.error;
    return false;
  }

  /**
   * SM-LHS-6 (SM-LH-3 under **More**): `projects.set_language_server_path` with the chosen file, or
   * `null` for **Use the one Ordin finds**; then the row is checked again.
   */
  // spec: ordin-desktop/components/ScreensModule#SM-LHS-6
  async setPath(plugin: LanguagePlugin, path: string | null): Promise<boolean> {
    const out = await this.#handle.call('projects.set_language_server_path', { language: plugin.language, path });
    if (out.kind === 'error') {
      this.pathErrors = { ...this.pathErrors, [plugin.language]: out.error };
      return false;
    }
    const { [plugin.language]: _, ...rest } = this.pathErrors;
    this.pathErrors = rest;
    await this.load();
    const fresh = this.plugins.find((p) => p.language === plugin.language) ?? plugin;
    if (fresh.enabled) await this.check(fresh);
    return true;
  }

  /** The operating system's file chooser; the first file chosen is the program; none → nothing. */
  async choosePath(plugin: LanguagePlugin): Promise<boolean> {
    const picked = await this.#handle.call('app.pick_files', {});
    if (picked.kind === 'error') {
      this.pathErrors = { ...this.pathErrors, [plugin.language]: picked.error };
      return false;
    }
    const file = picked.result.files[0];
    if (file === undefined) return false;
    return this.setPath(plugin, file);
  }

}

/** SM-LHS-4: "{ name } is installed." */
function installedLine(plugin: LanguagePlugin): string {
  return t('settings-code-helper-installed', { name: serverInUse(plugin) });
}
