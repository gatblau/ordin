// Settings › Autonomous decisions: one switch, `autonomy.enabled`, read with `settings.get` of the section
// `autonomous_decisions` and changed with `settings.change`, answered by the desktop program. The switch
// shows the stored value, which is on for a new install and after an upgrade (DSK-DR-1). A refused change
// returns the switch to its stored value and shows the refusal.
//
// spec: ordin-desktop/components/ScreensModule#SM-AU-1
// spec: ordin-desktop/components/ScreensModule#SM-AU-11
import type { BackendHandle } from '../../backend/backend';
import type { ServiceError, SettingView } from '../../service-api/types.gen';
import { AUTONOMY_KEY, AUTONOMY_SECTION, autonomySwitchOf } from '../principles/autonomy-switch.svelte';

export { AUTONOMY_KEY, AUTONOMY_SECTION };

export class AutonomySettingsModel {
  /** `null` until the backend has answered. */
  enabled = $state<boolean | null>(null);
  mayChange = $state(true);
  error = $state<ServiceError | null>(null);
  readonly #handle: BackendHandle;

  constructor(handle: BackendHandle) {
    this.#handle = handle;
  }

  #apply(view: SettingView): void {
    if (view.key !== AUTONOMY_KEY || typeof view.value !== 'boolean') return;
    this.enabled = view.value;
    this.mayChange = view.person_may_change;
    // The side tree's Principles… entry follows the stored value (SM-AU-2).
    autonomySwitchOf(this.#handle).enabled = view.value;
  }

  async load(): Promise<void> {
    const out = await this.#handle.call('settings.get', { section: AUTONOMY_SECTION });
    if (out.kind === 'ok') {
      for (const s of out.result.settings) this.#apply(s);
      this.error = null;
    } else this.error = out.error;
  }

  async set(on: boolean): Promise<void> {
    const stored = this.enabled;
    this.enabled = on;
    const out = await this.#handle.call('settings.change', { key: AUTONOMY_KEY, value: on });
    if (out.kind === 'ok') {
      this.#apply(out.result);
      this.error = null;
    } else {
      this.enabled = stored;
      this.error = out.error;
    }
  }
}
