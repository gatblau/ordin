// Registers the principles screen (ScreensModule.md SM-AU-3; picked up by lib/shell/load-registrations.ts).
// Its instance is the workspace id; it is offered only when the backend answers its commands (SM-UP-1).
//
// spec: ordin-desktop/components/ScreensModule#SM-AU-3
import { registerScreen } from '../../shell/screens';
import { PRINCIPLES_SCREEN } from './principles-model.svelte';
import PrinciplesScreen from './PrinciplesScreen.svelte';

registerScreen({
  id: PRINCIPLES_SCREEN,
  titleId: 'tree-principles',
  component: PrinciplesScreen,
  commands: ['workspaces.principles', 'workspaces.set_principles', 'workspaces.set_autonomy'],
});
