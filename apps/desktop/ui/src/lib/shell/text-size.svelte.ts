// The window's text size (ScreensModule.md SM-TS-1 to SM-TS-4): five steps from 90% to 150%, changed from
// the side rail's Text size menu or with Ctrl/⌘ +, − and 0, applied to the whole window and remembered on
// this computer as a view preference. The screens size their text in CSS pixels, so a root font size would
// leave most of it unchanged; the step is applied with the CSS `zoom` property on the document's root
// element, as SM-ZM-2 zooms a document's content.
//
// spec: ordin-desktop/components/ScreensModule#SM-TS-2
import { TEXT_SIZE_DEFAULT, TEXT_SIZES, type TextSizePercent, type ViewPrefs } from '../store/view-prefs';

/** Where the step is applied: the document's root element, or nothing outside a browser. */
export interface ZoomTarget {
  style: { zoom: string };
}

export class TextSize {
  percent = $state<TextSizePercent>(TEXT_SIZE_DEFAULT);
  #prefs: ViewPrefs;
  #target: ZoomTarget | null;

  constructor(prefs: ViewPrefs, target: ZoomTarget | null) {
    this.#prefs = prefs;
    this.#target = target;
    this.percent = prefs.textSize();
    this.#apply();
  }

  get canGrow(): boolean {
    return this.percent < TEXT_SIZES[TEXT_SIZES.length - 1]!;
  }
  get canShrink(): boolean {
    return this.percent > TEXT_SIZES[0];
  }

  set(percent: TextSizePercent): void {
    this.percent = percent;
    this.#prefs.setTextSize(percent);
    this.#apply();
  }
  /** One step larger; nothing at the largest step. */
  larger(): void {
    const at = TEXT_SIZES.indexOf(this.percent);
    if (at < TEXT_SIZES.length - 1) this.set(TEXT_SIZES[at + 1]!);
  }
  /** One step smaller; nothing at the smallest step. */
  smaller(): void {
    const at = TEXT_SIZES.indexOf(this.percent);
    if (at > 0) this.set(TEXT_SIZES[at - 1]!);
  }
  reset(): void {
    this.set(TEXT_SIZE_DEFAULT);
  }

  /**
   * SM-TS-4: Ctrl (⌘ on a Mac) with + (or =), − (or _) or 0, without Alt. Answers true when the key was taken,
   * so the caller prevents the WebView's own handling.
   */
  // spec: ordin-desktop/components/ScreensModule#SM-TS-4
  key(event: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey'>): boolean {
    if (!(event.ctrlKey || event.metaKey) || event.altKey) return false;
    if (event.key === '+' || event.key === '=') this.larger();
    else if (event.key === '-' || event.key === '_') this.smaller();
    else if (event.key === '0') this.reset();
    else return false;
    return true;
  }

  #apply(): void {
    if (this.#target === null) return;
    this.#target.style.zoom = this.percent === TEXT_SIZE_DEFAULT ? '' : String(this.percent / 100);
  }
}

const shared = new WeakMap<ViewPrefs, TextSize>();

/** The window's one text size for these view preferences, applied to the document's root element. */
export function textSizeFor(prefs: ViewPrefs): TextSize {
  let size = shared.get(prefs);
  if (size === undefined) {
    const root = typeof document === 'undefined' ? null : (document.documentElement as unknown as ZoomTarget);
    size = new TextSize(prefs, root);
    shared.set(prefs, size);
  }
  return size;
}
