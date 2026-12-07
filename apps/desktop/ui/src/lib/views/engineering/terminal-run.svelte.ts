// A terminal within reach (SM-TM-1 to SM-TM-3) and a line handed to it to run (SM-MK-4).
//
// Opening goes through `openScreen`, which opens `terminal:<project id>` or brings it to the front. A line
// to run waits here, per project, until that project's terminal screen has its stream open; the screen
// takes the waiting lines and sends each with `projects.terminal_input`. No new backend command is used.
//
// spec: ordin-desktop/components/ScreensModule#SM-TM-3
// spec: ordin-desktop/components/ScreensModule#SM-MK-4
import { SvelteMap } from 'svelte/reactivity';

import type { BackendId } from '../../backend/backend';
import type { AppContext } from '../../shell/context';
import { openScreen } from '../../shell/open-item';
import { ScreenAreaState } from '../../shell/screen-area.svelte';
import { makeKey, parseKey } from '../../shell/screens';
import { ENGINEERING_SCREENS } from './screen-ids';

/** The lines waiting for a project's terminal, by project id, in the order they were asked for. */
export const terminalRuns = new SvelteMap<string, string[]>();

/** The first repository under each workspace's *Code* group, as the group last read it, by workspace id. */
export const firstRepositoryOf = new SvelteMap<string, string>();

/** Opens the project's terminal, or brings it to the front when it is open. */
export function openTerminal(app: AppContext, backend: BackendId, workspaceId: string | null, projectId: string): void {
  openScreen(app, backend, workspaceId, makeKey(ENGINEERING_SCREENS.terminal, projectId));
}

/** SM-MK-4: opens the project's terminal and leaves `line` for it to send once its stream is open. */
export function runInTerminal(app: AppContext, backend: BackendId, workspaceId: string | null, projectId: string, line: string): void {
  terminalRuns.set(projectId, [...(terminalRuns.get(projectId) ?? []), line]);
  openTerminal(app, backend, workspaceId, projectId);
}

/** Takes the lines waiting for the project's terminal; none are left behind. */
export function takeRuns(projectId: string): string[] {
  const lines = terminalRuns.get(projectId) ?? [];
  if (lines.length > 0) terminalRuns.delete(projectId);
  return lines;
}

/** The engineering screens whose instance starts with the project id. */
// SM-CP-1: a file's diff is a screen of its repository too.
// spec: ordin-desktop/components/ScreensModule#SM-CP-1
const PROJECT_SCREENS: readonly string[] = [ENGINEERING_SCREENS.codeEditor, ENGINEERING_SCREENS.changesWaiting, ENGINEERING_SCREENS.terminal, ENGINEERING_SCREENS.projectSettings, ENGINEERING_SCREENS.fileDiff];

/**
 * The repository in front (SM-CP-1, used by SM-TM-3): the project of the screen in front when it is a code
 * editor, *Changes waiting*, a terminal or project settings (each instance starts with the project id, and
 * a project id holds no colon); otherwise the first repository under the workspace's *Code* group; `null`
 * when the workspace has none.
 */
export function repositoryInFront(frontKey: string | null, workspaceId: string | null): string | null {
  if (frontKey !== null) {
    const { id, instance } = parseKey(frontKey);
    if (instance !== null && PROJECT_SCREENS.includes(id)) {
      const at = instance.indexOf(':');
      const projectId = at < 0 ? instance : instance.slice(0, at);
      if (projectId !== '') return projectId;
    }
  }
  return workspaceId === null ? null : (firstRepositoryOf.get(workspaceId) ?? null);
}

/** SM-TM-3: Ctrl+` on every system (Ctrl, not ⌘, on a Mac too), without Alt, Shift or ⌘. */
export function isTerminalShortcut(event: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>): boolean {
  if (!event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return false;
  return event.key === '`' || event.code === 'Backquote';
}

/**
 * SM-TM-3: on Ctrl+`, opens the terminal of the repository in front of the window's open workspace and
 * answers true; answers false (and opens nothing) for another key or when the workspace has no repository.
 */
export function terminalShortcut(app: AppContext, event: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>): boolean {
  if (!isTerminalShortcut(event)) return false;
  const backend = app.shell.openBackend;
  const workspace = app.shell.openWorkspace;
  const projectId = repositoryInFront(app.screens.front(ScreenAreaState.scope(backend, workspace)), workspace);
  if (projectId === null) return false;
  openTerminal(app, backend, workspace, projectId);
  return true;
}
