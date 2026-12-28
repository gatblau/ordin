// @vitest-environment happy-dom
// The table of one principle at its greatest size (ScreensModule.md SM-RG-40): a table of 2,000 rows is
// drawn within 200 ms, its first rows at once and the others as the person comes to them. Run alone, so that other test files do not take its time.
import { flushSync, mount, unmount, type Component } from 'svelte';
import { beforeAll, expect, it } from 'vitest';

import ArchitecturePrinciples from '../src/lib/views/register/ArchitecturePrinciples.svelte';
import type { RegisterHandle } from '../src/lib/views/register/register-model';
import { loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

const P = 'p-1';
const RESULTS = ['departs', 'accepted', 'not_assessed', 'follows'] as const;
const rows = Array.from({ length: 2_000 }, (_, n) => ({
  principle: { id: P, name: 'Buy before build' }, element: { id: `e-${n}`, name: `Item ${n}`, core_type: 'application' }, result: RESULTS[n % 4],
  assessment: n % 4 === 2 ? null : { id: `a-${n}`, result: 'departs', note: 'Built here.', made_at: `2026-12-${String((n % 27) + 1).padStart(2, '0')}T10:00:00Z`, made_by: 'person', earlier_wording: false },
  exception: n % 4 === 1 ? { id: `x-${n}`, reason: 'Moves', ends_on: '2027-03-31', ended: false, initiative: null } : null, element_changed_at: null, suggestion: null, second: null,
}));
const summary = [{ principle: { id: P, name: 'Buy before build', code: null, area: 'application', strength: 'must' }, follows: 500, not_relevant: 0, accepted: 500, departs: 500, departs_explained: 0, not_assessed: 500, total: 2_500, by_agent: 0, earlier_wording: 0, suggested: 0 }];
const record = { kind: 'principle', id: P, name: 'Buy before build', area: 'application', strength: 'must', state: 'agreed', agreed_at: '2026-12-27T10:00:00Z', statement: 'Buy.', applies_to: { types: ['application'], tags: [] } };
const figure = (key: string, value: unknown) => ({ key, label: key, value, drill_down: null });

// spec: ordin-desktop/components/ScreensModule#SM-RG-40
it('draws a table of 2,000 rows within 200 ms, and every row by the time the person is at the end', async () => {
  const proc = (globalThis as unknown as { process: { cpuUsage(previous?: { user: number; system: number }): { user: number; system: number } } }).process;
  const runs: number[] = [];
  const later: number[] = [];
  for (let run = 0; run < 8; run++) {
    // The rows are held back, so that only the drawing of them is measured.
    let give: () => void = () => undefined;
    const held = new Promise<void>((done) => (give = done));
    const handle = {
      call: async (command: string, input: { params?: { results?: string[] } }) => {
        if (command === 'register.get_planning') return { kind: 'ok', result: { record: { record, meta: null, tier: 'local', revision: null }, children: [], names: [], clashed_by: [], conflict: null } };
        const all = input.params?.results === undefined;
        if (all) await held;
        return { kind: 'ok', result: { tier: 'local', revision: null, figures: [figure('summary', summary), figure('rows', all ? rows : [])], truncated: true } };
      },
    } as unknown as RegisterHandle;
    const target = document.createElement('div');
    document.body.appendChild(target);
    const part = mount(ArchitecturePrinciples as unknown as Component<Record<string, unknown>>, { target, props: { handle, register: 'Mine', tier: 'local', chosen: P } });
    const settle = async (): Promise<void> => {
      for (let n = 0; n < 5; n++) await new Promise((done) => setTimeout(done, 0));
      flushSync();
    };
    await settle();
    const show = target.querySelector<HTMLSelectElement>('select[name="show"]');
    if (show === null) throw new Error(target.textContent ?? '');
    show.value = 'all';
    show.dispatchEvent(new Event('change', { bubbles: true }));
    await settle();
    const before = proc.cpuUsage();
    give();
    await settle();
    const used = proc.cpuUsage(before);
    runs.push((used.user + used.system) / 1000);
    const drawn = (): number => target.querySelectorAll('tr[data-id]').length;
    expect(drawn()).toBe(100);
    expect(target.querySelector('table')?.getAttribute('aria-rowcount')).toBe('2001');
    // happy-dom measures nothing, so each scroll is at the end; one run goes all the way down.
    for (let part = 2; run === 0 && part <= 20; part++) {
      const from = proc.cpuUsage();
      target.querySelector('.scroll')?.dispatchEvent(new Event('scroll'));
      flushSync();
      const took = proc.cpuUsage(from);
      later.push((took.user + took.system) / 1000);
      expect(drawn()).toBe(part * 100);
    }
    void unmount(part);
    target.remove();
  }
  expect(Math.min(...runs), `CPU ms per run: ${runs.map((r) => r.toFixed(0)).join(', ')}`).toBeLessThan(200);
  expect(Math.max(...later), `CPU ms per further part: ${later.map((r) => r.toFixed(0)).join(', ')}`).toBeLessThan(200);
});
