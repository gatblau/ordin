<script lang="ts">
  // `plan_progress`: three layers (11 §5.4) from the store's run or crew: *Now*, the steps, and *What
  // happened*. The same words are used everywhere progress is shown. A step is a symbol and a word, never
  // colour alone.
  //
  // spec: ordin-desktop/components/ScreensModule#ADR-111
  // spec: ordin-desktop/components/ScreensModule#SM-PG-2
  // spec: ordin-desktop/components/ScreensModule#SM-PG-3
  // spec: ordin-desktop/components/ScreensModule#SM-PG-4
  // spec: ordin-desktop/components/ScreensModule#SM-PG-6
  // spec: ordin-desktop/components/ScreensModule#SM-PG-7
  import { formatNumber } from '../../format/intl';
  import { t } from '../../i18n/fluent';
  import { stateMessageId } from '../../i18n/run-state';
  import type { ServiceError, StepMark } from '../../service-api/types.gen';
  import { getApp } from '../../shell/context';
  import { answers } from '../../backend/groups';
  import { openScreen } from '../../shell/open-item';
  import { ScreenAreaState } from '../../shell/screen-area.svelte';
  import { makeKey, SCREEN_IDS } from '../../shell/screens';
  import Icon from '../../icons/Icon.svelte';
  import ErrorLine from '../../views/ErrorLine.svelte';
  import RememberedInRun from '../../views/fixed/RememberedInRun.svelte';
  import ActivityDot from '../ActivityDot.svelte';
  import AskButton from '../AskButton.svelte';
  import { isWaitingForServer } from '../ask';
  import type { KindProps } from '../types';

  let { backend, workspaceId, block }: KindProps<'plan_progress'> = $props();
  const app = getApp();

  let showHappened = $state(false);
  let busy = $state(false);
  let error = $state<ServiceError | null>(null);

  const run = $derived(block.subject.kind === 'run' ? backend.runs.get(block.subject.run_id) : undefined);
  const crew = $derived(block.subject.kind === 'crew_run' ? backend.crews.get(block.subject.crew_run_id) : undefined);
  // SM-PG-6: a run's card starts from what the run has already done.
  $effect(() => {
    if (block.subject.kind === 'run') void backend.seedRun(block.subject.run_id);
  });

  // SM-PG-7: a crew's card draws one row per member run of its newest round, re-read on each new round.
  let members = $state<{ runId: string; name: string | null }[]>([]);
  let crewError = $state<ServiceError | null>(null);
  const crewRound = $derived(crew?.round ?? 0);
  async function loadCrew(crewRunId: string): Promise<void> {
    if (!answers(backend, 'crews.get')) return;
    const out = await backend.handle.call('crews.get', { crew_run_id: crewRunId });
    if (out.kind !== 'ok') {
      crewError = out.error;
      return;
    }
    crewError = null;
    const newest = out.result.rounds.reduce<(typeof out.result.rounds)[number] | undefined>((top, r) => (top === undefined || r.number > top.number ? r : top), undefined);
    const known = members;
    members = (newest?.member_runs ?? []).map((runId) => ({ runId, name: known.find((m) => m.runId === runId)?.name ?? null }));
    for (const m of members) if (m.name === null) void loadMember(m.runId);
  }
  async function loadMember(runId: string): Promise<void> {
    const out = await backend.handle.call('runs.get', { run_id: runId });
    backend.seedRunFrom(runId, out.kind === 'ok' ? out.result : null);
    if (out.kind !== 'ok') return;
    const agent = out.result.run.agent;
    if (agent.kind !== 'agent_instance' || !answers(backend, 'agents.get')) return;
    const a = await backend.handle.call('agents.get', { agent_instance_id: agent.agent_instance_id });
    if (a.kind === 'ok') members = members.map((m) => (m.runId === runId ? { ...m, name: a.result.instance.display_name } : m));
  }
  $effect(() => {
    const subject = block.subject;
    void crewRound;
    if (subject.kind === 'crew_run') void loadCrew(subject.crew_run_id);
  });
  /** A member's *Now* sentence: its `now` step's line, else its newest progress line, else none. */
  function memberNow(runId: string): string | null {
    const r = backend.runs.get(runId);
    const now = r?.plan?.steps.find((s) => s.mark === 'now');
    if (now !== undefined) return now.line;
    const last = r?.progressLines.findLast((l) => l.kind === 'line');
    return last !== undefined && last.kind === 'line' ? last.line : null;
  }
  function openMember(runId: string): void {
    openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.run, runId));
  }

  const stoppableGroup = $derived(block.subject.kind === 'run' ? 'runs' : 'crews');
  // SM-PG-2: a run that completed has finished its plan, so a step the agent never marked is drawn as done.
  // SM-PG-5: once a later step is now or done, an earlier step still marked next is drawn as done.
  // spec: ordin-desktop/components/ScreensModule#SM-PG-2
  // spec: ordin-desktop/components/ScreensModule#SM-PG-5
  const steps = $derived.by(() => {
    const sorted = run?.plan?.steps.slice().sort((a, b) => a.position - b.position) ?? [];
    const started = sorted.reduce((top, s) => (s.mark === 'now' || s.mark === 'done' ? Math.max(top, s.position) : top), -Infinity);
    return sorted.map((s) =>
      (run?.state === 'completed' && (s.mark === 'next' || s.mark === 'now')) || (s.mark === 'next' && s.position < started)
        ? { ...s, mark: 'done' as StepMark }
        : s,
    );
  });
  const nowStep = $derived(steps.find((s) => s.mark === 'now'));
  const runState = $derived(run?.state ?? crew?.state);
  const stoppable = $derived(run !== undefined ? ['queued', 'running', 'paused'].includes(run.state) : crew !== undefined && ['starting', 'running', 'paused'].includes(crew.state));
  const lines = $derived(run?.progressLines.flatMap((l) => (l.kind === 'line' ? [l.line] : [])) ?? []);

  // The colour of a run state's label, as the prototype's run states draw them (scene `runs`, V6).
  const stateTone = (state: string): string =>
    state === 'completed' || state === 'finished'
      ? 'done'
      : ['failed', 'interrupted', 'killed'].includes(state)
        ? 'failed'
        : ['paused', 'stopped_at_limit', 'no_reply', 'abandoned', 'escalated'].includes(state)
          ? 'waiting'
          : '';
  const symbol: Record<StepMark, string> = { done: '✓', now: '▶', next: '○', skipped: '↷' };
  const word = (mark: StepMark): string =>
    mark === 'done' ? t('progress-step-done') : mark === 'now' ? t('progress-step-now') : mark === 'skipped' ? t('progress-step-skipped') : t('progress-step-next');
  // SM-PG-4: a known total above zero gives a whole percentage, never above 100.
  const countLine = $derived.by(() => {
    const c = run?.count;
    if (c === undefined || c === null) return null;
    if (c.total === undefined || c.total === null || c.total <= 0) return t('progress-count-so-far', { done: formatNumber(c.done) });
    const percent = Math.min(100, Math.floor((c.done * 100) / c.total));
    return t('progress-count-percent', { done: formatNumber(c.done), total: formatNumber(c.total), percent: formatNumber(percent) });
  });

  // SM-PG-4: elapsed from when the window first saw the run to its end, or to now, redrawn each second while running.
  let now = $state(Date.now());
  $effect(() => {
    if (run?.state !== 'running') return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  const elapsed = $derived.by(() => {
    const from = run?.startedAt === undefined ? NaN : Date.parse(run.startedAt);
    if (Number.isNaN(from)) return null;
    const to = run?.endedAt !== undefined ? Date.parse(run.endedAt) : now;
    const seconds = Math.max(0, Math.floor((to - from) / 1000));
    return seconds < 60
      ? t('progress-running-for-seconds', { seconds: formatNumber(seconds) })
      : t('progress-running-for', { minutes: formatNumber(Math.floor(seconds / 60)) });
  });
  // SM-PG-4: the newest progress line, while the run is working.
  const doing = $derived(run?.state === 'running' ? (lines.at(-1) ?? null) : null);

  // SM-PG-3: Review opens the run's screen; on that screen it would open itself, so it is not drawn there.
  const runScreenKey = $derived(block.subject.kind === 'run' ? makeKey(SCREEN_IDS.run, block.subject.run_id) : block.subject.kind === 'crew_run' ? makeKey(SCREEN_IDS.crew, block.subject.crew_run_id) : null);
  const onItsScreen = $derived(runScreenKey !== null && app.screens.front(ScreenAreaState.scope(backend.id, workspaceId)) === runScreenKey);

  async function stop(): Promise<void> {
    if (busy || isWaitingForServer(backend)) return;
    busy = true;
    const subject = block.subject;
    const out =
      subject.kind === 'run'
        ? await backend.handle.call('runs.stop', { run_id: subject.run_id })
        : subject.kind === 'crew_run'
          ? await backend.handle.call('crews.stop', { crew_run_id: subject.crew_run_id })
          : null;
    busy = false;
    if (out === null) return;
    error = out.kind === 'error' ? out.error : null;
  }

  function review(): void {
    const subject = block.subject;
    if (subject.kind === 'run') openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.run, subject.run_id));
    else if (subject.kind === 'crew_run') openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.crew, subject.crew_run_id));
  }
</script>

<div class="block-plan-progress">
  <p class="now" aria-live="polite">
    {#if runState === 'running'}<ActivityDot />{/if}
    {#if nowStep !== undefined}
      {t('progress-now', { sentence: nowStep.line, n: formatNumber(nowStep.position), total: formatNumber(steps.length) })}
    {:else if runState !== undefined}
      <span class="state-label {stateTone(runState)}">{t(stateMessageId(runState))}</span>
    {/if}
    {#if elapsed !== null}<span class="elapsed">{elapsed}</span>{/if}
  </p>
  {#if block.subject.kind === 'crew_run'}
    {#if members.length > 0}
      <ul class="members">
        {#each members as member (member.runId)}
          {@const memberRun = backend.runs.get(member.runId)}
          {@const sentence = memberNow(member.runId)}
          {@const agent = member.name ?? t('screen-run')}
          <li>
            <button type="button" class="member" onclick={() => openMember(member.runId)}>
              <span class="line">{sentence !== null ? t('progress-member-now', { agent, sentence }) : agent}</span>
              {#if memberRun !== undefined}<span class="state-label {stateTone(memberRun.state)}">{t(stateMessageId(memberRun.state))}</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if crewError !== null && block.subject.kind === 'crew_run'}
      {@const crewRunId = block.subject.crew_run_id}
      <ErrorLine error={crewError} onretry={() => void loadCrew(crewRunId)} />
    {/if}
  {/if}
  {#if steps.length > 0}
    <div class="step-bar" aria-hidden="true">
      {#each steps as step (step.id)}<span class="segment {step.mark}"></span>{/each}
    </div>
  {/if}
  {#if doing !== null}<p class="doing">{t('progress-doing', { line: doing })}</p>{/if}
  {#if countLine !== null}<p class="count-line">{countLine}</p>{/if}
  {#if steps.length > 0}
    <ol class="steps">
      {#each steps as step (step.id)}
        <li class={step.mark}><span class="state-label" class:done={step.mark === 'done'}><span aria-hidden="true">{symbol[step.mark]}</span> {word(step.mark)}</span> <span class="line">{step.line}</span></li>
      {/each}
    </ol>
  {/if}
  <div class="actions">
    {#if stoppable && backend.groups.has(stoppableGroup)}
      <button type="button" disabled={busy || isWaitingForServer(backend)} onclick={() => void stop()}><Icon name="stop" />{t('progress-stop-note')}</button>
    {/if}
    {#if !onItsScreen}<button type="button" onclick={review}>{t('block-review')}</button>{/if}
    <button type="button" aria-expanded={showHappened} onclick={() => (showHappened = !showHappened)}>{t('progress-show-what-happened')}</button>
    <AskButton {backend} {workspaceId} labelId="block-ask-about-this" text={t('block-ask-text-progress')} />
  </div>
  {#if showHappened}
    {#if lines.length > 0}
      <ul class="happened">
        {#each lines as line, index (index)}<li>{line}</li>{/each}
      </ul>
    {:else}
      <p>{t('progress-no-activity')}</p>
    {/if}
    {#if block.subject.kind === 'run' && answers(backend, 'memory.remembered_in_run')}
      <RememberedInRun {backend} runId={block.subject.run_id} {workspaceId} running={run?.state === 'running'} refreshKey={run?.progressLines.length ?? 0} />
    {/if}
  {/if}
  <ErrorLine {error} />
</div>

<style>
  /* Three layers (scenes `progress`, `runs`): *Now* first, then one row per step with its state label. */
  .block-plan-progress {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .block-plan-progress > p {
    margin: 0;
  }
  .now {
    font-weight: 600;
  }
  .elapsed {
    margin-inline-start: var(--space-sm);
    font-weight: 400;
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .step-bar {
    display: flex;
    gap: 3px;
  }
  .step-bar .segment {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: var(--color-line-strong);
  }
  .step-bar .segment.done {
    background: var(--color-done);
  }
  .step-bar .segment.now {
    background: var(--color-accent);
  }
  .doing {
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .count-line {
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .steps li {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
    flex-wrap: wrap;
    font-size: 14px;
  }
  .steps li.now .line {
    font-weight: 600;
  }
  .steps li:is(.next, .skipped) .line {
    color: var(--color-text-muted);
  }
  .members {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .member {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
    flex-wrap: wrap;
    font-size: 14px;
    text-align: start;
  }
  .happened {
    margin: 0;
    padding-inline-start: 18px;
    font-size: 13px;
    color: var(--color-text-secondary);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
  }
</style>
