// The register's switch on this computer (SM-RG-45, SM-RG-46): one for each backend, read once with
// `settings.get` and kept in step with every `settings.change` of `register.enabled`. The workspace tree, an
// agent's page, the architecture screens and Settings all draw from it, so none of them needs a restart.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-46
import type { BackendHandle } from '../../backend/backend';
import type { ServiceError, SettingView } from '../../service-api/types.gen';

const KEY = 'register.enabled';

export class RegisterSwitch {
  /** The stored value; `null` until the backend has answered. A backend without the setting has no register. */
  enabled = $state<boolean | null>(null);
  /** Why it could not be read or changed. */
  error = $state<ServiceError | null>(null);
  #loading: Promise<void> | null = null;
  #saving: Promise<void> = Promise.resolve();
  readonly #handle: BackendHandle;

  constructor(handle: BackendHandle) {
    this.#handle = handle;
  }

  #apply(view: SettingView | undefined): void {
    this.enabled = view?.value === true;
    this.error = null;
  }

  /** Reads the value once; it is asked for again only after a read that failed. */
  load(): Promise<void> {
    this.#loading ??= this.#read();
    return this.#loading;
  }

  async #read(): Promise<void> {
    const out = await this.#handle.call('settings.get', { section: 'architecture_register' });
    if (out.kind === 'ok') this.#apply(out.result.settings.find((s) => s.key === KEY));
    else {
      // Nothing of the register is drawn until it is read, so reading it again is always offered.
      this.error = { ...out.error, action: 'try_again' };
      this.#loading = null;
    }
  }

  /** Changes run one after the other, so the last one asked for is the one that stays. */
  set(on: boolean): Promise<void> {
    this.#saving = this.#saving.then(async () => {
      const out = await this.#handle.call('settings.change', { key: KEY, value: on });
      if (out.kind === 'ok') this.#apply(out.result);
      else this.error = out.error;
    });
    return this.#saving;
  }
}

const switches = new WeakMap<BackendHandle, RegisterSwitch>();

export function registerSwitchOf(handle: BackendHandle): RegisterSwitch {
  const kept = switches.get(handle);
  if (kept !== undefined) return kept;
  // Made in a root of its own: a part of the screen does not follow a state it made itself, so the first
  // one to ask would never hear of the value. It lives as long as its backend.
  let made!: RegisterSwitch;
  $effect.root(() => {
    made = new RegisterSwitch(handle);
  });
  switches.set(handle, made);
  return made;
}
