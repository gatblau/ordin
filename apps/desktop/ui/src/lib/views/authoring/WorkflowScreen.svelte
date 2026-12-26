<script lang="ts">
  // spec: ordin-desktop/components/ScreensModule#SM-WF-19
  // The workflow screen and its editor (SM-NS-5; instance = the workflow id). Icons per V8.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-NS-5
  // spec: ordin-desktop/components/ScreensModule#SM-WF-6
  // spec: ordin-desktop/components/ScreensModule#SM-WF-7
  // spec: ordin-desktop/components/ScreensModule#SM-WF-10
  // spec: ordin-desktop/components/ScreensModule#SM-WF-11
  // spec: ordin-desktop/components/ScreensModule#SM-WF-16
  import { onMount, tick } from 'svelte';

  import { answers } from '../../backend/groups';
  import { formatDate, formatList, formatPercent } from '../../format/intl';
  import { stripIsolates, t } from '../../i18n/fluent';
  import type { ListSource, SourceLink, StepUse2, WorkflowFileStep } from '../../service-api/types.gen';
  import type { ScreenProps } from '../../shell/screens';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  // spec: ordin-desktop/components/ScreensModule#SM-IB-1
  import SaveButtons from '../SaveButtons.svelte';
  import Icon from '../../icons/Icon.svelte';
  import { appOrNull } from '../fixed/util';
  import { openScreen } from '../../shell/open-item';
  import { makeKey, SCREEN_IDS } from '../../shell/screens';
  import DocumentBrowser from '../tasks/DocumentBrowser.svelte';
  import { documentLine, documentRoots } from '../tasks/document-names';
  import WorkflowDiagram from './WorkflowDiagram.svelte';
  import { putInMessageBox } from '../../shell/MessageBox.svelte';
  import {
    APPLICATION_CHECKS,
    currentVersion,
    folderKey,
    hasWorkflowAction,
    takeWorkflowAction,
    WorkflowController,
    LIMIT_KEYS,
    type AddChoice,
    type LimitKey,
    type Address,
    type DeciderChoice,
  } from './workflow.svelte';

  let { backend, workspaceId, instance }: ScreenProps = $props();
  const workflowId = instance ?? '';
  // The app context is read while the screen is set up; Svelte's getContext answers nothing in a callback.
  const app = appOrNull();
  // SM-OS-3: a removed workflow's tabs close, wherever they are open.
  // SA-SM-WF-03: share, send back and keep as own raise no workspace_changed, so the tree is told to read again.
  const treeReads = (): void => {
    const ws = c.view?.workflow.workspace_id;
    if (ws !== undefined) backend.workspaceRevisions.set(ws, backend.workspaceRevision(ws) + 1);
  };
  // SM-WF-16: a started run's progress opens in front, as a started crew's does (11 §5.7).
  const started = (crewRunId: string): void => {
    if (app !== null) openScreen(app, backend.id, workspaceId, makeKey(SCREEN_IDS.crew, crewRunId), { inFront: true });
  };
  const c = new WorkflowController(backend.handle, workflowId, workspaceId, () => app?.screens.closeScreensFor('workflow', workflowId), treeReads, started);
  const local = $derived(backend.kind === 'local');

  // SM-WF-16 item 3: a document input is chosen with the document browser, as the `form` block chooses one.
  let links = $state.raw<SourceLink[]>([]);
  let browsing = $state<{ label: string } | null>(null);
  let root = $state<HTMLElement | null>(null);
  const places = $derived(workspaceId === null ? [] : (backend.trees.get(workspaceId)?.places ?? []));
  const roots = $derived(documentRoots(places, links));
  const fieldId = (label: string): string => `wf-input-${label.replace(/[^A-Za-z0-9_-]/g, '_')}`;
  async function focusField(label: string): Promise<void> {
    await tick();
    root?.querySelector<HTMLElement>(`#${CSS.escape(fieldId(label))}`)?.focus();
  }
  async function chooseFile(label: string, placeId: string, path: string): Promise<void> {
    browsing = null;
    c.values[label] = { kind: 'place_file', place_id: placeId, relative_path: path };
    await focusField(label);
  }

  onMount(() => {
    void c.load();
    if (workspaceId !== null && answers(backend, 'workspaces.links')) {
      void backend.handle.call('workspaces.links', { workspace_id: workspaceId }).then((out) => {
        if (out.kind === 'ok') links = out.result;
      });
    }
  });

  // SM-WF-3: an action chosen in the tree's menu starts once the workflow is read, also on a screen already open.
  // spec: ordin-desktop/components/ScreensModule#SM-WF-3
  $effect(() => {
    if (c.view === null || !hasWorkflowAction(workflowId)) return;
    const action = takeWorkflowAction(workflowId);
    if (action === 'export' && !local) return;
    if (action === 'run') {
      // SM-WF-3: **Run…** in the tree opens the screen at its first empty required input, else at **Run**.
      const label = c.firstMissingInput;
      if (label !== null) void focusField(label);
      else void tick().then(() => root?.querySelector<HTMLElement>('[data-testid=workflow-run-now]')?.focus());
    } else if (action !== null) c.perform(action);
  });

  // SM-WF-16 item 2: what happens when it runs, from the outline and the facts.
  function agentSteps(steps: WorkflowFileStep[]): WorkflowFileStep[] {
    return steps.flatMap((s) =>
      s.kind === 'agent' ? [s] : s.kind === 'if' ? s.paths.flatMap((p) => agentSteps(p.steps)) : s.kind === 'for_each' || s.kind === 'repeat_until' ? agentSteps(s.steps) : [],
    );
  }
  const happens = $derived.by(() => {
    const file = c.view?.file;
    if (file === undefined) return null;
    const all = agentSteps(file.steps);
    const together = groupsOf(file.steps).find((g) => g.length > 1);
    return {
      agents: file.agents.length,
      steps: all.length,
      names: formatList(file.agents.map((a) => a.name)),
      together: together === undefined ? null : formatList(together.map((s) => s.position)),
      asks: all.filter((s) => s.kind === 'agent' && s.asks_first).map((s) => s.position),
      checks: all.filter((s) => s.kind === 'agent' && s.ordin_checks).length,
    };
  });
  const estimate = $derived(c.facts?.estimate ?? null);
  const LIMIT_WORDS: Record<LimitKey, [string, string]> = {
    wall_clock_minutes: ['workflow-limit-minutes', 'minutes'],
    max_rounds: ['workflow-limit-rounds', 'rounds'],
    failure_repeat_limit: ['workflow-limit-failures', 'count'],
  };

  const presence = (agentKey: string) => c.view?.agents.find((a) => a.key === agentKey)?.presence;
  const agentName = (agentKey: string): string => c.view?.file.agents.find((a) => a.key === agentKey)?.name ?? agentKey;

  // SM-WF-8: the diagram replaces the list while the screen is open; opening the editor shows the list.
  // spec: ordin-desktop/components/ScreensModule#SM-WF-8
  let showDiagram = $state(false);
  $effect(() => {
    if (c.editing) showDiagram = false;
  });

  /** A check's words: catalogue keys are kebab-case, so `list_has_items` reads `workflow-check-list-has-items`. */
  const checkKey = (check: string): string => `workflow-check-${check.replaceAll('_', '-')}`;
  /** A block's heading, worded as SM-WF-6 words it (no position). */
  function headline(step: WorkflowFileStep): string {
    switch (step.kind) {
      case 'agent':
        return `${agentName(step.agent)}: ${step.line}`;
      case 'if': {
        const d = step.decided_by;
        const words = d.by === 'application' ? t(checkKey(d.check), { step: d.step }) : d.words;
        return t(d.by === 'person' ? 'workflow-block-ask-me' : 'workflow-block-if', { words });
      }
      case 'for_each':
        return t('workflow-block-for-each', { list: listWords(step.list), max: step.max_items });
      case 'repeat_until': {
        const d = step.decided_by;
        const words = d.by === 'application' ? t(checkKey(d.check), { step: d.step }) : d.words;
        return t('workflow-block-repeat', { words, max: step.max_times });
      }
      case 'run_workflow':
        return t('workflow-block-run', { name: step.workflow });
    }
  }
  /** The words of a step or block in the diagram (SM-WF-9). */
  const diagramWords = (step: WorkflowFileStep): string => `${step.position} ${headline(step)}`;
  const listWords = (list: ListSource): string => ('input' in list ? list.input : t('workflow-uses-step', { step: list.step }));
  const useWords = (use: StepUse2): string =>
    'input' in use ? `“${use.input}”` : 'step' in use ? t('workflow-uses-step', { step: use.step }) : t('workflow-uses-item');
  /** The number same-time positions share (`2` of `2a`); `null` without a letter. */
  const sharedNumber = (position: string): string | null => /^(.*\d)[a-z]$/i.exec(position)?.[1] ?? null;
  /**
   * SM-WF-6, amended 2026-02-28: consecutive steps of one list that share a number (2a, 2b) form one group,
   * drawn as a branch the way an If's paths are; every other step is a group of its own.
   */
  const groupsOf = (steps: WorkflowFileStep[]): WorkflowFileStep[][] => {
    const groups: WorkflowFileStep[][] = [];
    let key: string | null = null;
    for (const step of steps) {
      const shared = sharedNumber(step.position);
      const last = groups[groups.length - 1];
      if (shared !== null && shared === key && last !== undefined) last.push(step);
      else groups.push([step]);
      key = shared;
    }
    return groups;
  };

  // SM-WF-7: the choices of a block's fields.
  const deciderOf = (step: WorkflowFileStep): DeciderChoice =>
    step.kind === 'if' || step.kind === 'repeat_until' ? (step.decided_by.by === 'application' ? step.decided_by.check : step.decided_by.by) : 'ordin';
  const sourceKey = (list: ListSource): string => ('input' in list ? `input:${list.input}` : `step:${list.step}`);
  const sourceOf = (key: string): ListSource => (key.startsWith('input:') ? { input: key.slice(6) } : { step: key.slice(5) });
  const sameAddress = (a: Address | null, b: Address): boolean => a !== null && a.length === b.length && a.every((n, i) => n === b[i]);
  const ADD_CHOICES: Array<[AddChoice, string]> = [
    ['agent', 'workflow-add-agent'],
    ['if', 'workflow-add-if'],
    ['ask_me', 'workflow-add-ask-me'],
    ['for_each', 'workflow-add-for-each'],
    ['repeat_until', 'workflow-add-repeat'],
    ['run_workflow', 'workflow-add-run'],
  ];
  function chooseAdd(list: Address, select: HTMLSelectElement): void {
    const choice = select.value as AddChoice | '';
    select.value = '';
    if (choice === '') return;
    if (choice === 'agent') putInMessageBox(stripIsolates(t('workflow-add-agent-ask')));
    else void c.add(list, choice);
  }
  // Run another workflow offers the workspace's other workflows: read once a block of that kind is being changed.
  $effect(() => {
    if (c.editing && c.draft !== null && JSON.stringify(c.draft.steps).includes('"kind":"run_workflow"')) void c.loadOtherWorkflows();
  });
</script>

{#snippet stepList(steps: WorkflowFileStep[])}
  <ol class="steps">
    {#each groupsOf(steps) as group, g (g)}
      {#if group.length > 1}
        <!-- SM-WF-6, amended 2026-02-28: steps that run at the same time, side by side like an If's paths. -->
        <li class="block together" data-testid="workflow-same-time">
          <span class="secondary small">{t('workflow-same-time')}</span>
          <ol class="paths">
            {#each group as member, m (m)}<li class="path">{@render stepList([member])}</li>{/each}
          </ol>
        </li>
      {:else}
      {@const step = group[0] as WorkflowFileStep}
      {#if step.kind === 'agent'}
        <li class="step">
          <span class="number">{step.position}</span>
          <span class="step-body">
            <span><b>{agentName(step.agent)}</b>: {step.line}</span>
            <!-- SM-CG-8.3: a coding step reads "Changes code in [repository]". -->
            <!-- spec: ordin-desktop/components/ScreensModule#SM-CG-8
            -->
            {#if step.code_in}<span class="secondary small" data-testid="workflow-step-changes-code">{t('workflow-step-changes-code', { repository: c.repositoryNames[step.code_in] ?? step.code_in })}</span>{/if}
            {#if step.uses.length > 0}<span class="secondary small">{t('workflow-uses', { uses: step.uses.map(useWords).join(', ') })}</span>{/if}
            {#if step.asks_first || step.ordin_checks || (step.if_it_fails !== undefined && step.if_it_fails !== 'ordin_takes_over')}
              <span class="marks">
                {#if step.asks_first}<span class="mark"><Icon name="info" />{t('workflow-asks-first')}</span>{/if}
                {#if step.ordin_checks}<span class="mark"><Icon name="check" />{t('workflow-ordin-checks')}</span>{/if}
                {#if step.if_it_fails === 'skip_it'}<span class="mark">{t('workflow-if-fails-skip')}</span>{/if}
                {#if step.if_it_fails === 'ask_me'}<span class="mark">{t('workflow-if-fails-ask')}</span>{/if}
              </span>
            {/if}
          </span>
        </li>
      {:else}
        <li class="block" data-kind={step.kind}>
          <span class="block-head">
            <span class="number">{step.position}</span>
            <span class="step-body">
              <b>{headline(step)}</b>
              {#if step.kind === 'if' && step.decided_by.by !== 'person'}
                <span class="secondary small">{t(step.decided_by.by === 'ordin' ? 'workflow-decided-by-ordin' : 'workflow-decided-by-app')}</span>
              {/if}
            </span>
          </span>
          {#if step.kind === 'if'}
            <ol class="paths">
              {#each step.paths as path, p (p)}
                <li class="path">
                  <span class="path-name">{path.name}</span>
                  {#if path.steps.length === 0}<span class="secondary small">{t('workflow-path-empty')}</span>{:else}{@render stepList(path.steps)}{/if}
                </li>
              {/each}
            </ol>
          {:else if step.kind === 'for_each' || step.kind === 'repeat_until'}
            {@render stepList(step.steps)}
          {/if}
        </li>
      {/if}
      {/if}
    {/each}
  </ol>
{/snippet}

{#snippet problemLines(position: string)}
  {#each c.problemsAt(position) as problem, i (i)}<p class="problem" role="alert">{t(problem.message_id, problem.args)}</p>{/each}
{/snippet}

{#snippet moves(at: Address, count: number, label: string)}
  {@const index = at[at.length - 1] ?? 0}
  <button type="button" class="small" aria-label={`${t('workflow-move-up')} · ${label}`} disabled={index === 0} onclick={() => c.moveStep(at, -1)}>{t('workflow-move-up')}</button>
  <button type="button" class="small" aria-label={`${t('workflow-move-down')} · ${label}`} disabled={index === count - 1} onclick={() => c.moveStep(at, 1)}>{t('workflow-move-down')}</button>
{/snippet}

{#snippet editList(steps: WorkflowFileStep[], list: Address)}
  <ol class="steps">
    {#each steps as step, i (i)}
      {@const at = [...list, i]}
      {@const label = step.position !== '' ? step.position : headline(step)}
      {#if step.kind === 'agent'}
        <li class="step editing" class:invalid={c.problemsAt(step.position).length > 0}>
          <span class="number">{step.position}</span>
          <span class="step-edit">
            <input type="text" class="line" value={step.line} aria-label={`${step.position} · ${agentName(step.agent)}`} oninput={(e) => c.setStepLine(at, e.currentTarget.value)} />
            {#if c.codingRepositories.length > 0 || step.code_in}
              <!-- SM-CG-8.4: the step's Repository; None makes it a step that changes no code. -->
              <!-- spec: ordin-desktop/components/ScreensModule#SM-CG-8
              -->
              <label class="field">
                {t('workflow-step-repository')}
                <select data-testid="workflow-step-repository" value={step.code_in ?? ''} onchange={(e) => c.setStepCodeIn(at, e.currentTarget.value === '' ? null : e.currentTarget.value)}>
                  <option value="">{t('workflow-step-repository-none')}</option>
                  {#each c.codingRepositories as place (place)}
                    <option value={place}>{c.repositoryNames[place] ?? place}</option>
                  {/each}
                  {#if step.code_in && !c.codingRepositories.includes(step.code_in)}
                    <option value={step.code_in}>{c.repositoryNames[step.code_in] ?? step.code_in}</option>
                  {/if}
                </select>
              </label>
            {/if}
            {@render problemLines(step.position)}
            <span class="step-buttons">
              {@render moves(at, steps.length, label)}
              <button type="button" class="small danger" onclick={() => c.removeStep(at)}>{t('workflow-remove-step')}</button>
            </span>
          </span>
        </li>
      {:else}
        <li class="block editing" data-kind={step.kind} class:invalid={c.problemsAt(step.position).length > 0}>
          <span class="block-head">
            <span class="number">{step.position}</span>
            <span class="step-edit">
              <b>{headline(step)}</b>
              {#if step.kind === 'if' || step.kind === 'repeat_until'}
                <label class="field">
                  {t('workflow-decided-by')}
                  <select value={deciderOf(step)} onchange={(e) => c.setDecidedBy(at, e.currentTarget.value as DeciderChoice)}>
                    <option value="ordin">{t('workflow-decided-by-ordin')}</option>
                    {#each APPLICATION_CHECKS as check (check)}
                      <option value={check}>{t(checkKey(check), { step: step.decided_by.by === 'application' ? step.decided_by.step : '…' })}</option>
                    {/each}
                    <option value="person">{t('workflow-key-me')}</option>
                  </select>
                </label>
                {#if step.decided_by.by === 'application'}
                  {@const earlier = c.earlierSteps(at)}
                  <select value={step.decided_by.step} aria-label={t('workflow-decided-by')} onchange={(e) => c.setDeciderStep(at, e.currentTarget.value)}>
                    {#if !earlier.includes(step.decided_by.step)}<option value={step.decided_by.step}>{step.decided_by.step}</option>{/if}
                    {#each earlier as position (position)}<option value={position}>{t('workflow-uses-step', { step: position })}</option>{/each}
                  </select>
                {:else}
                  <input type="text" value={step.decided_by.words} minlength="1" maxlength="200" aria-label={`${label} · ${t('workflow-decided-by')}`} oninput={(e) => c.setWords(at, e.currentTarget.value)} />
                {/if}
              {/if}
              {#if step.kind === 'for_each'}
                {@const choices = c.listChoices(list, i)}
                <select value={sourceKey(step.list)} aria-label={`${label} · ${t('workflow-add-for-each')}`} onchange={(e) => c.setList(at, sourceOf(e.currentTarget.value))}>
                  {#if !choices.some((s) => sourceKey(s) === sourceKey(step.list))}<option value={sourceKey(step.list)}>{listWords(step.list)}</option>{/if}
                  {#each choices as source (sourceKey(source))}<option value={sourceKey(source)}>{listWords(source)}</option>{/each}
                </select>
              {/if}
              {#if step.kind === 'for_each' || step.kind === 'repeat_until'}
                {@const max = step.kind === 'for_each' ? step.max_items : step.max_times}
                <span class="stepper" role="group" aria-label={`${label} · ${max}`}>
                  <button type="button" class="small" aria-label={`− · ${label}`} disabled={max <= 1} onclick={() => c.setMax(at, max - 1)}>−</button>
                  <span aria-live="polite">{max}</span>
                  <button type="button" class="small" aria-label={`+ · ${label}`} disabled={max >= c.maxOf(step)} onclick={() => c.setMax(at, max + 1)}>+</button>
                </span>
              {/if}
              {#if step.kind === 'run_workflow'}
                <select value={step.workflow} aria-label={`${label} · ${t('workflow-add-run')}`} onchange={(e) => c.setCallee(at, e.currentTarget.value)}>
                  {#if !c.otherWorkflows.some((w) => w.name === step.workflow)}<option value={step.workflow}>{step.workflow}</option>{/if}
                  {#each c.otherWorkflows as other (other.workflow_id)}<option value={other.name}>{other.name}</option>{/each}
                </select>
              {/if}
              {@render problemLines(step.position)}
              <span class="step-buttons">
                {@render moves(at, steps.length, label)}
                <button type="button" class="small danger" onclick={() => c.askRemove(at)}>{t('workflow-remove-block')}</button>
              </span>
              {#if sameAddress(c.askingRemove, at)}
                <span class="question" role="group" aria-label={t('workflow-remove-block-question')}>
                  {t('workflow-remove-block-question')}
                  <button type="button" class="danger" onclick={() => c.confirmRemove()}>{t('workflow-remove-block')}</button>
                  <button type="button" onclick={() => c.keepBlock()}>{t('workflow-keep-block')}</button>
                </span>
              {/if}
            </span>
          </span>
          {#if step.kind === 'if'}
            <ol class="paths">
              {#each step.paths as path, p (p)}
                <li class="path">
                  <input type="text" class="path-name" value={path.name} minlength="1" maxlength="40" aria-label={`${label} · ${path.name}`} oninput={(e) => c.setPathName(at, p, e.currentTarget.value)} />
                  {@render editList(path.steps, [...at, p])}
                </li>
              {/each}
            </ol>
            {#if c.canAddChoice(step)}<button type="button" class="small" onclick={() => c.addChoice(at)}>{t('workflow-add-choice')}</button>{/if}
          {:else if step.kind === 'for_each' || step.kind === 'repeat_until'}
            {@render editList(step.steps, [...at, 0])}
          {/if}
        </li>
      {/if}
    {/each}
    <li class="add">
      <select aria-label={t('workflow-add')} value="" onchange={(e) => chooseAdd(list, e.currentTarget)}>
        <option value="" disabled>{t('workflow-add')}</option>
        {#each ADD_CHOICES as [choice, key] (choice)}<option value={choice}>{t(key)}</option>{/each}
      </select>
    </li>
  </ol>
{/snippet}

<section class="workflow" aria-labelledby="workflow-heading" bind:this={root}>
  <div class="head">
    <div class="title">
      <h2 id="workflow-heading" tabindex="-1" data-region-focus>{c.view?.file.name ?? ''}</h2>
      {#if c.view !== null}
        {#if c.view.file.purpose !== ''}<p>{c.view.file.purpose}</p>{/if}
        <p class="secondary small">{c.view.file.origin}{#if c.view.version !== null && c.view.version !== undefined} · {t('workflow-version-of', { version: c.view.version })}{/if}</p>
      {/if}
    </div>
    {#if c.view !== null && !c.editing && !c.imported && answers(backend, 'workflows.start')}
      {@const blocked = c.runBlocked}
      <div class="run">
        <!-- SM-WF-16 item 1: the screen's one main action; Run runs. -->
        <button type="button" class="primary" data-testid="workflow-run-now" disabled={blocked !== null || c.starting} aria-describedby={blocked === null ? undefined : 'workflow-run-why'} onclick={() => void c.start()}><Icon name="play" />{t('workflow-run-now')}</button>
        <!-- SM-WF-19: a missing input is said at its field; only a missing agent is said beside Run. -->
        {#if blocked !== null && blocked.id !== 'workflow-run-needs-input'}<span id="workflow-run-why" class="secondary small">{t(blocked.id, blocked.args)}</span>{/if}
        <ErrorLine error={c.startError} />
      </div>
    {/if}
  </div>
  <ErrorLine error={c.error} onretry={() => void c.load()} />
  {#if c.view !== null}
    {@const view = c.view}
    {#if view.workflow.shared && !c.editing}
      {@const shared = view.workflow.shared}
      {@const origin = t(`signin-kind-${shared.host}`)}
      <div class="band">
        <p><Icon name={shared.host === 'github' ? 'gh' : 'gl'} />{t('workflow-shared-band', { origin, repository: shared.repository, folder: shared.folder, date: formatDate(shared.followed_date), by: shared.followed_by })}</p>
        {#if shared.changed_here_not_sent}
          <p>{t('workflow-changed-here')}</p>
          <button type="button" data-default="true" onclick={() => void c.sendBack()}>{t('workflow-send-back')}</button>
          <button type="button" onclick={() => void c.keepAsOwn()}>{t('workflow-keep-own')}</button>
        {/if}
      </div>
      {#if shared.newer_in_repository}
        <div class="band">
          <p>{t('workflow-newer', { origin })}</p>
          {#if shared.changed_here_not_sent}<p>{t('workflow-newer-both')}</p>{/if}
          <button type="button" data-default="true" onclick={() => void c.useNewer()}>{t('workflow-use-newer')}</button>
        </div>
      {/if}
    {/if}
    {#if c.sentBack}<p class="secondary" role="status">{t('workflow-sent-back')}</p>{/if}
    {#if c.shareSent}<p class="secondary" role="status">{t('workflow-share-sent')}</p>{/if}
    {#if c.renamedFrom !== null}<p class="secondary" role="status">{t('workflow-renamed-from', { name: c.renamedFrom })}</p>{/if}
    {#if c.savedAs !== null}<p class="secondary" role="status">{t('workflow-saved-as', { version: c.savedAs })}</p>{/if}
    {#each c.importNotices as notice, i (i)}<p class="notice">{t(notice.message_id, notice.args)}</p>{/each}
    {#if c.imported}
      <div class="band">
        <p>{t('workflow-imported-band')}</p>
        <button type="button" data-default="true" onclick={() => void c.saveImported()}>{t('workflow-save-to-workspace')}</button>
        <button type="button" onclick={() => void c.discardImported()}>{t('workflow-discard')}</button>
      </div>
    {/if}

    {#if !c.editing}
      <!-- SM-WF-16: the tree menu's actions open their panel here, at the top of the screen. -->
    {#if c.panel === 'rename'}
      <div class="panel" role="group" aria-label={t('workflow-rename')}>
        <label>
          {t('workflow-rename-field')}
          <input type="text" bind:value={c.renameName} minlength="1" maxlength="80" />
        </label>
        {#if c.renameEmpty}<p class="problem" role="alert">{t('workflow-rename-empty')}</p>{/if}
        <ErrorLine error={c.panelError} />
        <button type="button" data-default="true" onclick={() => void c.rename()}>{t('workflow-rename-verb')}</button>
        <button type="button" onclick={() => c.closePanel()}>{t('confirm-cancel')}</button>
      </div>
    {:else if c.panel === 'duplicate'}
      <div class="panel" role="group" aria-label={t('workflow-duplicate')}>
        <label>
          {t('workflow-rename-field')}
          <input type="text" bind:value={c.duplicateName} maxlength="80" />
        </label>
        <label>
          {t('workflow-duplicate-to')}
          <select bind:value={c.duplicateTo}>
            {#each c.workspaceChoices as space (space.id)}<option value={space.id}>{space.name}</option>{/each}
          </select>
        </label>
        <ErrorLine error={c.panelError} />
        <button type="button" data-default="true" disabled={c.duplicateName.trim() === ''} onclick={() => void c.duplicate()}>{t('workflow-duplicate-verb')}</button>
        <button type="button" onclick={() => c.closePanel()}>{t('confirm-cancel')}</button>
      </div>
    {:else if c.panel === 'export'}
      <div class="panel" role="group" aria-label={t('workflow-export')}>
        <p>{t('workflow-export-note')}</p>
        <ErrorLine error={c.panelError} />
        <button type="button" data-default="true" onclick={() => void c.export()}>{t('workflow-export')}</button>
        <button type="button" onclick={() => c.closePanel()}>{t('confirm-cancel')}</button>
      </div>
    {:else if c.panel === 'share'}
      <div class="panel" role="group" aria-label={t('workflow-share')}>
        <p>{t('workflow-share-note')}</p>
        {#if c.shareFoldersRead && c.shareFolders.length === 0 && c.panelError === null}
          <p>{t('workflow-share-no-folder')}</p>
        {:else}
          <label>
            {t('workflow-share-folder')}
            <select bind:value={c.shareFolder}>
              {#each c.shareFolders as folder (folderKey(folder))}
                <option value={folderKey(folder)}>{t('workflow-share-folder-line', { origin: t(`signin-kind-${folder.host}`), repository: folder.repository, folder: folder.folder })}</option>
              {/each}
            </select>
          </label>
        {/if}
        <ErrorLine error={c.panelError} onretry={() => c.openPanel('share')} />
        <button type="button" data-default="true" disabled={c.shareFolder === ''} onclick={() => void c.share()}>{t('workflow-share-verb')}</button>
        <button type="button" onclick={() => c.closePanel()}>{t('confirm-cancel')}</button>
        <p class="secondary small">{t('workflow-share-asks')}</p>
      </div>
    {:else if c.panel === 'remove'}
      <ConfirmDialog
        title={t('workflow-remove-title', { name: view.file.name })}
        body={t('workflow-remove-body')}
        verb={t('workflow-remove')}
        onconfirm={() => void c.remove()}
        oncancel={() => c.closePanel()}
      />
    {/if}

      {#each view.file.agents as agent (agent.key)}
        {#if presence(agent.key) === 'missing'}<p class="notice">{agent.name} — {t('workflow-agent-missing')}</p>{/if}
        {#if presence(agent.key) === 'other_version'}<p class="notice">{agent.name} — {t('workflow-agent-other-version')}</p>{/if}
      {/each}
      {#if happens !== null && !c.imported}
        <!-- SM-WF-16 item 2: what a crew plan said, read before Run. -->
        <div class="happens" role="note" aria-labelledby="workflow-happens-heading" data-testid="workflow-what-happens">
          <h3 id="workflow-happens-heading">{t('workflow-what-happens')}</h3>
          <ul>
            <li>{t('workflow-happens-agents', { agents: happens.agents, steps: happens.steps, names: happens.names })}</li>
            {#if happens.together !== null}<li>{t('workflow-happens-together', { steps: happens.together })}</li>{/if}
            <li>{t('workflow-happens-limits', { minutes: c.limits.wall_clock_minutes, rounds: c.limits.max_rounds })}</li>
            {#if happens.asks.length > 0}<li>{t('workflow-happens-asks', { steps: formatList(happens.asks) })}</li>{/if}
            {#if c.codingPlaces(view.file).length > 0}
              <li data-testid="workflow-code-happens">{view.file.commit_when_finishes && c.commitAllowed ? t('workflow-code-commits-to-branch', { branch: c.branchFor(view.file.name) }) : t('workflow-code-review-at-end')}</li>
            {/if}
            {#if estimate !== null}<li>{t('workflow-happens-estimate', { band: t(`block-estimate-${estimate.band}`), percent: formatPercent(estimate.typical_day_permille / 1000) })}</li>{/if}
          </ul>
        </div>
      {/if}
    {/if}

    {#if c.editing && c.draft !== null && c.codingPlaces().length > 0}
      <!-- SM-CG-8.2: Commit when it finishes, off by default; disabled where the workspace does not allow it. -->
      <!-- spec: ordin-desktop/components/ScreensModule#SM-CG-8
      -->
      <label class="commit-switch">
        <input
          type="checkbox"
          role="switch"
          data-testid="workflow-commit-when-finishes"
          checked={c.draft.commit_when_finishes === true}
          disabled={!c.commitAllowed}
          aria-describedby={c.commitAllowed ? undefined : 'workflow-commit-not-allowed'}
          onchange={(e) => c.setCommitWhenFinishes(e.currentTarget.checked)}
        />
        {t('workflow-commit-when-finishes')}
      </label>
      {#if !c.commitAllowed}<p id="workflow-commit-not-allowed" class="secondary small">{t('workflow-commit-not-allowed')}</p>{/if}
    {/if}

    {#if c.editing && c.draft !== null}
      {#each c.notices as notice, i (i)}<p class="notice">{t(notice.message_id, notice.args)}</p>{/each}
      {#each c.unplacedProblems as problem, i (i)}<p class="problem" role="alert">{t(problem.message_id, problem.args)}</p>{/each}
    {/if}

    {#if (c.editing ? c.draft?.inputs : view.file.inputs)?.length}
      <h3>{t('workflow-asks-for')}</h3>
      {#if c.editing && c.draft !== null}
        <ul class="inputs editing">
          {#each c.draft.inputs as input, i (i)}
            <li><input type="text" value={input.label} aria-label={input.label} oninput={(e) => c.setInputLabel(i, e.currentTarget.value)} /></li>
          {/each}
        </ul>
      {:else}
        <!-- SM-WF-16 item 3: the inputs are filled in here, for the next Run. -->
        <div class="fields">
          {#each view.file.inputs as input (input.label)}
            {@const id = fieldId(input.label)}
            {@const value = c.values[input.label] ?? null}
            {@const missing = c.runBlocked?.id === 'workflow-run-needs-input' && c.firstMissingInput === input.label}
            <div class="field">
              <label for={id}>{input.label}{#if input.required} <span class="required">{t('workflow-input-required')}</span>{/if}</label>
              {#if input.kind === 'document'}
                <span class="document-picker">
                  {#if value !== null && typeof value === 'object' && value.kind === 'place_file'}<span class="chosen-name">{documentLine(roots, value.place_id, value.relative_path)}</span>{/if}
                  <button type="button" {id} aria-haspopup="dialog" aria-invalid={missing ? 'true' : undefined} aria-describedby={missing ? 'workflow-run-why' : undefined} onclick={() => (browsing = { label: input.label })}>{value === null ? t('task-form-choose-document') : t('task-form-change-document')}</button>
                </span>
              {:else if input.kind === 'list'}
                <textarea {id} rows="3" required={input.required} aria-invalid={missing ? 'true' : undefined} aria-describedby={missing ? 'workflow-run-why' : undefined} value={typeof value === 'string' ? value : ''} oninput={(e) => (c.values[input.label] = e.currentTarget.value)}></textarea>
              {:else}
                <input {id} type="text" required={input.required} aria-invalid={missing ? 'true' : undefined} aria-describedby={missing ? 'workflow-run-why' : undefined} value={typeof value === 'string' ? value : ''} oninput={(e) => (c.values[input.label] = e.currentTarget.value)} />
              {/if}
              {#if missing}<p id="workflow-run-why" class="field-missing" role="alert">{t('workflow-run-needs-input', { label: input.label })}</p>{/if}
            </div>
          {/each}
        </div>
      {/if}
    {/if}

    <div class="steps-heading">
      <h3>{t('workflow-steps')}</h3>
      {#if !c.editing}
        <button type="button" class="small" aria-pressed={showDiagram} onclick={() => (showDiagram = !showDiagram)}>
          {t(showDiagram ? 'workflow-show-list' : 'workflow-show-diagram')}
        </button>
      {/if}
    </div>
    {#if c.editing && c.draft !== null}
      {@render editList(c.draft.steps, [])}
      <label class="note">
        {t('workflow-change-note')}
        <input type="text" bind:value={c.changeNote} required />
      </label>
      <div class="actions">
        <SaveButtons verb={t('doc-save')} blocked={c.changeNote.trim() === ''} onsave={() => c.save()} oncancel={() => c.cancel()} />
        {#if c.askingDiscard}
          <span class="question" role="group" aria-label={t('doc-discard-question')}>
            {t('doc-discard-question')}
            <button type="button" onclick={() => c.discardChanges()}>{t('doc-discard-verb')}</button>
            <button type="button" onclick={() => c.keepChanging()}>{t('doc-keep-changing')}</button>
          </span>
        {/if}
      </div>
    {:else}
      <!-- The list stays in the page for screen readers while the diagram shows (SM-WF-8). -->
      <div class:visually-hidden={showDiagram}>{@render stepList(view.file.steps)}</div>
      {#if showDiagram}
        <WorkflowDiagram name={view.file.name} steps={view.file.steps} words={diagramWords} />
        <p class="secondary small">{t('workflow-diagram-note')}</p>
      {/if}

      <!-- SM-WF-16 item 5: the limits for the next Run, folded; the company is never named. -->
      <details class="fold" data-testid="workflow-limits">
        <summary>{estimate === null ? t('workflow-limits-summary-plain') : t('workflow-limits-summary', { band: t(`block-estimate-${estimate.band}`) })}</summary>
        {#each LIMIT_KEYS as key (key)}
          {@const [id, arg] = LIMIT_WORDS[key]}
          {@const atMax = c.limits[key] >= c.limitMax(key)}
          <div class="limit">
            <span>{t(id, { [arg]: c.limits[key] })}</span>
            <span class="stepper">
              <button type="button" class="small" aria-label={t('workflow-limit-lower')} title={t('workflow-limit-lower')} disabled={c.limits[key] <= 1} onclick={() => c.stepLimit(key, -1)}>−</button>
              <output aria-live="polite">{c.limits[key]}</output>
              <button type="button" class="small" aria-label={t('workflow-limit-raise')} title={atMax ? t('workflow-limit-at-maximum') : t('workflow-limit-raise')} aria-disabled={atMax} onclick={() => { if (!atMax) c.stepLimit(key, 1); }}>+</button>
            </span>
          </div>
        {/each}
        {#if estimate !== null && happens !== null}
          <p><strong>{t(`block-estimate-${estimate.band}`)}</strong> — {t('block-estimate-day', { percent: formatPercent(estimate.typical_day_permille / 1000) })}</p>
          <p class="secondary small">{t('workflow-estimate-basis', { steps: happens.steps, checks: happens.checks })}</p>
          <details class="inner">
            <summary class="small">{t('workflow-estimate-details')}</summary>
            <p class="small">{t('block-estimate-turns', { min: estimate.min_turns, max: estimate.max_turns })}</p>
          </details>
        {/if}
      </details>

      {#if view.versions.length > 0}
        <!-- SM-WF-16 item 6: the versions, folded. -->
        <details class="fold" data-testid="workflow-history">
          <summary>{t('workflow-history-summary', { versions: view.versions.length })}</summary>
          <ul class="list-rows">
            {#each view.versions as line (line.version)}
              <li class="list-row">
                <span class="grow">{t('workflow-version-line', { version: line.version, date: formatDate(line.saved_at), note: line.change_note })}</span>
                {#if line.version !== currentVersion(view)}<button type="button" class="small" onclick={() => void c.restore(line.version)}>{t('workflow-restore')}</button>{/if}
              </li>
            {/each}
          </ul>
        </details>
      {/if}
    {/if}
  {/if}
  {#if browsing !== null}
    {@const open = browsing}
    <DocumentBrowser {backend} {roots} label={open.label} onchoose={(place, path) => void chooseFile(open.label, place, path)} oncancel={() => { browsing = null; void focusField(open.label); }} />
  {/if}
  <div class="live" aria-live="polite">{c.announcer.text}</div>
</section>

<style>
  /* SM-WF-19: the missing input's sentence at its field, in the error colour. */
  .field-missing {
    margin: 0;
    color: var(--color-danger);
    font-size: 13px;
  }
  /* SM-WF-16: the header holds the name and Run; the summary is a tinted note box; inputs sit label
     beside field; the limits and the history fold to one line each. */
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-10);
  }
  .head .title {
    flex: 1 1 280px;
    min-width: 0;
  }
  .head .title > * {
    margin: 0;
  }
  .head h2 {
    font-size: 19px;
    margin-block-end: var(--space-04);
  }
  .run {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-02);
    max-width: 280px;
    text-align: end;
  }
  .happens {
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
    background: var(--color-accent-soft);
    padding: var(--space-sm) var(--space-10);
  }
  .happens h3 {
    margin: 0 0 var(--space-04);
  }
  .happens ul {
    margin: 0;
    padding-inline-start: 18px;
    font-size: 14px;
  }
  .fields {
    display: flex;
    flex-direction: column;
  }
  .field {
    display: grid;
    grid-template-columns: minmax(120px, 200px) 1fr;
    gap: var(--space-10);
    align-items: center;
    padding: var(--space-06) 0;
    border-bottom: 1px solid var(--color-line);
  }
  @media (max-width: 720px) {
    .field {
      grid-template-columns: 1fr;
    }
  }
  .required {
    font-size: 12px;
    color: var(--color-waiting-text);
  }
  .document-picker {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-sm);
  }
  .fold {
    border-top: 1px solid var(--color-line);
    padding-top: var(--space-sm);
  }
  .fold > summary {
    cursor: pointer;
    font-weight: 600;
    font-size: 14px;
  }
  .fold p {
    margin: var(--space-04) 0;
  }
  .limit {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-10);
    padding: var(--space-04) 0;
    border-bottom: 1px solid var(--color-line);
    font-size: 14px;
  }
  .stepper {
    display: inline-flex;
    align-items: center;
    gap: var(--space-04);
  }
  .stepper output {
    min-width: 2.5em;
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .stepper button[aria-disabled='true'] {
    opacity: 0.5;
    cursor: not-allowed;
  }
  /* The prototype's workflow block on its screen (scene `flow`, `flowEdit`): a tight column whose
     section names are small bold words, not headings of a larger step. */
  .workflow {
    gap: var(--space-06);
  }
  .workflow h3 {
    font-size: 13px;
    margin-block-start: var(--space-04);
  }
  .steps-heading {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-10);
  }
  .secondary,
  .mark {
    color: var(--color-text-muted);
  }
  .small {
    font-size: 13px;
  }
  .mark {
    font-weight: 400;
    font-size: 13px;
  }
  .problem {
    color: var(--color-danger);
    font-size: 13px;
  }
  .inputs {
    margin: 0;
    padding-inline-start: 18px;
    font-size: 14px;
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .inputs.editing {
    list-style: none;
    padding-inline-start: 0;
  }
  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .step {
    display: flex;
    gap: var(--space-10);
    align-items: flex-start;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-list);
    padding: var(--space-sm) var(--space-10);
    font-size: 14px;
  }
  .step-body {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
    min-inline-size: 0;
  }
  .marks {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-06);
  }
  .block {
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-list);
    padding: var(--space-sm) var(--space-10);
    font-size: 14px;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  .block-head {
    display: flex;
    gap: var(--space-10);
    align-items: flex-start;
  }
  .block.invalid {
    border-color: var(--color-danger);
  }
  /* SM-WF-6: an If's paths one under the other below 720 px, side by side from 720 px. */
  .paths {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
  }
  @media (min-width: 720px) {
    .paths {
      flex-direction: row;
      align-items: flex-start;
    }
    .path {
      flex: 1;
      min-inline-size: 0;
    }
  }
  /* SM-WF-6, amended 2026-02-28: a rule down each path's leading edge, as the prototype's `.wfpath`. */
  .path {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
    border-inline-start: 3px solid var(--color-line-strong);
    padding-inline-start: 8px;
  }
  .path-name {
    font-weight: 600;
    font-size: 13px;
  }
  .field,
  .stepper {
    display: flex;
    gap: var(--space-06);
    align-items: center;
    font-size: 13px;
  }
  .step.invalid {
    border-color: var(--color-danger);
  }
  .number {
    min-inline-size: 2.2em;
    block-size: 1.9em;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    font-weight: 600;
    font-size: 13px;
    background: var(--color-background);
    border: 1px solid var(--color-line-strong);
  }
  .step-edit {
    flex: 1;
    min-inline-size: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
  }
  .step-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-06);
  }
  .note {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
    font-size: 13px;
  }
  .note input {
    font-size: 16px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-06);
    align-items: center;
  }
  .list-rows {
    margin: 0;
  }
  .list-row {
    font-size: 14px;
  }
  .line {
    inline-size: 100%;
  }
  .live {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    overflow: hidden;
  }
</style>
