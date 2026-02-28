// @vitest-environment happy-dom
// SM-WF-16: one page, and Run runs — the summary, the inputs filled on the screen, the folded limits and
// history, no ⋯ menu, and Run opening the run's progress at once.
// spec: ordin-desktop/components/ScreensModule#SM-WF-16
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { APP_KEY } from '../src/lib/shell/context';
import { ScreenAreaState } from '../src/lib/shell/screen-area.svelte';
import WorkflowScreen from '../src/lib/views/authoring/WorkflowScreen.svelte';
import { hello, LOCAL, ok, R1_GROUPS, settle } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const WS = '0192f0a1-7c3e-7b2a-9d41-5e6f7a8b9c0d';
const WF = '0192f400-0000-7000-8000-000000000001';
const RUN = '0192f400-0000-7000-8000-0000000000r1';
const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const agentStep = (position: string, agent: string, line: string, asks_first = false) => ({ kind: 'agent', agent, position, line, asks_first, ordin_checks: false, uses: [] });
const view = {
  agents: [
    { agent: { kind: 'agent_instance', agent_instance_id: 'i1' }, key: 'd', presence: 'present' },
    { agent: { kind: 'agent_instance', agent_instance_id: 'i2' }, key: 's', presence: 'present' },
  ],
  file: {
    agents: [
      { id: 'a1', key: 'd', name: 'Design reviewer', repository: { profile_key: 'ordin' }, role: 'reviews', version: '1' },
      { id: 'a2', key: 's', name: 'Security reviewer', repository: { profile_key: 'ordin' }, role: 'checks', version: '1' },
    ],
    format: 3,
    inputs: [{ kind: 'text', label: 'Topic', required: true }],
    limits: { agents_at_once: 2, external_action_agents: [], failure_repeat_limit: 2, max_rounds: 10, wall_clock_minutes: 60 },
    name: 'New design review',
    origin: 'Drafted by Ordin from your request',
    purpose: 'Review a new design',
    steps: [agentStep('1', 'd', 'Summarise'), agentStep('2a', 's', 'Check security'), agentStep('2b', 'd', 'Check cost'), agentStep('3', 'd', 'Write the note', true)],
  },
  version: 2,
  versions: [
    { version: 2, saved_at: '2026-02-28T10:00:00Z', change_note: 'Split the reviews' },
    { version: 1, saved_at: '2026-02-28T09:00:00Z', change_note: 'Drafted' },
  ],
  workflow: { id: WF, name: 'New design review', origin: 'own', state: 'saved', workspace_id: WS, created_at: '2026-02-28T09:00:00Z' },
};
const facts = { estimate: { band: 'medium', min_turns: 15, max_turns: 21, typical_day_permille: 100, based_on: [], ask_first: false }, maxima: { max_rounds: 11, wall_clock_minutes: 480, failure_repeat_limit: 3 } };

async function flush(): Promise<void> {
  for (let i = 0; i < 6; i++) {
    await settle();
    flushSync();
  }
}

async function draw() {
  const { app, transport } = await appWith((t) =>
    t
      .on('service.hello', ok(hello(LOCAL, R1_GROUPS)))
      .on('workflows.get', ok(view))
      .on('workflows.run_facts', ok(facts))
      .on('workflows.start', ok({ crew_run_id: RUN })),
  );
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(WorkflowScreen as never, { target, props: { backend: app.local, workspaceId: WS, instance: WF } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  await flush();
  return { app, target, transport };
}
const runButton = (target: HTMLElement) => target.querySelector<HTMLButtonElement>('[data-testid=workflow-run-now]');

describe('SM-WF-16 — one page, and Run runs', () => {
  it('says what happens before Run: agents and steps, the same-time steps, the limits, the step that asks first, the estimate', async () => {
    const { target } = await draw();
    const box = clean(target.querySelector('[data-testid=workflow-what-happens]')?.textContent);
    expect(box).toContain('What happens when you run it');
    expect(box).toContain('2 agents work through 4 steps: Design reviewer and Security reviewer.');
    expect(box).toContain('Steps 2a and 2b run at the same time.');
    expect(box).toContain('Stops after 60 minutes or 10 rounds.');
    expect(box).toContain('Asks you before step 3.');
    expect(box).toContain('Medium use');
    // No Agents section and no ⋯ menu on the screen.
    expect([...target.querySelectorAll('h3')].map((h) => clean(h.textContent))).not.toContain('Agents');
    expect(target.querySelector('[aria-haspopup="menu"]')).toBeNull();
  });

  it('Run waits for the required input, then starts at once with the inputs and limits, and opens the progress', async () => {
    const { app, target, transport } = await draw();
    expect(runButton(target)?.disabled).toBe(true);
    expect(clean(target.querySelector('#workflow-run-why')?.textContent)).toBe('Fill in “Topic” first.');
    // SM-WF-19: the sentence is at the field, as an alert, and both the field and Run point at it.
    // spec: ordin-desktop/components/ScreensModule#SM-WF-19
    const why = target.querySelector('#workflow-run-why')!;
    expect(why.getAttribute('role')).toBe('alert');
    expect(why.closest('.field')?.querySelector('#wf-input-Topic')).not.toBeNull();
    expect(target.querySelector('#wf-input-Topic')?.getAttribute('aria-invalid')).toBe('true');
    expect(target.querySelector('#wf-input-Topic')?.getAttribute('aria-describedby')).toBe('workflow-run-why');
    expect(runButton(target)?.getAttribute('aria-describedby')).toBe('workflow-run-why');
    expect(target.querySelector('.run .secondary.small')).toBeNull();
    const field = target.querySelector<HTMLInputElement>('#wf-input-Topic')!;
    field.value = 'Payments redesign';
    field.dispatchEvent(new Event('input', { bubbles: true }));
    await flush();
    expect(runButton(target)?.disabled).toBe(false);
    expect(target.querySelector('#workflow-run-why')).toBeNull();
    runButton(target)?.click();
    await flush();
    expect(transport.sentOf('workflows.start')[0]?.input).toEqual({
      workflow_id: WF,
      version: 2,
      inputs: [{ label: 'Topic', value: { kind: 'text', text: 'Payments redesign' } }],
      limits: { max_rounds: 10, wall_clock_minutes: 60, failure_repeat_limit: 2 },
    });
    expect(transport.sentOf('workflows.run')).toHaveLength(0);
    // The run's progress opens in front.
    const scope = ScreenAreaState.scope(app.local.id, WS);
    expect(app.screens.tabs(scope).map((t) => t.key)).toContain(`crew:${RUN}`);
  });

  it('Limits fold to one line with the estimate; + stops at the maximum limit without naming the company', async () => {
    const { target } = await draw();
    const limits = target.querySelector('[data-testid=workflow-limits]') as HTMLDetailsElement;
    expect(clean(limits.querySelector('summary')?.textContent)).toBe('Limits · Medium use');
    expect(clean(limits.textContent)).not.toMatch(/company/i);
    const rounds = [...limits.querySelectorAll('.limit')][1] as HTMLElement;
    const plus = rounds.querySelector<HTMLButtonElement>('button[aria-label="Raise"]')!;
    plus.click();
    await flush();
    expect(clean(rounds.querySelector('output')?.textContent)).toBe('11');
    expect(plus.getAttribute('aria-disabled')).toBe('true');
    expect(plus.title).toBe('This is the maximum limit.');
    plus.click();
    await flush();
    expect(clean(rounds.querySelector('output')?.textContent)).toBe('11');
  });

  it('History folds the versions to one line', async () => {
    const { target } = await draw();
    expect(clean(target.querySelector('[data-testid=workflow-history] summary')?.textContent)).toBe('History · 2 versions');
  });
});
