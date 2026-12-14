// @vitest-environment happy-dom
// The question card's recommendation (ScreensModule.md SM-AU-7): the recommended choice keeps its place and
// carries the words "Recommended" (text, not colour alone); nothing is preselected.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import Question from '../src/lib/blocks/kinds/Question.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import { settle } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = '0192f0a1-7c3e-7b2a-9d41-5e6f7a8b9c0d';
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();

async function draw(recommended: number | null) {
  const { app } = await appWith();
  const target = document.createElement('div');
  document.body.appendChild(target);
  const block = { kind: 'question', question: 'Which supplier?', choices: ['Kestrel', 'Acme', 'Northwind'], allow_other: false, ...(recommended === null ? {} : { recommended }) };
  drawn = mount(Question as never, { target, props: { backend: app.local, workspaceId: WS, blockId: 'q1', block } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  for (let i = 0; i < 3; i++) {
    await settle();
    flushSync();
  }
  return target;
}

describe('The recommended choice (SM-AU-7)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-AU-7
  it('Happy path — the card marks the recommendation in words beside that choice, which keeps its place', async () => {
    const target = await draw(2);
    const buttons = [...target.querySelectorAll<HTMLButtonElement>('.choices button')];
    expect(buttons.map((b) => clean(b.textContent))).toEqual(['Kestrel', 'Acme', 'Northwind']);
    const label = target.querySelector('.recommended') as HTMLElement;
    expect(clean(label.textContent)).toBe('Recommended');
    expect(buttons[1]?.getAttribute('aria-describedby')).toBe(label.id);
    expect(label.closest('.recommended-choice')?.textContent).toContain('Acme');
  });

  it('nothing is preselected: no choice is pressed, focused or marked current', async () => {
    const target = await draw(1);
    for (const b of target.querySelectorAll<HTMLButtonElement>('.choices button')) {
      expect(b.getAttribute('aria-pressed')).toBeNull();
      expect(b.getAttribute('aria-current')).toBeNull();
      expect(document.activeElement).not.toBe(b);
    }
  });

  it('without recommended the card is drawn as before', async () => {
    const target = await draw(null);
    expect(target.querySelector('.recommended')).toBeNull();
    expect(clean(target.textContent)).not.toContain('Recommended');
  });
});
