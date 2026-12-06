// Focus on this screen (ScreensModule.md SM-WL-4): one icon button at the end of the screen tabs row folds the
// side panel and the conversation to their strips together and keeps their earlier collapsed state, so pressing
// it again (or a strip's Show button) restores both exactly. In a narrow window only the side panel folds,
// because the conversation already slides over. While it is on, an item that arrives in Needs you is counted
// on the button. Remembered as `ordin.view.panel.focus`.
//
// spec: ordin-desktop/components/ScreensModule#SM-WL-4
import type { Collapsed, ViewPrefs } from '../store/view-prefs';

export class FocusScreen {
  /** `null` when off; else the collapsed state to restore. */
  state = $state<{ restore: Collapsed } | null>(null);
  /** The Needs you total when focus was turned on in this window; arrivals are counted above it. */
  #baseline = $state(0);
  #prefs: ViewPrefs;

  constructor(prefs: ViewPrefs, waitingNow: number) {
    this.#prefs = prefs;
    this.state = prefs.focus();
    this.#baseline = waitingNow;
  }

  get on(): boolean {
    return this.state !== null;
  }

  /** Turns focus on from `collapsed` and answers the panes' new collapsed state. */
  enter(collapsed: Collapsed, narrow: boolean, waitingNow: number): Collapsed {
    this.state = { restore: { ...collapsed } };
    this.#baseline = waitingNow;
    this.#prefs.setFocus(this.state);
    return { rail: true, conversation: narrow ? collapsed.conversation : true };
  }

  /** Turns focus off and answers the collapsed state to restore; `null` when it was off. */
  leave(): Collapsed | null {
    if (this.state === null) return null;
    const restore = { ...this.state.restore };
    this.state = null;
    this.#prefs.setFocus(null);
    return restore;
  }

  /** The items that arrived in Needs you since focus was turned on; 0 while it is off. */
  waiting(waitingNow: number): number {
    if (this.state === null) return 0;
    return Math.max(0, waitingNow - this.#baseline);
  }
}
