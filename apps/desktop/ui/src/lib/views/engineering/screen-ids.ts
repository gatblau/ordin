// The engineering screens' identifiers (SM-CU-2), registered by `register.ts`.
//
// spec: ordin-desktop/components/ScreensModule#SM-CU-2
export const ENGINEERING_SCREENS = {
  codeEditor: 'code-editor',
  changesWaiting: 'changes-waiting',
  terminal: 'terminal',
  projectSettings: 'project-settings',
  codeSettings: 'code-settings',
  // SM-CP-3: a file's diff, opened from the Commit pane; the instance is `<project id>:<path>`.
  // spec: ordin-desktop/components/ScreensModule#SM-CP-3
  fileDiff: 'file-diff',
} as const;
