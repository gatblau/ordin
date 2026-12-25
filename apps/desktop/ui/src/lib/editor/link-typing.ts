// Links offered while typing in the knowledge page's editor (ADR-152, ScreensModule.md SM-KN-OB-4 to
// SM-KN-OB-6): finding the open `[[` before the caret, and the text a chosen row writes.
//
// spec: ordin-desktop/components/ScreensModule#SM-KN-OB-4
// spec: ordin-desktop/components/ScreensModule#SM-KN-OB-5
// spec: ordin-desktop/components/ScreensModule#SM-KN-OB-6
import type { HeadingView, LinkTarget } from '../service-api/types.gen';

/** Where the program answers the two commands; `null` is an error, which closes the list silently. */
export interface LinkSource {
  targets(query: string): Promise<LinkTarget[] | null>;
  headings(pageId: string): Promise<HeadingView[] | null>;
}

/** The open `[[` in the text before the caret: its offset and the text typed after it. */
export interface OpenLink {
  at: number;
  query: string;
}

/**
 * The `[[` the caret is inside: the last one before the caret with no `]]` and no line break after it.
 * `\n` stands for a line break (and any other non-text piece) in `before`.
 */
export function openLink(before: string): OpenLink | null {
  const at = before.lastIndexOf('[[');
  if (at < 0) return null;
  const query = before.slice(at + 2);
  if (query.includes(']]') || query.includes('\n')) return null;
  return { at, query };
}

/** A name compared as the service compares names: trimmed, lower case, inner spaces as one. */
export const nameKey = (text: string): string => text.trim().toLocaleLowerCase().replace(/\s+/g, ' ');

/** SM-KN-OB-5: `[[<stem>]]` when `shown` equals `stem`, else `[[<stem>|<shown>]]`. */
export function linkText(target: LinkTarget, heading?: string): string {
  const to = heading === undefined ? target.stem : `${target.stem}#${heading}`;
  return target.shown === target.stem ? `[[${to}]]` : `[[${to}|${target.shown}]]`;
}

/** A row of the list: what it shows, the muted second part, its indent level, and the text it writes. */
export interface LinkRow {
  key: string;
  label: string;
  sub?: string;
  level?: number;
  write: string;
}

/** SM-KN-OB-4: one row per answer, `shown` with the `title` muted when the two differ. */
export const targetRows = (targets: readonly LinkTarget[]): LinkRow[] =>
  targets.map((r) => ({ key: `${r.page_id}:${r.shown}`, label: r.shown, ...(r.title !== r.shown ? { sub: r.title } : {}), write: linkText(r) }));

/**
 * SM-KN-OB-6: the row of the last answer whose `stem` equals the text before `#`, preferring the one shown by
 * its own stem.
 */
export const headingTarget = (targets: readonly LinkTarget[], stem: string): LinkTarget | null =>
  targets.find((r) => r.stem === stem && r.shown === r.stem) ?? targets.find((r) => r.stem === stem) ?? null;

/** SM-KN-OB-6: the headings whose name key starts with the text after `#`. */
export const headingRows = (target: LinkTarget, headings: readonly HeadingView[], typed: string): LinkRow[] =>
  headings
    .filter((h) => nameKey(h.text).startsWith(nameKey(typed)))
    .map((h, i) => ({ key: `${i}:${h.text}`, label: h.text, level: h.level, write: linkText(target, h.text) }));
