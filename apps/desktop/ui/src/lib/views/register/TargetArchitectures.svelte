<script lang="ts">
  // Target architectures (SM-RG-16, SM-RG-17): the targets as a list, each with how much of it is done, and
  // one target with its stages, what is left, what will not fit in time, and its lines. On "Your draft" a
  // target and a line each have a ⋯ menu that offers only what the target's state allows; on the shared tier
  // nothing here adds, changes or deletes. A form fills the centre in place of the list.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  // spec: ordin-desktop/components/ScreensModule#SM-RG-20
  // spec: ordin-desktop/components/ScreensModule#SM-RG-23
  // spec: ordin-desktop/components/ScreensModule#SM-RG-42
  import { t } from '../../i18n/fluent';
  import type { PlanningDetail, PlanningOut, ReportAnswer, SharedRevision, Target, TargetLine, TargetState, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import ChooseInitiatives from './ChooseInitiatives.svelte';
  import DepartureList from './DepartureList.svelte';
  import ElementForm from './ElementForm.svelte';
  import EmptyView from './EmptyView.svelte';
  import { agreed, conflicting, type Counts, dateWords, type Entry, type LineRow, namesOf, planningOf, type PrincipleCheck, principleCheckFor, reviewWords, savePlanning, SHOWS, type StageRow, type TimingRow, todayHere } from './planning-model';
  import type { FileKind, SavedWords } from './picture-files';
  import PlanningForm from './PlanningForm.svelte';
  import PlanningMenu from './PlanningMenu.svelte';
  import { listSections, targetSections } from './register-document';
  import { kebab, outcome, type RegisterHandle } from './register-model';
  import TargetDrawing from './TargetDrawing.svelte';
  import TargetForm from './TargetForm.svelte';
  import TargetLineForm from './TargetLineForm.svelte';
  import WidgetHeader from './WidgetHeader.svelte';

  type Form =
    | { kind: 'target'; was: PlanningOut | null }
    | { kind: 'line'; was: PlanningOut | null }
    | { kind: 'initiatives' | 'done'; was: PlanningOut; row: LineRow }
    | { kind: 'register'; was: PlanningOut; which: 'proposed' | 'proposed_replacement' };
  interface Props {
    handle: RegisterHandle;
    /** The register's name, for the forms that add to it. */
    register: string;
    tier: Tier;
    /** The target that is open; `null` is the list. */
    chosen?: string | null;
    /** Whether a form is open; the screen sets it to ask for a new target. */
    adding?: boolean;
    onopen?: (id: string) => void;
    onchanged?: () => void;
    /** Saves the picture as a file. */
    onsave?: (kind: FileKind) => Promise<SavedWords>;
  }
  let { handle, register, tier, chosen = $bindable(null), adding = $bindable(false), onopen, onsave, onchanged }: Props = $props();

  let targets = $state.raw<PlanningOut[]>([]);
  let counts = $state.raw<ReadonlyMap<string, Counts>>(new Map());
  let loaded = $state(false);
  let archived = $state(false);
  let detail = $state.raw<PlanningDetail | null>(null);
  let gap = $state.raw<ReportAnswer | null>(null);
  /** The items of the target's lines that depart from a principle. */
  let against = $state.raw<PrincipleCheck | null>(null);
  let error = $state<ServiceError | null>(null);
  let form = $state.raw<Form | null>(null);
  let confirming = $state(false);
  let doneOn = $state(todayHere());
  let doneNote = $state('');
  let revision = $state<SharedRevision | null>(null);
  let drawing = $state<ReturnType<typeof TargetDrawing> | null>(null);

  const AT_ONCE = 4;
  const figure = <T,>(answer: ReportAnswer | null, key: string): T | null => (answer?.figures.find((f) => f.key === key)?.value ?? null) as T | null;
  const report = (target: string) => handle.call('register.report', { tier, key: 'target_gap', params: { target } });

  async function loadList(): Promise<void> {
    const got = await planningOf(handle, tier, 'target');
    error = got.error;
    targets = got.items.sort((a, b) => (a.record as Target).date.localeCompare((b.record as Target).date) || (a.record as Target).name.localeCompare((b.record as Target).name));
    revision = targets[0]?.revision ?? null;
    loaded = true;
    const waiting = targets.map((x) => x.record.id);
    await Promise.all(Array.from({ length: AT_ONCE }, async () => {
      for (let id = waiting.shift(); id !== undefined; id = waiting.shift()) {
        const summary = figure<Counts>(outcome(await report(id)).value, 'summary');
        if (summary !== null) counts = new Map(counts).set(id, summary);
      }
    }));
  }
  async function loadOne(id: string): Promise<void> {
    const [one, read, stands] = await Promise.all([handle.call('register.get_planning', { tier, id }), report(id), principleCheckFor(handle, tier, { target: id, results: [...SHOWS.departures] })]);
    if (chosen !== id) return;
    const [got, figures] = [outcome(one), outcome(read)];
    detail = got.value;
    gap = figures.value;
    against = stands;
    error = got.error ?? figures.error ?? stands.error;
    // A draft target is not in the shared register, and one that was deleted is nowhere: back to the list.
    if (got.error?.code === 'RGS_NOT_FOUND') chosen = null;
  }
  $effect(() => {
    void tier;
    confirming = false;
    if (chosen === null) void loadList();
    else void loadOne(chosen);
  });
  $effect(() => {
    if (adding && form === null) form = { kind: 'target', was: null };
  });

  const target = $derived(detail !== null && detail.record.record.id === chosen ? (detail.record.record as Target) : null);
  const names = $derived(namesOf(detail));
  const shown = $derived(targets.filter((x) => archived || (x.record as Target).status !== 'archived'));
  const lines = $derived(figure<LineRow[]>(gap, 'lines') ?? []);
  const summary = $derived(figure<Counts>(gap, 'summary'));
  const stages = $derived(figure<StageRow[]>(gap, 'stages') ?? []);
  const timing = $derived(figure<TimingRow[]>(gap, 'timing') ?? []);
  const unassigned = $derived(figure<{ id: string; name: string }[]>(gap, 'unassigned') ?? []);
  const lineOf = $derived(new Map((detail?.children ?? []).map((c) => [c.record.id, c])));
  const editable = $derived(tier === 'local' && detail !== null && !conflicting(detail.record));

  const stateWords = (x: Target): string => t(`register-target-state-${x.state ?? 'draft'}`);
  const doneWords = (c: Counts | undefined): string => (c === undefined ? '' : t('register-target-done-of', { done: c.met, total: c.total }));

  function open(next: Form): void {
    form = next;
    adding = true;
    doneOn = todayHere();
    doneNote = '';
  }
  function close(): void {
    form = null;
    adding = false;
  }
  function saved(id?: string): void {
    close();
    if (id) chosen = id;
    onchanged?.();
  }
  async function write(was: PlanningOut, fields: Record<string, unknown>): Promise<void> {
    const got = await savePlanning(handle, fields, was);
    error = got.error;
    if (got.error === null) onchanged?.();
  }
  async function remove(id: string): Promise<void> {
    const got = outcome(await handle.call('register.delete', { id }));
    error = got.error;
    confirming = false;
    if (got.error !== null) return;
    if (id === chosen) chosen = null;
    onchanged?.();
  }
  /** A proposed element that was just added takes the place of the proposal on its line. */
  async function registered(was: PlanningOut, which: 'proposed' | 'proposed_replacement', id: string): Promise<void> {
    close();
    await write(was, { [which]: null, [which === 'proposed' ? 'item' : 'replacement']: id });
  }

  const targetEntries = $derived.by((): Entry[] => {
    if (!editable || target === null || detail === null) return [];
    const was = detail.record;
    const to = (state: TargetState, label: string): Entry => ({ label, run: () => void write(was, { state }) });
    return [
      { label: 'register-edit-element', run: () => open({ kind: 'target', was }) },
      ...(agreed(target) ? [] : [{ label: 'register-line-add', run: () => open({ kind: 'line', was: null }) }]),
      ...((target.state ?? 'draft') === 'draft' ? [to('agreed', 'register-target-agree')] : [to('draft', 'register-target-redraft')]),
      ...(agreed(target) ? [to('superseded', 'register-target-supersede')] : []),
      ...(target.status === 'active' ? [{ label: 'register-planning-archive', run: () => void write(was, { status: 'archived' }) }] : []),
      { label: 'register-delete-element', run: () => (confirming = true), danger: true },
    ];
  });
  function lineEntries(row: LineRow): Entry[] {
    const was = lineOf.get(row.line);
    if (!editable || target === null || was === undefined || conflicting(was)) return [];
    const line = was.record as TargetLine;
    return [
      { label: 'register-edit-element', run: () => open({ kind: 'line', was }) },
      { label: 'register-line-choose', run: () => open({ kind: 'initiatives', was, row }) },
      ...(line.outcome === 'change' && !line.wanted_maturity && !line.done ? [{ label: 'register-line-done', run: () => open({ kind: 'done', was, row }) }] : []),
      ...(line.proposed ? [{ label: 'register-line-register', run: () => open({ kind: 'register', was, which: 'proposed' }) }] : []),
      ...(line.proposed_replacement ? [{ label: 'register-line-register', run: () => open({ kind: 'register', was, which: 'proposed_replacement' }) }] : []),
      ...(agreed(target) ? [] : [{ label: 'register-line-remove', run: () => void remove(row.line), danger: true }]),
    ];
  }
  const menus = $state<Record<string, { openMenu: () => Promise<void> } | null>>({});
  function byKeyboard(e: KeyboardEvent | MouseEvent, id: string): void {
    if (e instanceof KeyboardEvent && !(e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey))) return;
    if (!menus[id] || tier !== 'local') return;
    e.preventDefault();
    void menus[id]?.openMenu();
  }
  const problemWords = (r: TimingRow): string => t(`register-timing-${kebab(r.problem)}`, { name: r.name, other: r.other?.name ?? '', date: target === null ? '' : dateWords(target.date) });

  /** What **Save as PDF…** writes: the target that is open, or the list. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  export const sections = () => (target !== null
    ? targetSections({ target, gap, names, lineOf: (line) => lineOf.get(line)?.record as TargetLine | undefined, departures: against?.rows ?? [], picture: drawing?.asShown() ?? null })
    : listSections(t('register-targets'), [t('register-target-one'), t('register-target-date'), t('register-target-state'), t('register-field-status')], shown.map((x) => {
      const one = x.record as Target;
      return [one.name, dateWords(one.date), stateWords(one), doneWords(counts.get(one.id))];
    })));
  /** The picture of the target that is open, for a file. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  export const shot = () => (target === null ? null : (drawing?.shot() ?? null));
</script>

{#if form !== null}
  {#if form.kind === 'target'}
    <TargetForm {handle} {register} was={form.was} {names} onclose={close} onsaved={(id) => saved(id)} />
  {:else if form.kind === 'line'}
    {@const line = form.was?.record as TargetLine | undefined}
    <TargetLineForm {handle} target={chosen} start={{ was: form.was, fields: line ?? {} }} itemType={line === undefined ? 'application' : line.item ? (names.get(line.item)?.core_type ?? null) : null} fixed={target !== null && agreed(target)} onclose={close} onsaved={() => saved()} />
  {:else if form.kind === 'initiatives'}
    <ChooseInitiatives {handle} was={form.was} name={form.row.name} suggestions={form.row.suggestions} onclose={close} onsaved={() => saved()} />
  {:else if form.kind === 'register'}
    {@const was = form.was}
    {@const which = form.which}
    {@const proposed = (was.record as TargetLine)[which]}
    <ElementForm {handle} {register} type={proposed?.core_type} name={proposed?.name} typeFixed={true} onclose={close} onsaved={(id) => void registered(was, which, id)} />
  {:else}
    {@const was = form.was}
    <PlanningForm title={t('register-line-done-title', { name: form.row.name })} ready={doneOn !== '' && doneNote.trim() !== ''} save={async () => (await savePlanning(handle, { done: { on: doneOn, note: doneNote.trim() } }, was)).error} onclose={close} onsaved={() => saved()}>
      <label class="field">{t('register-line-done-on')} <input type="date" required data-field="on" bind:value={doneOn} /></label>
      <label class="field wide">{t('register-line-done-note')} <textarea rows="2" maxlength="2000" required data-field="done-note" bind:value={doneNote}></textarea></label>
    </PlanningForm>
  {/if}
{:else if target === null}
  <section class="targets" aria-labelledby="register-targets-heading" data-widget="target-architectures">
    <WidgetHeader id="register-targets-heading" title={t('register-targets')} {tier} {revision}>
      {#snippet controls()}{#if targets.some((x) => (x.record as Target).status === 'archived')}<label class="tick"><input type="checkbox" name="archived" bind:checked={archived} /> {t('register-show-archived')}</label>{/if}{/snippet}
    </WidgetHeader>
    <ErrorLine {error} />
    {#if loaded && error === null && shown.length === 0}
      <EmptyView message="register-targets-empty" how={tier === 'local' ? 'register-targets-how' : null} />
    {:else}
      <ul class="cards">
        {#each shown as x (x.record.id)}
          {@const one = x.record as Target}
          {@const review = reviewWords(one.review_on)}
          <li data-id={one.id}>
            <button type="button" class="link name" onclick={() => (chosen = one.id)}>{one.name}</button>
            <span>{dateWords(one.date)}</span>
            <span class="badge">{stateWords(one)}</span>
            {#if (counts.get(one.id)?.total ?? 0) > 0}<span class="note">{doneWords(counts.get(one.id))}</span>{/if}
            {#if one.status === 'archived'}<span class="note">{t('register-status-archived')}</span>{/if}
            {#if conflicting(x)}<span class="note">{t('register-state-conflicting')}</span>{/if}
            {#if review !== null}<span class="note">{review}</span>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{:else}
  <section class="targets" aria-labelledby="register-target-heading" data-widget="target-architecture">
    <button type="button" class="link back" onclick={() => (chosen = null)}>{t('register-targets-all')}</button>
    <WidgetHeader id="register-target-heading" title={target.name} {tier} revision={detail?.record.revision ?? null}>
      {#snippet controls()}<PlanningMenu name={target.name} entries={targetEntries} />{/snippet}
    </WidgetHeader>
    <ErrorLine {error} />
    <p class="facts"><span>{dateWords(target.date)}</span> · <span class="badge">{stateWords(target)}</span>{#if target.status === 'archived'}{' · '}{t('register-status-archived')}{/if}{#if target.owner_note}{' · '}{target.owner_note}{/if}{#if reviewWords(target.review_on) !== null}{' · '}{reviewWords(target.review_on)}{/if}</p>
    {#if conflicting(detail?.record)}<p class="note">{t('register-state-conflicting')}</p>{/if}
    {#if confirming}
      <div class="confirm" role="alertdialog" aria-label={t('register-delete-ask', { name: target.name })}>
        <p>{t('register-delete-ask', { name: target.name })}</p>
        <p class="note">{t('register-target-delete-lines', { count: detail?.children.length ?? 0 })}</p>
        <div class="actions"><button type="button" class="danger small" onclick={() => void remove(target.id)}>{t('register-delete-confirm')}</button> <button type="button" class="small" onclick={() => (confirming = false)}>{t('register-form-cancel')}</button></div>
      </div>
    {/if}
    {#if summary !== null}<p class="counts" data-testid="target-counts">{t('register-target-counts', { done: summary.met, planned: summary.planned, open: summary.not_planned })}</p>{/if}
    {#if lines.length > 0}<TargetDrawing {handle} {tier} target={target.id} name={target.name} rows={lines} {lineEntries} {onopen} {onsave} attention={error !== null} bind:this={drawing} />{/if}
    {#if target.scope}<p class="text">{target.scope}</p>{/if}
    {#if target.description}<p class="text">{target.description}</p>{/if}
    {#if (target.objectives ?? []).length > 0}
      <h4>{t('register-target-objectives')}</h4>
      <ul class="plain">{#each target.objectives ?? [] as o (o)}{@const n = names.get(o)}<li>{#if n === undefined || n.gone}{n?.name} <span class="note">{t('register-reason-gone')}</span>{:else}<button type="button" class="link" onclick={() => onopen?.(o)}>{n.name}</button>{/if}</li>{/each}</ul>
    {/if}
    {#if stages.length > 0}
      <h4>{t('register-target-stages')}</h4>
      <ol class="stages">
        {#each stages as s (s.id)}<li><button type="button" class="link" onclick={() => (chosen = s.id)}>{s.name}</button> <span>{dateWords(s.date)}</span> <span class="note">{t('register-target-done-of', { done: s.met, total: s.total })}</span></li>{/each}
        <li class="last"><strong>{target.name}</strong> <span>{dateWords(target.date)}</span> {#if summary !== null}<span class="note">{doneWords(summary)}</span>{/if}</li>
      </ol>
    {/if}
    {#if timing.length > 0}
      <h4>{t('register-target-timing')}</h4>
      <ul class="timing">{#each timing as r, n (n)}<li>{problemWords(r)}</li>{/each}</ul>
    {/if}
    <DepartureList rows={against?.rows ?? []} truncated={against?.truncated} />
    {#if gap?.truncated}<p class="note">{t('register-planning-truncated')}</p>{/if}
    {#if gap !== null && lines.length === 0}
      <EmptyView message="register-lines-empty" how={editable && !agreed(target) ? 'register-lines-how' : null} />
    {:else if lines.length > 0}
      <div class="scroll">
        <table>
          <thead><tr><th scope="col">{t('register-line-outcome')}</th><th scope="col">{t('register-line-item')}</th><th scope="col">{t('register-field-status')}</th><th scope="col">{t('register-line-initiatives')}</th><td></td></tr></thead>
          <tbody>
            {#each lines as row (row.line)}
              {@const line = lineOf.get(row.line)?.record as TargetLine | undefined}
              {@const next = row.replacement ?? row.proposed_replacement}
              <tr data-id={row.line} onkeydown={(e) => byKeyboard(e, row.line)} oncontextmenu={(e) => byKeyboard(e, row.line)}>
                <td>{t(`register-outcome-${row.outcome}`)}</td>
                <td>
                  {#if row.item?.id && row.item.core_type && !row.item.gone}<button type="button" class="link" onclick={() => onopen?.(row.item?.id ?? '')}>{row.name}</button>{:else}{row.name}{/if}
                  {#if row.proposed}<span class="note">{t('register-line-about-proposed')}</span>{/if}
                  {#if next}<span class="note">{t('register-line-with', { name: next.name || t('register-reason-gone') })}</span>{/if}
                  {#if line?.wanted_maturity}<span class="note">{t('register-target', { level: t(`register-maturity-${kebab(line.wanted_maturity)}`) })}</span>{/if}
                  {#if line?.note}<span class="note">{line.note}</span>{/if}
                </td>
                <td><span class="status {row.status}">{t(`register-line-${kebab(row.status)}`)}</span>
                  {#if row.reason}<span class="note">{t(`register-reason-${kebab(row.reason)}`)}</span>{/if}
                  {#if line?.done}<span class="note">{dateWords(line.done.on)}: {line.done.note}</span>{/if}
                  {#if conflicting(lineOf.get(row.line))}<span class="note">{t('register-state-conflicting')}</span>{/if}</td>
                <td>{#each row.initiatives as i, n (i.id)}{#if n > 0}, {/if}{#if i.gone}{t('register-reason-gone')}{:else}<button type="button" class="link" onclick={() => onopen?.(i.id ?? '')}>{i.name}</button>{/if}{:else}{#if row.suggestions.length > 0 && editable}<span class="note">{t('register-line-suggestions', { count: row.suggestions.length })}</span>{/if}{/each}</td>
                <td><PlanningMenu bind:this={menus[row.line]} name={row.name} entries={lineEntries(row)} /></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
    {#if unassigned.length > 0}
      <h4>{t('register-target-unassigned')}</h4>
      <ul class="plain" data-testid="unassigned">{#each unassigned as u (u.id)}<li><button type="button" class="link" onclick={() => onopen?.(u.id)}>{u.name}</button></li>{/each}</ul>
    {/if}
  </section>
{/if}

<style>
  .targets {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  /* A long name wraps beside its ⋯, which stays at the end of the first line. */
  [data-widget='target-architecture'] > :global(.widget-header) {
    flex-wrap: nowrap;
    align-items: start;
  }
  h4,
  p {
    margin: 0;
  }
  .back {
    align-self: start;
    font-size: 14px;
  }
  .tick {
    display: flex;
    gap: var(--space-06);
    align-items: center;
    font-size: 14px;
  }
  .cards,
  .plain,
  .stages,
  .timing {
    margin: 0;
  }
  .cards {
    list-style: none;
    padding: 0;
  }
  .cards li {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    align-items: baseline;
    padding: var(--space-sm) 0;
    border-block-end: 1px solid var(--color-line);
  }
  .cards .name {
    flex: 1 1 16rem;
    text-align: start;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .plain,
  .timing {
    padding-inline-start: var(--space-md);
  }
  .badge,
  .status {
    padding: 1px var(--space-06);
    border-radius: var(--radius-sm);
    background: var(--color-chip);
    font-size: 13px;
    white-space: nowrap;
  }
  .status.met {
    box-shadow: inset 3px 0 0 var(--chart-3);
  }
  .status.planned {
    box-shadow: inset 3px 0 0 var(--chart-1);
  }
  .status.not_planned {
    box-shadow: inset 3px 0 0 var(--chart-2);
  }
  .note {
    color: var(--color-text-muted);
    font-size: 13px;
  }
  td .note {
    display: block;
    white-space: pre-line;
  }
  .text {
    max-inline-size: 80ch;
    white-space: pre-line;
  }
  .counts {
    font-size: 18px;
    font-weight: 600;
  }
  /* The stages stand on one line by date, the target itself at its end. */
  .stages {
    display: flex;
    list-style: none;
    padding: var(--space-sm) 0 0;
    overflow-x: auto;
  }
  .stages li {
    flex: 1 1 10rem;
    min-inline-size: 9rem;
    display: flex;
    flex-direction: column;
    align-items: start;
    padding: var(--space-sm) var(--space-sm) 0 0;
    border-block-start: 2px solid var(--color-border-control);
    font-size: 14px;
  }
  .stages .last {
    border-block-start-color: var(--color-accent);
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    border-collapse: collapse;
    inline-size: 100%;
    min-inline-size: 40rem;
    font-size: 14px;
  }
  th,
  td {
    text-align: start;
    vertical-align: top;
    padding: var(--space-06) var(--space-sm);
    border-block-end: 1px solid var(--color-line);
  }
  td .link {
    text-align: start;
  }
  .confirm {
    padding: var(--space-sm);
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-md);
  }
  .actions {
    display: flex;
    gap: var(--space-sm);
    margin-block-start: var(--space-sm);
  }
</style>
