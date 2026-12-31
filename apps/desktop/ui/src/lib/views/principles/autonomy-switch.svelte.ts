// The app's switch as the side tree reads it (SM-AU-2): read with `settings.get` when the tree is drawn and
// kept in step by Settings › Autonomous decisions after every `settings.change` of `autonomy.enabled`.
//
// spec: ordin-desktop/components/ScreensModule#SM-AU-2
import type { BackendHandle } from '../../backend/backend';

export const AUTONOMY_KEY = 'autonomy.enabled';
export const AUTONOMY_SECTION = 'autonomous_decisions';

export class AutonomySwitch {
  /** `false` until the backend has answered, so the menu entry is never offered on a guess. */
  enabled = $state(false);
  #loading: Promise<void> | null = null;
  readonly #handle: BackendHandle;

  constructor(handle: BackendHandle) {
    this.#handle = handle;
  }

  /** Reads the stored value once; later calls return the same read. */
  load(): Promise<void> {
    this.#loading ??= this.reload();
    return this.#loading;
  }

  async reload(): Promise<void> {
    const out = await this.#handle.call('settings.get', { section: AUTONOMY_SECTION });
    if (out.kind !== 'ok') return;
    const view = out.result.settings.find((s) => s.key === AUTONOMY_KEY);
    if (view !== undefined && typeof view.value === 'boolean') this.enabled = view.value;
  }
}

const switches = new WeakMap<BackendHandle, AutonomySwitch>();

export function autonomySwitchOf(handle: BackendHandle): AutonomySwitch {
  let s = switches.get(handle);
  if (s === undefined) {
    s = new AutonomySwitch(handle);
    switches.set(handle, s);
  }
  return s;
}
