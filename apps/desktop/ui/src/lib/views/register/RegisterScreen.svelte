<script lang="ts">
  // The Architecture screens (SM-RG-1, SM-RG-11): without an instance, the element list; with one, the
  // planning view it names. Each has a header with a switch between "Your draft" and the shared tier. The
  // element list has the one menu of the register (SM-RG-57), with its plus and, when a team is connected and
  // there are local changes, the main action **Publish**; a view has only what is about that view (SM-RG-58).
  // Connecting a team, and extra fields, are in Settings › Architecture registers (SM-RG-37). It shows the
  // workspace's one register, and what adds something names it (SM-RG-49, SM-RG-50). The planning widgets are
  // content, not actions (SM-RG-7). While a form is open it fills the centre (SM-RG-13).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-1
  // spec: ordin-desktop/components/ScreensModule#SM-RG-3
  // spec: ordin-desktop/components/ScreensModule#SM-RG-7
  // spec: ordin-desktop/components/ScreensModule#SM-RG-11
  // spec: ordin-desktop/components/ScreensModule#SM-RG-12
  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  // spec: ordin-desktop/components/ScreensModule#SM-RG-16
  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  // spec: ordin-desktop/components/ScreensModule#SM-RG-30
  // spec: ordin-desktop/components/ScreensModule#SM-RG-31
  // spec: ordin-desktop/components/ScreensModule#SM-RG-49
  // spec: ordin-desktop/components/ScreensModule#SM-RG-50
  // spec: ordin-desktop/components/ScreensModule#SM-RG-51
  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  // spec: ordin-desktop/components/ScreensModule#SM-RG-53
  // spec: ordin-desktop/components/ScreensModule#SM-RG-57
  // spec: ordin-desktop/components/ScreensModule#SM-RG-58
  // spec: ordin-desktop/components/ScreensModule#SM-RG-64
  // spec: ordin-desktop/components/ScreensModule#SM-RG-67
  // spec: ordin-desktop/components/ScreensModule#SM-RG-73
  // spec: ordin-desktop/components/ScreensModule#SM-CI-1
  import { onDestroy, onMount, tick, untrack } from 'svelte';

  import { answersAll } from '../../backend/groups';
  import { stripIsolates, t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { Copied, DocSection, ImportPreview, LeftOut, RegisterStatus, SearchRequest, Tier, WorkspaceRegisters } from '../../service-api/register.gen';
  import type { RegisterSummary, ServiceError } from '../../service-api/types.gen';
  import { getApp } from '../../shell/context';
  import { openScreen } from '../../shell/open-item';
  import { ScreenAreaState } from '../../shell/screen-area.svelte';
  import { makeKey, SCREEN_IDS, type ScreenProps } from '../../shell/screens';
  import ErrorLine from '../ErrorLine.svelte';
  import ApplicationPortfolio from './ApplicationPortfolio.svelte';
  import { provideSharedAsOf } from './as-of';
  import ArchitecturePrinciples from './ArchitecturePrinciples.svelte';
  import ChangeRegisterForm from './ChangeRegisterForm.svelte';
  import ChangeSetReview from './ChangeSetReview.svelte';
  import CopyPage from './CopyPage.svelte';
  import DeletePage from './DeletePage.svelte';
  import DependencyMap from './DependencyMap.svelte';
  import ElementCard from './ElementCard.svelte';
  import ElementForm from './ElementForm.svelte';
  import ElementList from './ElementList.svelte';
  import ExportForm from './ExportForm.svelte';
  import FirstRegister from './FirstRegister.svelte';
  import ImportPage from './ImportPage.svelte';
  import LandscapeMap from './LandscapeMap.svelte';
  import { LEANIX_COMMANDS, LeanixImportModel, leanixImportOf, leaveLeanixImport, openLeanixImport } from './leanix-import.svelte';
  import LeanixImportPage from './LeanixImportPage.svelte';
  import MaturityAssessment from './MaturityAssessment.svelte';
  import OverlapMap from './OverlapMap.svelte';
  import { type FileKind, type SavedWords, savePicture, type Shot } from './picture-files';
  import { dateWords, todayHere } from './planning-model';
  import { cancelled, codeWords, everything, fileNameOf, outcome, REGISTER_SCREEN, REGISTER_VIEWS, registerAt, type RegisterView, sharingOf, tierWords } from './register-model';
  import { answered, askedOf, askedRecordOf, askRecord, askRegister, recordOpened, type RegisterAct, registerEntries, viewOf } from './register-menu';
  import { registerReport } from './register-report';
  import { registerChanges, registersChanged, type TeamPlace, teamPlaceOf, workspaceWords } from './registers.svelte';
  import ShareWithTeam from './ShareWithTeam.svelte';
  import ReferencePatterns from './ReferencePatterns.svelte';
  import RegisterMatrix from './RegisterMatrix.svelte';
  import ReportFigure from './ReportFigure.svelte';
  import RoadmapWidget from './RoadmapWidget.svelte';
  import TargetArchitectures from './TargetArchitectures.svelte';
  import TechnologyRadar from './TechnologyRadar.svelte';
  import UnreadItems from './UnreadItems.svelte';

  let { backend, workspaceId, instance }: ScreenProps = $props();
  const app = getApp();
  // The tab is drawn afresh for each key, so the view is fixed for the screen's life.
  // svelte-ignore state_referenced_locally
  const view = REGISTER_VIEWS.find((v) => v.view === instance) ?? null;
  // svelte-ignore state_referenced_locally
  const workspace_id = workspaceId ?? '';
  // svelte-ignore state_referenced_locally
  const handle = registerAt(backend.handle, { in: 'main', workspace_id });

  /** The register of this workspace, and all of the person's; nothing is drawn before they are read. */
  let used = $state.raw<WorkspaceRegisters | null>(null);
  let registers = $state.raw<RegisterSummary[]>([]);
  const main = $derived(used?.main ?? null);
  const others = $derived(registers.filter((r) => r.id !== main?.id));
  const alsoIn = $derived(registers.find((r) => r.id === main?.id)?.main_of.filter((id) => id !== workspace_id) ?? []);

  let status = $state<RegisterStatus | null>(null);
  let error = $state<ServiceError | null>(null);
  let tier = $state<Tier>('local');
  let menuOpen = $state(false);
  let pane = $state<'none' | 'review'>('none');
  let request = $state<SearchRequest | undefined>(undefined);
  let open = $state<{ id: string; relatedTo: { id: string; name: string } | null } | null>(null);
  let card = $state<HTMLElement | null>(null);
  let list = $state<HTMLElement | null>(null);
  let centre = $state<HTMLElement | null>(null);
  /** The form in the centre: `id` null adds an element, else it changes that one. */
  let form = $state<{ id: string | null } | null>(null);
  let dependencies = $state<{ id: string; name: string } | null>(null);
  /** On the target, pattern and principle screens: the record that is open, and whether one of their forms is. */
  let record = $state<string | null>(null);
  let planning = $state(false);
  /** What the header's plus adds on these screens. The element list adds an element; the other views have no plus. */
  const ADDS: Partial<Record<string, string>> = { targets: 'register-target-add', patterns: 'register-pattern-add', principles: 'register-principle-add' };
  // svelte-ignore state_referenced_locally
  const adds = ADDS[view?.view ?? ''] ?? null;
  /** What the plus does, and to which register. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-50
  const plus = $derived(stripIsolates(t(adds ?? 'register-add-element', { register: main?.name ?? '' })));
  /** A page of the element list that fills the centre. */
  let page = $state.raw<{ kind: 'export' | 'delete' | 'registers' | 'copy' | 'unread' | 'share' } | { kind: 'import'; preview: ImportPreview } | { kind: 'leanix'; model: LeanixImportModel } | null>(null);
  /** What the last export, import, deletion or PDF did, in words. */
  let said = $state<string | null>(null);
  let came = $state(false);
  /** What the last copy left out, and the register it belongs to. */
  let left = $state.raw<{ from: string; items: LeftOut[] } | null>(null);
  let words = $state<HTMLElement | null>(null);
  const editing = $derived(form !== null || planning || page !== null);

  async function loadStatus(): Promise<void> {
    const got = outcome(await handle.call('register.status', {}));
    status = got.value;
    error = got.error;
  }
  /** Where this architecture can be shared with the team of the workspace, while it is not. */
  let team = $state.raw<TeamPlace | null>(null);
  const sharing = $derived(sharingOf(status));
  const connected = $derived(sharing.connected);
  const canPublish = $derived(sharing.writes && !sharing.inStep && (status?.changes ?? 0) > 0);
  provideSharedAsOf(() => sharing.asOf);

  /** Counts the pulls and publishes, so what is drawn is read again after each. */
  let stamp = $state(0);
  /** Counts what a view wrote and has read again itself: an open card shows some of the same. */
  let edits = $state(0);
  let pulling = false;
  async function pull(): Promise<void> {
    menuOpen = false;
    if (pulling) return;
    pulling = true;
    const got = outcome(await handle.call('register.pull', {}));
    pulling = false;
    if (got.value !== null && (got.value.updated > 0 || got.value.new_conflicts > 0)) stamp += 1;
    await loadStatus();
    // The status names what failed of a shared register; its line says it (SM-RG-65).
    if (got.error !== null && !status?.shared?.trouble) error = got.error;
  }

  // The team's news of a register shared through a repository: asked for when the screen opens and while it is
  // the one in front, and only shown. A tab that is not in front is not drawn, so it asks nothing.
  // spec: ordin-desktop/components/ScreensModule#SM-RG-65
  const NEWS_EVERY_MS = 5 * 60_000;
  let asking = false;
  async function askNews(): Promise<void> {
    const of = main?.id;
    if (asking || of === undefined || status?.shared == null) return;
    asking = true;
    const got = outcome(await handle.call('register.check_shared', {}));
    asking = false;
    if (main?.id !== of) return;
    if (got.value !== null) status = got.value;
    else error = got.error;
    // Kept in step: what the team has is taken at once.
    // spec: ordin-desktop/components/ScreensModule#SM-RG-75
    if (sharing.inStep && status?.shared?.newer === true) await pull();
  }
  const news = $derived(!sharing.inStep && (status?.shared?.newer === true || (status?.newer_revision ?? 0) > 0));
  /** What could not be done with the shared register, with its one act. */
  const trouble = $derived.by((): ServiceError | null => {
    const code = status?.shared?.trouble;
    return code ? { code, message: codeWords(code), action: code === 'RGS_SHARED_SIGN_IN' ? 'sign_in_again' : 'try_again' } : null;
  });

  // While the view is open a newer state on a team server is taken as soon as the status names it (DSK-RG-1);
  // that never discards a local edit. One that failed waits for the next newer state or the person.
  // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-1
  // spec: ordin-desktop/components/ScreensModule#SM-RG-32
  const LOOK_EVERY_MS = 5_000;
  let tried = 0;
  async function look(): Promise<void> {
    // Ordin makes the first register when it is asked to add something.
    if (main === null) return void (used !== null && (await loadRegisters()));
    const got = outcome(await handle.call('register.status', {}));
    if (got.value === null) {
      if (status === null) error = got.error;
      return;
    }
    status = got.value;
    // Ordin connects it meanwhile, or finds that it has to ask.
    // spec: ordin-desktop/components/ScreensModule#SM-RG-74
    if (!sharing.connected && page === null) void teamPlaceOf(backend, workspace_id).then((place) => (team = place));
    const newer = got.value.newer_revision ?? 0;
    if (newer > tried) {
      tried = newer;
      await pull();
    }
  }
  /** Reads which registers the workspace uses. Another register starts the screen afresh: what was open,
   * chosen or half typed belongs to the one before, and must not be saved into this one. */
  async function loadRegisters(): Promise<void> {
    const [choice, list] = await Promise.all([backend.handle.call('register.workspace', { workspace_id }), backend.handle.call('register.list', {})]);
    const [got, all] = [outcome(choice), outcome(list)];
    if (got.value === null || all.value === null) {
      error = got.error ?? all.error;
      return;
    }
    const before = main?.id;
    registers = all.value;
    used = got.value;
    error = null;
    void teamPlaceOf(backend, workspace_id).then((place) => (team = place));
    if (main?.id === before) return;
    menuOpen = planning = came = false;
    pane = 'none';
    page = form = open = dependencies = record = said = left = status = null;
    request = undefined;
    tier = 'local';
    tried = 0;
    stamp += 1;
    resumeLeanix();
    await look();
    await askNews();
  }
  $effect(() => {
    registerChanges();
    untrack(() => void loadRegisters());
  });
  // The import from LeanIX outlives the screen while its tab is open: the person may be in Settings › LeanIX.
  // spec: ordin-desktop/components/ScreensModule#SM-CI-2
  // spec: ordin-desktop/components/ScreensModule#SM-CI-3
  let here = true;
  const tabOpen = (): boolean => here || app.screens.tabs(ScreenAreaState.scope(backend.id, workspace_id)).some((x) => x.key === REGISTER_SCREEN);
  function resumeLeanix(): void {
    const model = view === null ? leanixImportOf(backend.id, workspace_id) : null;
    if (model === null) return;
    if (model.register === main?.id) page = { kind: 'leanix', model };
    else leaveLeanixImport(backend.id, workspace_id);
  }
  function closeLeanix(): void {
    leaveLeanixImport(backend.id, workspace_id);
    page = null;
  }
  onDestroy(() => {
    here = false;
    if (view === null && !tabOpen()) leaveLeanixImport(backend.id, workspace_id);
  });
  onMount(() => {
    const timer = setInterval(() => void look(), LOOK_EVERY_MS);
    const asks = setInterval(() => { if (!document.hidden) void askNews(); }, NEWS_EVERY_MS);
    return () => {
      clearInterval(timer);
      clearInterval(asks);
    };
  });

  function edit(id: string | null): void {
    menuOpen = false;
    pane = 'none';
    form = { id };
  }
  function show(next: 'export' | 'delete' | 'registers' | 'copy' | 'unread' | 'share'): void {
    menuOpen = false;
    pane = 'none';
    said = left = null;
    came = false;
    page = { kind: next };
  }
  function run(act: RegisterAct): void {
    menuOpen = false;
    const at = viewOf(act);
    if (at !== null && at !== view?.view) {
      askRegister(backend.id, workspace_id, act);
      openScreen(app, backend.id, workspace_id, makeKey(REGISTER_SCREEN, at));
    } else if (act === 'add') edit(null);
    else if (act === 'principle') add();
    else if (act === 'publish') pane = 'review';
    else if (act === 'pull') void pull();
    else if (act === 'import') void chooseImport();
    else if (act === 'leanix') {
      if (main === null) return;
      said = left = null;
      came = false;
      pane = 'none';
      page = { kind: 'leanix', model: openLeanixImport(backend.id, workspace_id, new LeanixImportModel(backend.handle, handle, main.id, tabOpen)) };
    } else if (act === 'pdf') void savePdf();
    else show(act);
  }
  const entries = $derived(registerEntries({ register: main?.name ?? '', tier, connected, writes: sharing.writes, changes: status?.changes ?? 0, others: others.length, team: team !== null && !team.waits, inStep: sharing.inStep, leanix: answersAll(backend, LEANIX_COMMANDS) }));
  /** Shared: Ordin keeps it in step from now on. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-73
  async function sharedNow(): Promise<void> {
    page = team = null;
    await loadStatus();
    await tick();
    list?.focus();
  }
  /** Opens a target, a pattern or a principle on its own screen, which finds here which one. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-66
  function openRecord(at: RegisterView, id: string): void {
    askRecord(backend.id, workspace_id, { view: at, id });
    if (at !== view?.view) openScreen(app, backend.id, workspace_id, makeKey(REGISTER_SCREEN, at));
  }
  $effect(() => {
    const one = used !== null ? askedRecordOf(backend.id, workspace_id) : null;
    if (one === null || one.view !== view?.view) return;
    untrack(() => {
      recordOpened(backend.id, workspace_id);
      if (main === null) return;
      if (editing) said = t('register-finish-first');
      else {
        tier = 'local';
        pane = 'none';
        record = one.id;
      }
    });
  });
  // Chosen in the tree's menu, which works on "Your draft". What is half typed here is not thrown away.
  $effect(() => {
    const act = used !== null ? askedOf(backend.id, workspace_id) : null;
    if (act === null || viewOf(act) !== (view?.view ?? null)) return;
    untrack(() => {
      answered(backend.id, workspace_id);
      if (main === null) return;
      if (editing) said = t('register-finish-first');
      else {
        tier = 'local';
        run(act);
      }
    });
  });
  async function chooseImport(): Promise<void> {
    menuOpen = false;
    pane = 'none';
    said = left = null;
    came = false;
    const got = outcome(await handle.call('register.read_import', {}));
    error = cancelled(got.error) ? null : got.error;
    if (got.value !== null) page = { kind: 'import', preview: got.value };
  }
  /** A page of the element list has done its work: the list is read again, and the words say what it did. */
  async function done(words: string, change: 'none' | 'import' | 'delete'): Promise<void> {
    page = null;
    said = words;
    came = change === 'import';
    if (change !== 'none') {
      open = null;
      dependencies = null;
      stamp += 1;
      void loadStatus();
    }
    await tick();
    list?.focus();
  }

  /** The copies are in the draft: the screen is drawn again, and the focus is on the words that say so. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  async function copied(answer: Copied, from: string): Promise<void> {
    page = null;
    said = t('register-copied', { count: answer.ids.length, register: main?.name ?? '' });
    left = answer.left_out.length === 0 ? null : { from, items: answer.left_out };
    stamp += 1;
    void loadStatus();
    await tick();
    words?.focus();
  }
  function leftWords({ on, what }: LeftOut): string {
    if ('field' in what) return t('register-left-field', { on, name: what.field.label });
    if ('approved' in what) return t('register-left-approved', { on, name: what.approved.name });
    if ('family' in what) return t('register-left-family', { on, name: what.family.name });
    if ('parent' in what) return t('register-left-parent', { on, name: what.parent.name });
    if ('objective' in what) return t('register-left-objective', { on, name: what.objective.name });
    if ('pattern' in what) return t('register-left-pattern', { on, name: what.pattern.name });
    if ('initiative' in what) return t('register-left-initiative', { on, name: what.initiative.name });
    if ('clash' in what) return t('register-left-clash', { on, name: what.clash.name });
    if ('assessments' in what) return t('register-left-assessments', { on, count: what.assessments.count });
    return t('register-left-exceptions', { on, count: what.exceptions.count });
  }

  let widget = $state<{ sections: () => DocSection[] | Promise<{ sections: DocSection[]; error: ServiceError | null }>; shot?: () => Shot | null } | null>(null);
  /** Whether a picture is open that can be saved as a file. */
  const pictured = $derived((widget?.shot?.() ?? null) !== null);
  /** Saves the open picture; what came of it is said here, and in the enlarged view when it was asked there. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  async function savePictureAs(kind: FileKind): Promise<SavedWords> {
    menuOpen = false;
    if (kind === 'pdf') {
      await savePdf();
      return { said, error };
    }
    const shot = widget?.shot?.() ?? null;
    if (writing || shot === null) return { said: null, error: null };
    writing = true;
    came = false;
    left = said = error = null;
    try {
      const got = await savePicture(backend.handle, kind, shot, main?.name ?? '');
      ({ said, error } = got);
      return got;
    } finally {
      writing = false;
    }
  }
  let writing = false;
  async function drawnSections(): Promise<{ sections: DocSection[]; error: ServiceError | null }> {
    const got = await (widget?.sections() ?? []);
    return Array.isArray(got) ? { sections: got, error: null } : got;
  }
  /** Saves the view as it is shown, or the register report on the element list. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  async function savePdf(): Promise<void> {
    menuOpen = false;
    if (writing) return;
    writing = true;
    came = false;
    left = null;
    error = null;
    said = t('register-pdf-saving');
    try {
      const got = view === null ? await registerReport(handle, tier) : await drawnSections();
      if (got.error !== null || got.sections.length === 0) {
        error = got.error;
        said = got.error === null ? t('register-pdf-nothing') : null;
        return;
      }
      const title = t('register-pdf-title', { view: t(view?.label ?? 'register-heading'), register: main?.name ?? '' });
      const as_of = stripIsolates([tierWords(tier, sharing.asOf), dateWords(todayHere())].join(' · '));
      const sent = outcome(await handle.call('register.save_pdf', { file_name: fileNameOf(title), document: { title: stripIsolates(title), as_of, sections: got.sections } }));
      error = cancelled(sent.error) ? null : sent.error;
      said = sent.value === null ? null : t('register-pdf-saved', { file: sent.value.saved_path });
    } finally {
      writing = false;
    }
  }
  /** Everything drawn is read again, and the saved element's card opens. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  async function saved(id: string): Promise<void> {
    form = null;
    stamp += 1;
    void loadStatus();
    await openCard(id);
  }
  function add(): void {
    if (adds === null) return edit(null);
    menuOpen = false;
    pane = 'none';
    planning = true;
  }
  /** A target or a pattern changed: everything drawn is read again, and the focus stays on the screen. */
  async function planned(): Promise<void> {
    stamp += 1;
    void loadStatus();
    await tick();
    centre?.focus();
  }
  async function changed(what: 'relations' | 'principles' | 'deleted'): Promise<void> {
    if (what === 'deleted') {
      open = null;
      dependencies = null;
    }
    stamp += 1;
    void loadStatus();
    if (what !== 'principles') return;
    // The card is drawn afresh, so the row that had the focus is gone.
    await tick();
    card?.focus();
  }

  /** The element whose card is still being read, and is brought into view once it is drawn. */
  let arriving: string | null = null;
  /** Opens the element card. It can be below what opened it, so the focus and the view move to it. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  async function openCard(id: string, relatedTo: { id: string; name: string } | null = null, keepMap = false): Promise<void> {
    arriving = open?.id === id ? null : id;
    open = { id, relatedTo };
    if (!keepMap) dependencies = null;
    await tick();
    card?.focus();
  }
  // The card is empty until its values are read, so the focus alone would leave most of it out of view.
  function drawn(id: string): void {
    if (arriving !== id) return;
    arriving = null;
    // Opened at a relation, the card has already moved the focus and the view to that relation.
    if (open?.relatedTo == null) card?.scrollIntoView?.({ block: 'nearest' });
  }
  /** Lists the elements behind a figure under the view, and takes the person to them. */
  async function drill(next: SearchRequest): Promise<void> {
    request = { ...next, tier };
    open = null;
    await tick();
    list?.focus();
    list?.scrollIntoView?.({ block: 'nearest' });
  }
</script>

<section class="register screen-section" aria-labelledby="register-heading">
  <header class="screen-header">
    <div class="title"><h2 id="register-heading">{t(view?.label ?? 'register-heading')}</h2>{#if main !== null}<p class="notice small" data-testid="register-name">{main.name}{#if alsoIn.length > 0}{' · '}{t('register-also-in', { workspaces: workspaceWords(alsoIn, backend.workspaces) })}{/if}</p>{/if}</div>
    {#if main !== null}
    <label class="tier-switch">{t('register-tier-switch')}
      <select value={tier} onchange={(e) => (tier = e.currentTarget.value as Tier)} disabled={editing} aria-label={t('register-tier-switch')}>
        <option value="local">{t('register-tier-local')}</option>
        {#if connected}<option value="shared">{tierWords('shared', sharing.asOf)}</option>{/if}
      </select>
    </label>
    {#if tier === 'local' && !editing && (view === null || adds !== null)}<button type="button" class="icon-button" aria-label={plus} title={plus} onclick={add}><Icon name="plus" /></button>{/if}
    {#if canPublish && !editing && view === null}<button type="button" data-default="true" class="publish" onclick={() => (pane = 'review')}>{t('register-publish')}</button>{/if}
    {#if !editing}<div class="menu-host">
      <button type="button" class="icon-button" aria-label={t('register-menu')} title={t('register-menu')} aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" /></button>
      {#if menuOpen}
        <div role="menu">
          {#if view === null}
            {#each entries as e (e.act)}{#if e.starts}<hr />{/if}<button type="button" role="menuitem" class:danger={e.danger} onclick={() => run(e.act)}>{e.words}</button>{/each}
          {:else}
            {#if tier === 'local' && adds !== null}<button type="button" role="menuitem" onclick={add}>{t(adds, { register: main.name })}</button>{/if}
            <button type="button" role="menuitem" onclick={() => void savePdf()}>{t('register-save-pdf')}</button>
            {#if pictured}
              <button type="button" role="menuitem" onclick={() => void savePictureAs('png')}>{t('register-save-png')}</button>
              <button type="button" role="menuitem" onclick={() => void savePictureAs('drawio')}>{t('register-save-drawio')}</button>
            {/if}
          {/if}
        </div>
      {/if}
    </div>{/if}
    {/if}
  </header>
  <ErrorLine {error} onretry={used === null ? () => void loadRegisters() : undefined} />
  {#if used !== null && main === null}
    <FirstRegister handle={backend.handle} workspaceId={workspace_id} workspaces={backend.workspaces} {registers} onchosen={registersChanged} />
  {:else if main !== null}
  <p class="notice said" role="status" bind:this={words} tabindex="-1">{said ?? ''}{#if came}{' '}<button type="button" onclick={() => (pane = 'review')}>{t('register-import-show')}</button>{/if}</p>
  {#if left !== null}
    <div class="notice" data-testid="left-out">
      <p>{t('register-left-out', { register: left.from })}</p>
      <ul>{#each left.items as x, n (n)}<li>{leftWords(x)}</li>{/each}</ul>
    </div>
  {/if}
  <ErrorLine error={trouble} onretry={() => void (news ? pull() : askNews())} onsignin={() => openScreen(app, app.local.id, null, makeKey(SCREEN_IDS.settings, 'sign-ins'))} />
  <div role="status" data-testid="register-news">
    {#if news && trouble === null}<p class="notice">{t('register-newer')} <button type="button" onclick={() => void pull()}>{t('register-newer-get')}</button></p>{/if}
    {#if status?.shared?.confirming}<p class="notice">{t('register-confirming')}</p>{/if}
    {#if (status?.shared?.left_out ?? 0) > 0 && !editing}<p class="notice"><button type="button" class="link" onclick={() => show('unread')}>{t('register-unread', { count: status?.shared?.left_out ?? 0 })}</button></p>{/if}
  </div>
  {#if view === null && tier === 'local' && team !== null && status !== null && !connected && !editing}
    <p class="notice" data-testid="only-here">{#if team.waits}{t('register-only-here-waits')}{:else}{t('register-only-here')} <button type="button" onclick={() => show('share')}>{t('register-share')}</button>{/if}</p>
  {:else if sharing.inStep && tier === 'local' && (status?.changes ?? 0) > 0 && (status?.conflicts ?? 0) === 0 && pane !== 'review' && !editing}
    <p class="notice" data-testid="in-step">
      {#if (status?.shared?.held ?? 0) > 0}{t('register-held', { count: status?.shared?.held ?? 0 })} <button type="button" onclick={() => (pane = 'review')}>{t('register-held-open')}</button>
      {:else}{t('register-on-its-way', { count: status?.changes ?? 0 })}{/if}
    </p>
  {:else if view === null && tier === 'local' && canPublish && pane !== 'review' && !editing}
    <p class="notice" data-testid="unseen">{t('register-unseen', { count: status?.changes ?? 0 })} <button type="button" onclick={() => (pane = 'review')}>{t('register-publish-open')}</button></p>
  {/if}
  {#if (status?.conflicts ?? 0) > 0 && pane !== 'review'}
    <p class="notice" role="status">{t('register-conflicts', { count: status?.conflicts ?? 0 })} <button type="button" onclick={() => (pane = 'review')}>{t('register-conflicts-open')}</button></p>
  {/if}

  {#if pane === 'review'}
    {#key stamp}
      <ChangeSetReview {handle} tier="local" connected={sharing.writes} onopen={(id) => void openCard(id)} onrecord={openRecord} onpublished={() => { pane = 'none'; stamp += 1; void loadStatus(); }} onresolved={() => void loadStatus()} onpull={() => void pull()} />
    {/key}
  {/if}

  {#if page?.kind === 'registers'}
    <ChangeRegisterForm handle={backend.handle} workspaceId={workspace_id} workspaces={backend.workspaces} {registers} used={main} onclose={() => (page = null)} onsaved={() => { page = null; registersChanged(); }} />
  {:else if page?.kind === 'share' && team !== null}
    <ShareWithTeam backend={backend.handle} {handle} workspaceId={workspace_id} place={team} alsoIn={alsoIn.length === 0 ? null : workspaceWords(alsoIn, backend.workspaces)} onsignin={() => openScreen(app, app.local.id, null, makeKey(SCREEN_IDS.settings, 'sign-ins'))} onclose={() => (page = null)} onshared={() => void sharedNow()} />
  {:else if page?.kind === 'copy'}
    <CopyPage handle={backend.handle} workspaceId={workspace_id} into={main} {others} onclose={() => (page = null)} ongone={registersChanged} oncopied={(answer, from) => void copied(answer, from)} />
  {:else if page?.kind === 'unread'}
    <UnreadItems {handle} onclose={() => (page = null)} />
  {:else if page?.kind === 'export'}
    <ExportForm {handle} register={main.name} {tier} onclose={() => (page = null)} onsaved={(words) => void done(words, 'none')} />
  {:else if page?.kind === 'import'}
    <ImportPage {handle} register={main.name} preview={page.preview} onclose={() => (page = null)} onsaved={(words) => void done(words, 'import')} />
  {:else if page?.kind === 'leanix'}
    <LeanixImportPage model={page.model} register={main.name} {connected} inStep={sharing.inStep} onsettings={() => openScreen(app, app.local.id, null, makeKey(SCREEN_IDS.settings, 'leanix'))} onclose={closeLeanix} onimported={(words) => { closeLeanix(); void done(words, 'import'); }} />
  {:else if page?.kind === 'delete'}
    <DeletePage {handle} register={main.name} {connected} inStep={sharing.inStep} onclose={() => (page = null)} ondeleted={(words) => void done(words, 'delete')} />
  {:else if form !== null}
    <ElementForm {handle} register={main.name} id={form.id} onclose={() => (form = null)} onsaved={(id) => void saved(id)} />
  {:else}
  <div class="layout" class:with-card={open !== null}>
  <div class="main">
  {#if view !== null}
    <div class="view" bind:this={centre} tabindex="-1" class:named={view.view !== 'matrix' && view.view !== 'dependencies' && record === null}>
    {#key stamp}
      {#if view.view === 'inventory'}
        <ReportFigure bind:this={widget} {handle} {tier} report="inventory" ondrill={(r) => void drill(r)} />
      {:else if view.view === 'landscape'}
        <LandscapeMap bind:this={widget} {handle} {tier} ondrill={(r) => void drill(r)} onopen={(id) => void openCard(id)} />
      {:else if view.view === 'dependencies'}
        <DependencyMap bind:this={widget} {handle} {tier} onopen={(id) => void openCard(id)} />
      {:else if view.view === 'overlap'}
        <OverlapMap bind:this={widget} {handle} {tier} onopen={(id) => void openCard(id)} />
      {:else if view.view === 'portfolio'}
        <ApplicationPortfolio bind:this={widget} {handle} {tier} onopen={(id) => void openCard(id)} />
      {:else if view.view === 'matrix'}
        <RegisterMatrix bind:this={widget} {handle} {tier} onopen={(id, relatedTo) => void openCard(id, relatedTo)} />
      {:else if view.view === 'radar'}
        <TechnologyRadar bind:this={widget} {handle} {tier} onopen={(id) => void openCard(id)} />
      {:else if view.view === 'roadmap'}
        <RoadmapWidget bind:this={widget} {handle} {tier} onopen={(id) => void openCard(id)} onedit={edit} onchanged={() => void changed('relations')} />
      {:else if view.view === 'targets'}
        <TargetArchitectures onsave={savePictureAs} bind:this={widget} {handle} register={main.name} {tier} bind:chosen={record} bind:adding={planning} onopen={(id) => void openCard(id)} onchanged={() => void planned()} />
      {:else if view.view === 'patterns'}
        <ReferencePatterns onsave={savePictureAs} bind:this={widget} {handle} register={main.name} {tier} bind:chosen={record} bind:adding={planning} onopen={(id) => void openCard(id)} onchanged={() => void planned()} onedited={() => void loadStatus()} />
      {:else if view.view === 'principles'}
        <ArchitecturePrinciples bind:this={widget} {handle} register={main.name} {tier} bind:chosen={record} bind:adding={planning} onopen={(id) => void openCard(id)} onedited={() => { edits += 1; void loadStatus(); }} />
      {:else}
        <MaturityAssessment bind:this={widget} {handle} {tier} onopen={(id) => void openCard(id)} />
      {/if}
    {/key}
    </div>
  {/if}
    {#if view === null || request !== undefined}
      <div class="list" bind:this={list} tabindex="-1">
        {#key stamp}<ElementList {handle} {tier} request={request ?? everything(tier)} onopen={(item) => void openCard(item.element.id)} />{/key}
      </div>
    {/if}
    {#if dependencies !== null}<DependencyMap {handle} {tier} id={dependencies.id} name={dependencies.name} onopen={(id) => void openCard(id, null, true)} />{/if}
  </div>
    {#if open !== null && !planning}
      <aside class="pane" bind:this={card} tabindex="-1">
        {#key stamp}<ElementCard {handle} {tier} {edits} id={open.id} relatedTo={open.relatedTo} ondrawn={drawn} ondependencies={(id, name) => (dependencies = { id, name })} onedit={edit} onchanged={(what) => void changed(what)} onopen={(id) => void openCard(id)} onclose={() => { open = null; dependencies = null; }} />{/key}
      </aside>
    {/if}
  </div>
  {/if}
  {/if}
</section>

<style>
  .register {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  .screen-header {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
  }
  .screen-header h2 {
    margin: 0;
  }
  .title {
    margin-inline-end: auto;
  }
  .small {
    font-size: 13px;
  }
  .tier-switch {
    display: flex;
    align-items: center;
    gap: var(--space-06);
    font-size: 14px;
  }
  .tier-switch select {
    appearance: none;
    block-size: 36px;
    font-size: 14px;
    padding-inline: var(--space-sm) 1.75rem;
    border: 1px solid var(--color-border-control);
    border-radius: var(--radius-md);
    background:
      linear-gradient(45deg, transparent 50%, currentColor 50%) right 0.85rem center / 5px 5px no-repeat,
      linear-gradient(-45deg, transparent 50%, currentColor 50%) right 0.55rem center / 5px 5px no-repeat,
      var(--color-surface);
  }
  /* The side panes change the width of the centre, so the layout follows the centre, not the window. */
  .register {
    container: register / inline-size;
  }
  .layout {
    display: grid;
    gap: var(--space-md);
    grid-template-columns: minmax(0, 1fr);
    align-items: start;
  }
  .main,
  .view {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
    min-inline-size: 0;
  }
  /* Focused by the screen, not by the person: the view moves there, so no ring round the whole pane. */
  .view:focus,
  .pane:focus,
  .list:focus {
    outline: none;
  }
  @container register (min-width: 62rem) {
    .with-card {
      grid-template-columns: minmax(0, 1fr) 24rem;
    }
    .pane {
      position: sticky;
      inset-block-start: 0;
      max-block-size: calc(100dvh - 8rem);
      overflow: auto;
    }
  }
  @container register (min-width: 100rem) {
    .with-card {
      grid-template-columns: minmax(0, 1fr) 28rem;
    }
  }
  /* The screen's own heading already names the view; the widget keeps its name for assistive technology. */
  .named :global(.widget-header h3) {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  [role='menu'] button {
    text-align: start;
    white-space: nowrap;
  }
  .notice {
    margin: 0;
    color: var(--color-text-secondary);
  }
  .said:focus {
    outline: none;
  }
  .notice p,
  .notice ul {
    margin: 0;
  }
  .said:empty {
    display: none;
  }
  hr {
    inline-size: 100%;
    margin: 0;
    border: 0;
    border-block-start: 1px solid var(--color-line);
  }
  .menu-host {
    position: relative;
  }
  [role='menu'] {
    position: absolute;
    right: 0;
    display: flex;
    flex-direction: column;
    background: var(--color-surface);
    border: 1px solid var(--color-line);
    z-index: 2;
  }
</style>
