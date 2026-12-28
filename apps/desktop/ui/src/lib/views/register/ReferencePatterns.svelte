<script lang="ts">
  // Reference patterns (SM-RG-16, SM-RG-18, SM-RG-21, SM-RG-22): the patterns as a list, and one pattern
  // with its picture, its roles and a table of the applications that follow it, each cell in words. A cell's result shows the elements behind
  // it; its ⋯ menu, which also opens by Shift+F10 or the Menu key, records an exception or turns the gap
  // into a line of a draft target.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  // spec: ordin-desktop/components/ScreensModule#SM-RG-18
  // spec: ordin-desktop/components/ScreensModule#SM-RG-20
  // spec: ordin-desktop/components/ScreensModule#SM-RG-21
  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  // spec: ordin-desktop/components/ScreensModule#SM-RG-24
  import { tick } from 'svelte';

  import { i18n, t } from '../../i18n/fluent';
  import type { Element, Pattern, PatternException, PatternFollowing, PatternLink, PatternRole, Place2 as Place, PlanningDetail, PlanningOut, ReportAnswer, SharedRevision, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import ExceptionForm from './ExceptionForm.svelte';
  import { APPLICATION, patternPicture, wordsOfResult } from './pattern-picture';
  import PatternDrawing from './PatternDrawing.svelte';
  import PatternForm from './PatternForm.svelte';
  import PatternLinkForm from './PatternLinkForm.svelte';
  import PatternRoleForm from './PatternRoleForm.svelte';
  import type { FileKind, SavedWords } from './picture-files';
  import { conflicting, type Entry, isKind, type LineStart, namesOf, planningOf, reviewWords, type RoleRow, savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import PlanningMenu from './PlanningMenu.svelte';
  import { listSections, patternSections } from './register-document';
  import { elementsOf, outcome, type RegisterHandle } from './register-model';
  import { patternsInFull } from './register-report';
  import TargetLineForm from './TargetLineForm.svelte';
  import WidgetHeader from './WidgetHeader.svelte';

  type Form =
    | { kind: 'pattern' | 'role'; was: PlanningOut | null }
    | { kind: 'link'; was: PlanningOut | null; from?: string; to?: string }
    | { kind: 'application' }
    | { kind: 'exception'; row: RoleRow; was: PlanningOut | null }
    | { kind: 'line'; start: LineStart };
  interface Props {
    handle: RegisterHandle;
    /** The register's name, for the forms that add to it. */
    register: string;
    tier: Tier;
    /** The pattern that is open; `null` is the list. */
    chosen?: string | null;
    /** Whether a form is open; the screen sets it to ask for a new pattern. */
    adding?: boolean;
    onopen?: (id: string) => void;
    onchanged?: () => void;
    /** Saves the picture as a file. */
    onsave?: (kind: FileKind) => Promise<SavedWords>;
    /** Something was changed on the picture, which this screen has read again itself. */
    onedited?: () => void;
  }
  let { handle, register, tier, chosen = $bindable(null), adding = $bindable(false), onopen, onsave, onchanged, onedited }: Props = $props();

  let patterns = $state.raw<PlanningOut[]>([]);
  let tally = $state.raw<ReadonlyMap<string, { roles: number; applications: number }>>(new Map());
  let loaded = $state(false);
  let archived = $state(false);
  let detail = $state.raw<PlanningDetail | null>(null);
  let check = $state.raw<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);
  let form = $state.raw<Form | null>(null);
  let confirming = $state(false);
  /** The result whose elements are shown, and whether it was chosen on the picture or in the table. */
  let cell = $state<string | null>(null);
  let chosenOn = $state<'picture' | 'table'>('table');
  /** The application in **Show for**; empty is the pattern itself. */
  let shownFor = $state('');
  /** The block that is to be removed, once the person has seen what goes with it. */
  let removing = $state.raw<PlanningOut | null>(null);
  let drawing = $state<ReturnType<typeof PatternDrawing> | null>(null);
  let ask = $state<HTMLElement | null>(null);
  let applications = $state.raw<Element[]>([]);
  let application = $state('');
  let revision = $state<SharedRevision | null>(null);

  async function loadList(): Promise<void> {
    const [got, roles, followings] = await Promise.all([planningOf(handle, tier, 'pattern'), planningOf(handle, tier, 'pattern_role'), planningOf(handle, tier, 'pattern_following')]);
    error = got.error ?? roles.error ?? followings.error;
    patterns = got.items.sort((a, b) => (a.record as Pattern).name.localeCompare((b.record as Pattern).name));
    revision = patterns[0]?.revision ?? null;
    const of = (all: PlanningOut[], pattern: string): number => all.filter((x) => (x.record as PatternRole | PatternFollowing).pattern === pattern).length;
    tally = new Map(patterns.map((p) => [p.record.id, { roles: of(roles.items, p.record.id), applications: of(followings.items, p.record.id) }]));
    loaded = true;
  }
  async function loadOne(id: string): Promise<void> {
    const [one, read] = await Promise.all([handle.call('register.get_planning', { tier, id }), handle.call('register.report', { tier, key: 'pattern_check', params: { pattern: id } })]);
    if (chosen !== id) return;
    const [got, figures] = [outcome(one), outcome(read)];
    detail = got.value;
    check = figures.value;
    error = got.error ?? figures.error;
    if (got.error?.code === 'RGS_NOT_FOUND') chosen = null;
  }
  $effect(() => {
    void tier;
    confirming = false;
    cell = null;
    removing = null;
    shownFor = '';
    if (chosen === null) void loadList();
    else void loadOne(chosen);
  });
  $effect(() => {
    if (adding && form === null) form = { kind: 'pattern', was: null };
  });

  const pattern = $derived(detail !== null && detail.record.record.id === chosen ? (detail.record.record as Pattern) : null);
  const names = $derived(namesOf(detail));
  const shown = $derived(patterns.filter((x) => archived || (x.record as Pattern).status !== 'archived'));
  const roles = $derived((detail?.children ?? []).filter(isKind('pattern_role')).sort((a, b) => Number(b.record.required) - Number(a.record.required) || a.record.name.localeCompare(b.record.name)));
  const followings = $derived((detail?.children ?? []).filter(isKind('pattern_following')).sort((a, b) => nameOf(a.record.application).localeCompare(nameOf(b.record.application))));
  const links = $derived((detail?.children ?? []).filter(isKind('pattern_link')));
  const exceptions = $derived((detail?.children ?? []).filter(isKind('pattern_exception')));
  const rows = $derived((check?.figures.find((f) => f.key === 'rows')?.value ?? []) as RoleRow[]);
  const cells = $derived(new Map(rows.map((r) => [`${r.application.id}|${r.role.id}`, r])));
  const behind = $derived(cell === null ? null : (cells.get(cell) ?? null));
  const editable = $derived(tier === 'local' && detail !== null && !conflicting(detail.record));
  const nameOf = (id: string): string => names.get(id)?.name || t('register-reason-gone');
  const wordsOf = wordsOfResult;
  const shownApplication = $derived(shownFor === '' ? null : { name: nameOf(shownFor), results: new Map(rows.filter((r) => r.application.id === shownFor).map((r) => [r.role.id, r])) });

  function open(next: Form): void {
    form = next;
    adding = true;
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
  async function remove(id: string): Promise<void> {
    const got = outcome(await handle.call('register.delete', { id }));
    error = got.error;
    confirming = false;
    if (got.error !== null) return;
    if (id === chosen) chosen = null;
    onchanged?.();
  }
  /** One act on the picture: saved at once, then this pattern is read again where it stands. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  async function onPicture(run: () => Promise<{ error: ServiceError | null }>): Promise<boolean> {
    const got = await run();
    error = got.error;
    if (got.error !== null || chosen === null) return false;
    await loadOne(chosen);
    onedited?.();
    return true;
  }
  const recordOf = (key: string): PlanningOut | null => (key === APPLICATION ? (detail?.record ?? null) : (roles.find((r) => r.record.id === key) ?? null));
  const placed = (key: string, place: Place | null) => () => savePlanning(handle, key === APPLICATION ? { application_place: place } : { place }, recordOf(key));
  const removed = (id: string) => async () => outcome(await handle.call('register.delete', { id }));
  const kept = $derived([...(pattern?.application_place ? [APPLICATION] : []), ...roles.filter((r) => r.record.place).map((r) => r.record.id)]);
  async function tidyUp(): Promise<void> {
    for (const key of kept) if (!(await onPicture(placed(key, null)))) return;
  }
  const goesWith = (id: string): string[] => {
    const joins = links.filter((l) => l.record.from === id || l.record.to === id).length;
    const excepted = exceptions.filter((e) => e.record.role === id).length;
    return [...(joins > 0 ? [t('register-count-links', { count: joins })] : []), ...(excepted > 0 ? [t('register-count-exceptions', { count: excepted })] : [])];
  };
  async function askRemove(was: PlanningOut): Promise<void> {
    if (goesWith(was.record.id).length === 0) return void onPicture(removed(was.record.id));
    removing = was;
    await tick();
    ask?.querySelector('button')?.focus();
  }
  async function confirmRemove(id: string): Promise<void> {
    removing = null;
    await onPicture(removed(id));
  }
  const turn = (was: PlanningOut & { record: PatternLink }) => () => savePlanning(handle, { from: was.record.to ?? null, to: was.record.from ?? null }, was);
  async function archive(was: PlanningOut): Promise<void> {
    const got = await savePlanning(handle, { status: 'archived' }, was);
    error = got.error;
    if (got.error === null) onchanged?.();
  }
  async function addApplication(): Promise<void> {
    application = '';
    const taken = new Set(followings.map((f) => f.record.application));
    applications = (await elementsOf(handle, 'local', ['application'])).items.filter((e) => !taken.has(e.id));
    open({ kind: 'application' });
  }

  const patternEntries = $derived.by((): Entry[] => {
    if (!editable || pattern === null || detail === null) return [];
    const was = detail.record;
    return [
      { label: 'register-edit-element', run: () => open({ kind: 'pattern', was }) },
      { label: 'register-role-add', run: () => open({ kind: 'role', was: null }) },
      ...(kept.length > 0 ? [{ label: 'register-picture-tidy', run: () => void tidyUp() }] : []),
      ...(pattern.status === 'active' ? [{ label: 'register-pattern-follow', run: () => void addApplication() }, { label: 'register-planning-archive', run: () => void archive(was) }] : []),
      { label: 'register-delete-element', run: () => (confirming = true), danger: true },
    ];
  });
  const movable = (key: string): boolean => editable && !conflicting(recordOf(key));
  /** The entries of a block; the picture adds **Move** before the last. */
  function blockEntries(key: string): Entry[] {
    if (!editable) return [];
    const connect = roles.length > 0 ? [{ label: 'register-block-connect', run: () => open({ kind: 'link', was: null, from: key }) }] : [];
    const was = recordOf(key);
    if (key === APPLICATION || was === null) return connect;
    if (conflicting(was)) return connect;
    return [{ label: 'register-edit-element', run: () => open({ kind: 'role', was }) }, ...connect, { label: 'register-role-remove', run: () => void askRemove(was), danger: true }];
  }
  function roleEntries(was: PlanningOut): Entry[] {
    const all = blockEntries(was.record.id);
    if (!movable(was.record.id)) return all;
    const move = { label: 'register-block-move', run: () => { shownFor = ''; void drawing?.move(was.record.id); } };
    return [...all.slice(0, -1), move, ...all.slice(-1)];
  }
  function linkEntries(id: string): Entry[] {
    const was = links.find((l) => l.record.id === id);
    if (!editable || was === undefined || conflicting(was)) return [];
    return [
      { label: 'register-edit-element', run: () => open({ kind: 'link', was }) },
      { label: 'register-link-turn', run: () => void onPicture(turn(was)) },
      { label: 'register-link-remove', run: () => void onPicture(removed(id)), danger: true },
    ];
  }
  function behindBlock(key: string): void {
    if (key === APPLICATION) return onopen?.(shownFor);
    chosenOn = 'picture';
    cell = cell === `${shownFor}|${key}` ? null : `${shownFor}|${key}`;
  }
  const followingEntries = (was: PlanningOut): Entry[] =>
    editable && !conflicting(was) ? [{ label: 'register-pattern-unfollow', run: () => void remove(was.record.id), danger: true }] : [];
  function cellEntries(r: RoleRow | undefined): Entry[] {
    if (!editable || pattern === null || r === undefined || r.result === 'met' || r.result === 'not_used') return [];
    const was = exceptions.find((e) => (e.record as PatternException).following === r.following && (e.record as PatternException).role === r.role.id) ?? null;
    if (conflicting(was)) return [];
    const note = t('register-role-of', { role: r.role.name, pattern: pattern.name });
    return [
      { label: 'register-exception-record', run: () => open({ kind: 'exception', row: r, was }) },
      ...(r.exception !== null ? [{ label: 'register-exception-remove', run: () => void remove(r.exception?.id ?? ''), danger: true }] : []),
      ...(r.result === 'missing' || r.result === 'not_approved'
        ? [{ label: 'register-role-to-target', run: () => open({ kind: 'line', start: { was: null, fields: { outcome: 'change', item: r.application.id, note } } }) }]
        : []),
    ];
  }
  const menus = $state<Record<string, { openMenu: () => Promise<void> } | null>>({});
  function byKeyboard(e: KeyboardEvent | MouseEvent, key: string): void {
    if (e instanceof KeyboardEvent && !(e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey))) return;
    if (!menus[key] || tier !== 'local') return;
    e.preventDefault();
    void menus[key]?.openMenu();
  }

  /** What **Save as PDF…** writes: the pattern that is open, or the list and then each pattern it shows in full. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  // spec: ordin-desktop/components/ScreensModule#SM-RG-59
  export const sections = () => (pattern !== null
    ? patternSections({
      pattern, roles: roles.map((r) => r.record), links: links.map((l) => l.record), rows, names, picture: drawing?.asShown() ?? patternPicture({ pattern, roles: [], links: [] }), shownFor: shownApplication?.name,
      applications: followings.map((f) => ({ id: f.record.application, name: nameOf(f.record.application) })),
    })
    : listInFull());
  async function listInFull() {
    const list = listSections(t('register-patterns'), [t('register-col-name'), t('register-pattern-roles-heading'), t('register-pattern-applications')], shown.map((x) => {
      const of = tally.get(x.record.id);
      return [(x.record as Pattern).name, String(of?.roles ?? 0), String(of?.applications ?? 0)];
    }));
    const full = await patternsInFull(handle, tier, shown.map((x) => x.record.id));
    return full.error === null ? { sections: [...list, ...full.sections], error: null } : full;
  }
  /** The picture of the pattern that is open, for a file. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  export const shot = () => (pattern === null ? null : (drawing?.shot() ?? null));
</script>

{#snippet showFor()}
  {#if followings.length > 0}
    <label class="field">{t('register-pattern-show-for')}
      <select name="shown-for" value={shownFor} onchange={(e) => { shownFor = e.currentTarget.value; cell = null; }}><option value="">{t('register-pattern-show-itself')}</option>{#each followings as f (f.record.id)}<option value={f.record.application}>{nameOf(f.record.application)}</option>{/each}</select>
    </label>
  {/if}
{/snippet}
{#snippet behindCell()}
  {#if behind !== null}
    <div class="behind" role="status" data-testid="behind">
      <h4>{behind.application.name}, {behind.role.name}: {wordsOf(behind)}</h4>
      {#if behind.elements.length > 0}<ul class="plain">{#each behind.elements as e (e.id)}<li><button type="button" class="link" onclick={() => onopen?.(e.id ?? '')}>{e.name}</button></li>{/each}</ul>{:else}<p class="note">{t('register-role-no-elements')}</p>{/if}
      {#if behind.exception !== null}<p>{t('register-exception-reason')}: {behind.exception.reason}</p>{/if}
    </div>
  {/if}
{/snippet}

{#if form !== null}
  {#if form.kind === 'pattern'}
    <PatternForm {handle} {register} was={form.was} onclose={close} onsaved={(id) => saved(id)} />
  {:else if form.kind === 'role'}
    <PatternRoleForm {handle} pattern={chosen ?? ''} was={form.was} {names} onclose={close} onsaved={() => saved()} />
  {:else if form.kind === 'link'}
    <PatternLinkForm {handle} pattern={chosen ?? ''} roles={roles.map((r) => r.record)} was={form.was} from={form.from} to={form.to} onclose={close} onsaved={() => saved()} />
  {:else if form.kind === 'exception'}
    <ExceptionForm {handle} following={form.row.following} role={form.row.role.id} roleName={form.row.role.name} application={form.row.application.name} was={form.was} onclose={close} onsaved={() => saved()} />
  {:else if form.kind === 'line'}
    <TargetLineForm {handle} start={form.start} target={null} itemType="application" onclose={close} onsaved={() => saved()} />
  {:else}
    <PlanningForm title={t('register-pattern-follow-title', { name: pattern?.name ?? '' })} ready={application !== ''} save={async () => (await savePlanning(handle, { kind: 'pattern_following', pattern: chosen, application }, null)).error} onclose={close} onsaved={() => saved()}>
      <label class="field">{t('register-type-application')}
        <select data-field="application" value={application} onchange={(e) => (application = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#each applications as a (a.id)}<option value={a.id}>{a.name}</option>{/each}</select>
      </label>
    </PlanningForm>
  {/if}
{:else if pattern === null}
  <section class="patterns" aria-labelledby="register-patterns-heading" data-widget="reference-patterns">
    <WidgetHeader id="register-patterns-heading" title={t('register-patterns')} {tier} {revision}>
      {#snippet controls()}{#if patterns.some((x) => (x.record as Pattern).status === 'archived')}<label class="tick"><input type="checkbox" name="archived" bind:checked={archived} /> {t('register-show-archived')}</label>{/if}{/snippet}
    </WidgetHeader>
    <ErrorLine {error} />
    {#if loaded && error === null && shown.length === 0}
      <EmptyView message="register-patterns-empty" how={tier === 'local' ? 'register-patterns-how' : null} />
    {:else}
      <ul class="cards">
        {#each shown as x (x.record.id)}
          {@const one = x.record as Pattern}
          {@const review = reviewWords(one.review_on)}
          <li data-id={one.id}>
            <button type="button" class="link name" onclick={() => (chosen = one.id)}>{one.name}</button>
            <span>{t('register-pattern-roles', { count: tally.get(one.id)?.roles ?? 0 })}</span>
            <span>{t('register-pattern-followers', { count: tally.get(one.id)?.applications ?? 0 })}</span>
            {#if one.status === 'archived'}<span class="note">{t('register-status-archived')}</span>{/if}
            {#if conflicting(x)}<span class="note">{t('register-state-conflicting')}</span>{/if}
            {#if review !== null}<span class="note">{review}</span>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{:else}
  <section class="patterns" aria-labelledby="register-pattern-heading" data-widget="reference-pattern">
    <button type="button" class="link back" onclick={() => (chosen = null)}>{t('register-patterns-all')}</button>
    <WidgetHeader id="register-pattern-heading" title={pattern.name} {tier} revision={detail?.record.revision ?? null}>
      {#snippet controls()}<PlanningMenu name={pattern.name} entries={patternEntries} />{/snippet}
    </WidgetHeader>
    <ErrorLine {error} />
    {#if pattern.owner_note || pattern.review_on}<p class="note">{[pattern.owner_note, reviewWords(pattern.review_on)].filter(Boolean).join(' · ')}</p>{/if}
    {#if conflicting(detail?.record)}<p class="note">{t('register-state-conflicting')}</p>{/if}
    {#if confirming}
      <div class="confirm" role="alertdialog" aria-label={t('register-delete-ask', { name: pattern.name })}>
        <p>{t('register-delete-ask', { name: pattern.name })}</p>
        <p class="note">{t('register-pattern-delete-with')}</p>
        <div class="actions"><button type="button" class="danger small" onclick={() => void remove(pattern.id)}>{t('register-delete-confirm')}</button> <button type="button" class="small" onclick={() => (confirming = false)}>{t('register-form-cancel')}</button></div>
      </div>
    {/if}
    {#if pattern.description}<p class="text">{pattern.description}</p>{/if}
    {#if removing !== null}
      {@const block = removing.record as PatternRole}
      <div class="confirm" role="alertdialog" aria-label={t('register-block-remove-ask', { name: block.name })} bind:this={ask}>
        <p>{t('register-block-remove-ask', { name: block.name })}</p>
        <p class="note">{t('register-block-remove-with', { items: new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format(goesWith(block.id)) })}</p>
        <div class="actions"><button type="button" class="danger small" onclick={() => void confirmRemove(block.id)}>{t('register-role-remove')}</button> <button type="button" class="small" onclick={() => (removing = null)}>{t('register-form-cancel')}</button></div>
      </div>
    {/if}
    <PatternDrawing
      bind:this={drawing} {pattern} roles={roles.map((r) => r.record)} links={links.map((l) => l.record)} shown={shownApplication} {editable} {blockEntries} lineEntries={linkEntries} {movable}
      onplace={(key, place) => onPicture(placed(key, place))} onconnect={(from, to) => open({ kind: 'link', was: null, from, to })} onblock={behindBlock}
      choices={showFor} {onsave} attention={error !== null || removing !== null}
    />
    {#if chosenOn === 'picture'}{@render behindCell()}{/if}
    <h4>{t('register-pattern-roles-heading')}</h4>
    {#if roles.length === 0}<p class="note">{t('register-pick-none')}</p>{/if}
    <ul class="cards roles" data-testid="roles">
      {#each roles as r (r.record.id)}
        <li data-id={r.record.id}>
          <span class="name">{r.record.name}</span>
          <span class="badge">{t(r.record.required ? 'register-role-required' : 'register-role-optional')}</span>
          <PlanningMenu name={r.record.name} entries={roleEntries(r)} />
          <span class="approved">{t('register-role-approved')}: {#each r.record.approved ?? [] as a, n (a)}{#if n > 0}, {/if}{#if names.get(a)?.gone ?? true}{nameOf(a)}{:else}<button type="button" class="link" onclick={() => onopen?.(a)}>{nameOf(a)}</button>{/if}{:else}{t('register-form-none')}{/each}{#if r.record.family}{' · '}{t(r.record.expects === 'it_component' ? 'register-type-technical-stack' : 'register-type-platform')}: {nameOf(r.record.family)}{/if}</span>
          {#if r.record.description}<span class="note wide">{r.record.description}</span>{/if}
        </li>
      {/each}
    </ul>
    <h4>{t('register-pattern-applications')}</h4>
    {#if pattern.status === 'archived'}<p class="note">{t('register-pattern-archived')}</p>{/if}
    {#if followings.length === 0}<p class="note">{t('register-pattern-no-applications')}</p>
    {:else}
      {#if check?.truncated}<p class="note">{t('register-planning-truncated')}</p>{/if}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="scroll" role="group" aria-label={t('register-pattern-applications')} tabindex="0">
        <table>
          <thead><tr><th scope="col">{t('register-type-application')}</th>{#each roles as r (r.record.id)}<th scope="col">{r.record.name}</th>{/each}</tr></thead>
          <tbody>
            {#each followings as f (f.record.id)}
              {@const app = f.record.application}
              <tr data-id={app}>
                <th scope="row"><span class="cell">{#if names.get(app)?.gone ?? true}{nameOf(app)}{:else}<button type="button" class="link" onclick={() => onopen?.(app)}>{nameOf(app)}</button>{/if}<PlanningMenu name={nameOf(app)} entries={followingEntries(f)} /></span></th>
                {#each roles as r (r.record.id)}
                  {@const key = `${app}|${r.record.id}`}
                  {@const c = cells.get(key)}
                  <td data-role={r.record.id} onkeydown={(e) => byKeyboard(e, key)} oncontextmenu={(e) => byKeyboard(e, key)}>
                    {#if c === undefined}–{:else}<span class="cell"><button type="button" class="link result {c.result}" aria-expanded={cell === key} aria-label="{c.application.name}, {c.role.name}: {wordsOf(c)}" onclick={() => { chosenOn = 'table'; cell = cell === key ? null : key; }}>{wordsOf(c)}</button><PlanningMenu bind:this={menus[key]} name="{c.application.name}, {c.role.name}" entries={cellEntries(c)} /></span>{/if}
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if chosenOn === 'table'}{@render behindCell()}{/if}
    {/if}
  </section>
{/if}

<style>
  .patterns {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  /* A long name wraps beside its ⋯, which stays at the end of the first line. */
  [data-widget='reference-pattern'] > :global(.widget-header) {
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
  .field {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
    font-size: 14px;
  }
  .tick {
    display: flex;
    gap: var(--space-06);
    align-items: center;
    font-size: 14px;
  }
  .cards {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .cards li {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    align-items: baseline;
    padding: var(--space-sm) 0;
    border-block-end: 1px solid var(--color-line);
    font-size: 14px;
  }
  .cards .name {
    flex: 1 1 12rem;
    text-align: start;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  /* A role: its name, its need and its ⋯ on one line, what fills it below. */
  .cards.roles li {
    display: grid;
    grid-template-columns: 1fr auto auto;
    align-items: center;
  }
  .approved,
  .roles .wide {
    grid-column: 1 / -1;
  }
  .badge {
    padding: 1px var(--space-06);
    border-radius: var(--radius-sm);
    background: var(--color-chip);
    font-size: 13px;
  }
  .note {
    color: var(--color-text-muted);
    font-size: 13px;
  }
  .text {
    max-inline-size: 80ch;
    white-space: pre-line;
  }
  .plain {
    margin: 0;
    padding-inline-start: var(--space-md);
  }
  /* The first row and column stay in view while the rest scrolls. */
  .scroll {
    overflow: auto;
    max-block-size: 70vh;
  }
  table {
    border-collapse: separate;
    border-spacing: 0;
    font-size: 14px;
  }
  th,
  td {
    text-align: start;
    padding: var(--space-06) var(--space-sm);
    border-block-end: 1px solid var(--color-line);
    background: var(--color-background);
    min-inline-size: 9rem;
  }
  thead th {
    position: sticky;
    inset-block-start: 0;
    z-index: 1;
  }
  th:first-child {
    position: sticky;
    inset-inline-start: 0;
    z-index: 1;
  }
  thead th:first-child {
    z-index: 2;
  }
  .cell {
    display: flex;
    gap: var(--space-04);
    align-items: center;
    justify-content: space-between;
  }
  .result {
    text-align: start;
    padding-inline-start: var(--space-06);
    border-radius: 0;
  }
  .result.met {
    box-shadow: inset 3px 0 0 var(--chart-3);
  }
  .result.missing,
  .result.not_approved {
    box-shadow: inset 3px 0 0 var(--chart-2);
  }
  .result.exception {
    box-shadow: inset 3px 0 0 var(--chart-1);
  }
  .behind,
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
