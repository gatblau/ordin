// The agent layout's split (ScreensModule.md SM-WL-1, SM-WL-2). Two states: *talking* (the default) and
// *reviewing*. A review brought to the front by the person — Changes waiting, or the `run` screen of a run that
// has ended — turns the split over; focus in the message box, or choosing a conversation tab, turns it back.
// A screen Ordin opens without coming to the front never reaches here, so it moves nothing. Each state keeps the
// conversation's own share of the width left, which the person drags (30–75%), remembered as
// `ordin.view.panel.agent_work_split`. The conversation's own width is never changed by it.
import { AGENT_SPLIT, AGENT_SPLIT_DEFAULT, type AgentSplit, type ViewPrefs } from '../store/view-prefs';

export type SplitState = 'talking' | 'reviewing';

/** The screen ids that are a review (SM-WL-1; G-WL-1). */
const CHANGES_WAITING = 'changes-waiting';
const RUN = 'run';
/** The run states that are not yet ended (RunScreen.svelte `LIVE`). */
const LIVE_RUN_STATES: readonly string[] = ['queued', 'running', 'paused'];

/** Whether a run's state means it has ended. */
export function runHasEnded(state: string): boolean {
  return !LIVE_RUN_STATES.includes(state);
}

const KEY_STEP = 2;

export class AgentLayoutModel {
  state = $state<SplitState>('talking');
  split = $state<AgentSplit>({ ...AGENT_SPLIT_DEFAULT });
  #prefs: ViewPrefs;

  constructor(prefs: ViewPrefs) {
    this.#prefs = prefs;
    this.split = prefs.agentWorkSplit();
  }

  /** The conversation's share of the width left, in percent, for the state in front. */
  get share(): number {
    return this.split[this.state];
  }

  // spec: ordin-desktop/components/ScreensModule#SM-WL-2
  setShare(percent: number): void {
    this.split = this.#prefs.setAgentWorkSplit({ ...this.split, [this.state]: percent });
  }

  /**
   * The person brought `key` to the front (SM-WL-1). `runEnded` answers whether a run has ended; a review turns
   * the split to *reviewing*. Anything else leaves the state as it is.
   */
  // spec: ordin-desktop/components/ScreensModule#SM-WL-1
  async broughtToFront(key: string | null, runEnded: (runId: string) => Promise<boolean>): Promise<void> {
    if (key === null) return;
    const at = key.indexOf(':');
    const id = at < 0 ? key : key.slice(0, at);
    const instance = at < 0 ? null : key.slice(at + 1);
    if (id === CHANGES_WAITING) {
      this.state = 'reviewing';
    } else if (id === RUN && instance !== null && (await runEnded(instance))) {
      this.state = 'reviewing';
    }
  }

  /** Focus in the message box, or a conversation tab chosen (SM-WL-1). */
  talk(): void {
    this.state = 'talking';
  }

  /**
   * The separator's keys (UX-A16): the conversation grows to the left, so ArrowLeft widens it; Home and End go
   * to the limits; Enter restores the state's default. Answers whether the key was used.
   */
  key(key: string): boolean {
    const now = this.share;
    let next: number;
    if (key === 'ArrowLeft') next = now + KEY_STEP;
    else if (key === 'ArrowRight') next = now - KEY_STEP;
    else if (key === 'Home') next = AGENT_SPLIT.min;
    else if (key === 'End') next = AGENT_SPLIT.max;
    else if (key === 'Enter') next = AGENT_SPLIT_DEFAULT[this.state];
    else return false;
    this.setShare(next);
    return true;
  }

  /** A drag: the conversation's share from the pointer's position across the width left. */
  dragTo(pointerX: number, leftEdge: number, rightEdge: number): void {
    const width = rightEdge - leftEdge;
    if (width <= 0) return;
    this.setShare(((rightEdge - pointerX) / width) * 100);
  }
}
