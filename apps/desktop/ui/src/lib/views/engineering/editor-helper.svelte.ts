// A missing language helper from the code editor (ScreensModule.md SM-ED-6; UX-A105). After the editor's
// helper failed to start, the editor reads `projects.language_plugins` and draws what its language's
// `server_missing` says: the plain "not on this computer" id with Settings › Code's Install (SM-LHS-2 to
// SM-LHS-4), any other id (a cause in the project itself) with Check again, which checks the helper and
// then opens the session again. Settings › Code's model does the checking, installing and polling.
//
// spec: ordin-desktop/components/ScreensModule#SM-ED-6
import type { BackendHandle } from '../../backend/backend';
import type { LanguagePlugin } from '../../service-api/types.gen';
import { CodeModel, type HelperRow } from '../Settings/code-model.svelte';

/** What the editor draws: the message id kept for the language (none when nothing was kept), and whether Install is offered. */
export interface HelperFix {
  id: string | null;
  install: boolean;
}

/** The id of a helper that is simply not on this computer, installable from the row (SM-LHS-2). */
export const plainMissingId = (language: string): string => `setup-language-server-missing-${language}`;

export class EditorHelper {
  readonly code: CodeModel;
  /** The editor session this answer belongs to: one answer per opened session. */
  readonly stream: string;
  readonly language: string;
  fix = $state.raw<HelperFix | null>(null);
  plugin = $state.raw<LanguagePlugin | null>(null);
  /** The person chose Install or Check again here; a `ready` answer after it opens the session again. */
  acted = $state(false);
  readonly #reopen: () => Promise<void>;
  #started = false;

  constructor(handle: BackendHandle, stream: string, language: string, reopen: () => Promise<void>, pollMs = 1000) {
    this.code = new CodeModel(handle, pollMs);
    this.stream = stream;
    this.language = language;
    this.#reopen = reopen;
  }

  /** The helper's health as Settings › Code's model last read it. */
  get health(): HelperRow | undefined {
    return this.code.health[this.language];
  }

  /** SM-ED-6: on `ready` after the person's action the editor opens its session again. */
  get readyAfterAction(): boolean {
    const row = this.health;
    return this.acted && row !== undefined && row !== 'checking' && row.state === 'ready';
  }

  /**
   * After a start failure, once per session: `projects.language_plugins`, then, unless the kept id names
   * a cause in the project, one `projects.check_language_helper` whose answer is drawn with SM-LHS-2.
   */
  async afterStartFailure(): Promise<void> {
    if (this.#started) return;
    this.#started = true;
    await this.code.load();
    const plugin = this.code.plugins.find((p) => p.language === this.language) ?? null;
    this.plugin = plugin;
    if (plugin === null) return;
    const id = plugin.server_missing ?? null;
    if (id !== null && id !== plainMissingId(this.language)) {
      // A project-scoped cause: Settings' check runs outside the project and would read ready, so it is
      // not drawn; the kept sentence is.
      this.fix = { id, install: false };
      return;
    }
    this.fix = { id, install: true };
    await this.code.check(plugin);
  }

  /** SM-LHS-3: Install or Reinstall, with the polling of Settings › Code. */
  async install(): Promise<void> {
    if (this.plugin === null) return;
    this.acted = true;
    await this.code.install(this.plugin);
  }

  /** SM-LHS-5; for a project-scoped cause the session is opened again whatever the check answers. */
  async checkAgain(): Promise<void> {
    if (this.plugin === null) return;
    this.acted = true;
    await this.code.check(this.plugin);
    if (this.fix !== null && !this.fix.install) await this.#reopen();
  }

  async openToolchainPage(page: string): Promise<void> {
    await this.code.openToolchainPage(page);
  }

  close(): void {
    this.code.close();
  }
}
