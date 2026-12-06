// SM-CG-3: **Review changes** on a file row opens *Changes waiting* scrolled to the file's first entry. The
// tree leaves the file here, by project, and the screen takes it once its entries are drawn.
//
// spec: ordin-desktop/components/ScreensModule#SM-CG-3
const wanted = new Map<string, string>();

/** Asks the next *Changes waiting* of `projectId` to scroll to `file`'s first entry. */
export function focusChangesOn(projectId: string, file: string): void {
  wanted.set(projectId, file);
}

/** The file asked for, once: a later opening scrolls nowhere. */
export function takeChangesFocus(projectId: string): string | null {
  const file = wanted.get(projectId) ?? null;
  wanted.delete(projectId);
  return file;
}

/** SM-CG-7.1: asks the next *Changes waiting* of `projectId` to scroll to `taskId`'s change set. */
// spec: ordin-desktop/components/ScreensModule#SM-CG-7
export function focusChangesOnTask(projectId: string, taskId: string): void {
  wanted.set(projectId, `${TASK_PREFIX}${taskId}`);
}

/** The prefix that marks a wanted task rather than a file. */
export const TASK_PREFIX = 'task:';
