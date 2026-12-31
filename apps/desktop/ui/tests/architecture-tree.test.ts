// @vitest-environment happy-dom
// Architecture in the workspace tree (SM-RG-11), mounted over the fake transport.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import ArchitectureTreeGroup from '../src/lib/shell/ArchitectureTreeGroup.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import '../src/lib/views/register/register';
import { titleIdOf } from '../src/lib/shell/screens';
import { settle } from './support/fake-backend';
import { uid } from './support/ids';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = uid('ws');
const text = (el: Element | null): string => (el?.textContent ?? '').replace(/\s+/g, ' ').trim();

async function draw() {
  const { app } = await appWith((t) => t);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(ArchitectureTreeGroup as never, { target, props: { backend: app.local, workspaceId: WS } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await settle(5);
  flushSync();
  return { app, target, scope: ScreenAreaState.scope(app.local.id, WS) };
}
const row = (target: HTMLElement, name: string): HTMLButtonElement => {
  const found = [...target.querySelectorAll<HTMLButtonElement>('button.tree-row')].find((b) => text(b) === name);
  if (found === undefined) throw new Error(`no row ${name}`);
  return found;
};

describe('Architecture in the workspace tree', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-RG-11
  it('opens the element list, and each view as its own screen named after it', async () => {
    const { app, target, scope } = await draw();
    expect(target.querySelectorAll('button.tree-row')).toHaveLength(1);
    row(target, 'Architecture').click();
    flushSync();
    expect(app.screens.front(scope)).toBe('register');
    expect([...target.querySelectorAll('.tree-group button.tree-row')].map(text)).toEqual(['Inventory', 'Landscape map', 'Dependency map', 'Overlap heat map', 'Application portfolio', 'Matrix', 'Technology radar', 'Roadmap', 'Maturity assessment', 'Target architectures', 'Reference patterns', 'Architecture principles']);
    row(target, 'Technology radar').click();
    row(target, 'Roadmap').click();
    expect(app.screens.tabs(scope)).toEqual([{ key: 'register' }, { key: 'register:radar' }, { key: 'register:roadmap' }]);
    // The name comes from the key, so a tab opened again after a restart has it too.
    expect(['register', 'register:radar', 'register:roadmap', 'register:no-such-view'].map(titleIdOf)).toEqual(['register-heading', 'register-radar', 'register-roadmap', 'register-heading']);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-RG-11
  it('its arrow shows and hides the views without opening a screen', async () => {
    const { app, target, scope } = await draw();
    const arrow = target.querySelector<HTMLButtonElement>('.tree-toggle');
    arrow?.click();
    flushSync();
    expect(target.querySelector('[role="treeitem"]')?.getAttribute('aria-expanded')).toBe('true');
    arrow?.click();
    flushSync();
    expect(target.querySelector('.tree-group')).toBeNull();
    expect(app.screens.tabs(scope)).toEqual([]);
  });
});
