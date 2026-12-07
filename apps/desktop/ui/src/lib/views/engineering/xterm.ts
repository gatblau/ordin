// xterm.js is loaded on first use (the initial JavaScript budget). It receives bytes only.
// The fit add-on is loaded with it (SM-TFIT-1).
import type { FitAddon as Fit } from '@xterm/addon-fit';
import type { Terminal as XTerm } from '@xterm/xterm';

type Loaded = { Terminal: typeof XTerm; FitAddon: typeof Fit };
let loading: Promise<Loaded> | null = null;

export function loadXterm(): Promise<Loaded> {
  loading ??= (async () => {
    const [mod, fit] = await Promise.all([
      import('@xterm/xterm'),
      import('@xterm/addon-fit'),
      import('@xterm/xterm/css/xterm.css'),
    ]);
    return { Terminal: mod.Terminal, FitAddon: fit.FitAddon };
  })();
  return loading;
}
