// @vitest-environment happy-dom
// The memory banner (ScreensModule.md SM-MW-1; ADR-147).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import MemoryBanner from '../src/lib/views/memory/MemoryBanner.svelte';
import { err, event, LOCAL, ok, settle } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const RUN = '0192a1c5-0000-7000-8000-000000000001';
const text = (el: Element | null): string => (el?.textContent ?? '').replace(/[⁨⁩]/g, '').trim();

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await settle();
    flushSync();
  }
}

async function draw(stop = ok({})) {
  const { app, transport } = await appWith((tr) => tr.on('runs.stop', stop));
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(MemoryBanner as never, { target, props: {} as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  let n = 0;
  return { target, transport, seq: () => ++n };
}

describe('The memory banner (SM-MW-1)', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-MW-1
  it('names the growing agent and stops its run', async () => {
    const { target, transport, seq } = await draw();
    expect(target.querySelector('[data-testid="memory-banner"]')).toBeNull();
    transport.emit(event(LOCAL, seq(), { kind: 'memory_alert', level: 'high', total_mb: 6200, unit: { kind: 'agent_session', mb: 5100, run_id: RUN, agent: 'Researcher' } } as never));
    await flush();
    const words = text(target.querySelector('.memory-banner .words'));
    expect(words).toContain('Researcher');
    expect(words).not.toMatch(/company/i);
    (target.querySelector('[data-testid="memory-stop"]') as HTMLButtonElement).click();
    await flush();
    expect(transport.sentOf('runs.stop').map((e) => e.input)).toEqual([{ run_id: RUN }]);
    expect(target.querySelector('[data-testid="memory-banner"]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MW-1
  it('a helper and Ordin itself have no stop button', async () => {
    const { target, transport, seq } = await draw();
    transport.emit(event(LOCAL, seq(), { kind: 'memory_alert', level: 'high', total_mb: 6200, unit: { kind: 'helper', mb: 5100, name: 'node' } } as never));
    await flush();
    expect(text(target.querySelector('.memory-banner .words'))).toContain('node');
    expect(target.querySelector('[data-testid="memory-stop"]')).toBeNull();
    transport.emit(event(LOCAL, seq(), { kind: 'memory_alert', level: 'clear', total_mb: 900 } as never));
    await flush();
    expect(target.querySelector('[data-testid="memory-banner"]')).toBeNull();
    transport.emit(event(LOCAL, seq(), { kind: 'memory_alert', level: 'high', total_mb: 6200, unit: { kind: 'ordin', mb: 6000 } } as never));
    await flush();
    expect(target.querySelector('[data-testid="memory-banner"]')).not.toBeNull();
    expect(target.querySelector('[data-testid="memory-stop"]')).toBeNull();
    (target.querySelector('[data-testid="memory-hide"]') as HTMLButtonElement).click();
    await flush();
    expect(target.querySelector('[data-testid="memory-banner"]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MW-1
  it('says when Ordin stopped a session itself', async () => {
    const { target, transport, seq } = await draw();
    transport.emit(event(LOCAL, seq(), { kind: 'memory_alert', level: 'critical_stopped', total_mb: 12000, unit: { kind: 'agent_session', mb: 9000, run_id: RUN, agent: 'Researcher' } } as never));
    await flush();
    expect(text(target.querySelector('.memory-banner .words'))).toContain('stopped the agent Researcher');
    expect(target.querySelector('[data-testid="memory-stop"]')).toBeNull();
  });

  // spec: ordin-desktop/components/ScreensModule#SM-MW-1
  it('a refused stop shows under the banner and the banner stays', async () => {
    const { target, transport, seq } = await draw(err('RUN_NOT_FOUND', 'That task has already ended.'));
    transport.emit(event(LOCAL, seq(), { kind: 'memory_alert', level: 'high', total_mb: 6200, unit: { kind: 'agent_session', mb: 5100, run_id: RUN, agent: 'Researcher' } } as never));
    await flush();
    (target.querySelector('[data-testid="memory-stop"]') as HTMLButtonElement).click();
    await flush();
    expect(target.querySelector('[data-testid="memory-banner"]')).not.toBeNull();
    expect(target.textContent).toContain('That task has already ended.');
  });
});
