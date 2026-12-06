// Registers the engineering screens (code editor, Changes waiting, terminal, project settings) under the
// identifiers below, each offered only when the backend answers every command it sends (SM-UP-1).
//
// The four screen identifiers below are SM-CU-2's. A screen key is `<id>:<instance>`: the editor's
// instance is `<project id>:<path>`, the others' is the project id.
//
// spec: ordin-desktop/components/ScreensModule#SM-UP-1
// spec: ordin-desktop/components/ScreensModule#SM-CU-2
import { registerScreen } from '../../shell/screens';
import ChangesWaiting from './ChangesWaiting.svelte';
import CodeEditor from './CodeEditor.svelte';
import CodeSettings from './CodeSettings.svelte';
import FileDiff from './FileDiff.svelte';
import ProjectSettings from './ProjectSettings.svelte';
import Terminal from './Terminal.svelte';

// The identifiers live in their own module, so a screen can name another without registering them all.
import { ENGINEERING_SCREENS } from './screen-ids';
export { ENGINEERING_SCREENS };

registerScreen({
  id: ENGINEERING_SCREENS.codeEditor,
  titleId: 'engineering-editor-title',
  component: CodeEditor,
  commands: ['projects.editor_open', 'projects.editor_close', 'projects.lsp_send', 'projects.save_file', 'files.preview'],
});
registerScreen({
  id: ENGINEERING_SCREENS.changesWaiting,
  titleId: 'engineering-changes-title',
  component: ChangesWaiting,
  commands: ['projects.review', 'projects.decide_entry'],
});
registerScreen({
  id: ENGINEERING_SCREENS.terminal,
  titleId: 'engineering-terminal-title',
  component: Terminal,
  commands: ['projects.terminal_open', 'projects.terminal_input', 'projects.terminal_resize', 'projects.terminal_close'],
});
registerScreen({
  id: ENGINEERING_SCREENS.projectSettings,
  titleId: 'engineering-settings-title',
  component: ProjectSettings,
  commands: ['projects.set_check_commands', 'projects.language_servers_answer', 'projects.answer_language_servers'],
});
// SM-CG-8.1: Code settings… for a workspace; the instance is the workspace id.
// spec: ordin-desktop/components/ScreensModule#SM-CG-8
registerScreen({
  id: ENGINEERING_SCREENS.codeSettings,
  titleId: 'code-settings',
  component: CodeSettings,
  commands: ['workspaces.code_settings', 'workspaces.set_workflow_commit', 'workspaces.links'],
});
// SM-CP-3: a file's diff, titled with the file's name (`openScreen`); the instance is `<project id>:<path>`.
// spec: ordin-desktop/components/ScreensModule#SM-CP-3
registerScreen({
  id: ENGINEERING_SCREENS.fileDiff,
  titleId: 'file-diff-title',
  component: FileDiff,
  commands: ['projects.diff'],
});
