// Registers the Register screen (ScreensModule.md SM-RG-1; picked up by lib/shell/load-registrations.ts).
// It is offered only when the backend answers its reads (SM-UP-1), so a build without the `register`
// switch offers neither the screen nor its rail entry.
//
// spec: ordin-desktop/components/ScreensModule#SM-RG-1
import { registerScreen } from '../../shell/screens';
import { REGISTER_READS, REGISTER_SCREEN, REGISTER_VIEWS } from './register-model';
import RegisterScreen from './RegisterScreen.svelte';

registerScreen({
  id: REGISTER_SCREEN,
  titleId: 'register-heading',
  instanceTitles: Object.fromEntries(REGISTER_VIEWS.map((v) => [v.view, v.label])),
  component: RegisterScreen,
  function: 'architecture',
  commands: [...REGISTER_READS],
});
