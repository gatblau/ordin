// The workflow screen and its editor (SM-NS-5; screen `workflow:<workflow id>`). Every control block is drawn
// and changed in place (SM-WF-6, SM-WF-7); a block's positions are the service's, never recomputed here.
//
// spec: ordin-desktop/components/ScreensModule#SM-NS-5
// spec: ordin-desktop/components/ScreensModule#SM-WF-7
// spec: ordin-desktop/components/ScreensModule#SM-WF-10
// spec: ordin-desktop/components/ScreensModule#SM-WF-11
// spec: ordin-desktop/components/ScreensModule#WFF_NAME_DUPLICATE
import { stripIsolates, t } from '../../i18n/fluent';
import type {
  ApplicationCheck,
  CheckProblem,
  ListSource,
  RepositoryFolder,
  ServiceError,
  Workspace,
  WorkflowFile,
  WorkflowSummary,
  WorkflowFileStep,
  WorkflowView,
  WorkflowRunFacts,
  WorkflowRunInput,
  WorkflowRunLimits,
  ContentRef,
} from '../../service-api/types.gen';
import { SvelteMap } from 'svelte/reactivity';

import type { CommandOutcome, ResultOf } from '../../backend/backend';

import { Announcer, type Handle } from '../fixed/util';

/**
 * What a workflow row's menu in the tree asks of the workflow's screen (SM-WF-3): the screen opens and starts
 * the same action as its own button. Kept per workflow id until the screen has read the workflow.
 *
 * spec: ordin-desktop/components/ScreensModule#SM-WF-3
 */
export type WorkflowAction = 'run' | 'change' | 'duplicate' | 'export' | 'share' | 'rename' | 'remove';
const pendingActions = new SvelteMap<string, WorkflowAction>();
/** The check's notices of an import, drawn at the top of the imported workflow's screen (SM-WF-5). */
const pendingNotices = new Map<string, CheckProblem[]>();

export function requestWorkflowAction(workflowId: string, action: WorkflowAction): void {
  pendingActions.set(workflowId, action);
}
export function takeWorkflowAction(workflowId: string): WorkflowAction | null {
  const action = pendingActions.get(workflowId) ?? null;
  if (action !== null) pendingActions.delete(workflowId);
  return action;
}
export function hasWorkflowAction(workflowId: string): boolean {
  return pendingActions.has(workflowId);
}
export function keepImportNotices(workflowId: string, notices: CheckProblem[]): void {
  if (notices.length > 0) pendingNotices.set(workflowId, notices);
}

export type Panel = 'rename' | 'duplicate' | 'export' | 'remove' | 'share' | null;
export type AgentStep = Extract<WorkflowFileStep, { kind: 'agent' }>;

const DIALOG_CANCELLED = 'DSK_DIALOG_CANCELLED';

/**
 * Where a step or block is: the indexes from `file.steps` down, each step index inside a block followed by the
 * path it is in (the index of an **If** or **Ask me** path; 0 for **For each** and **Repeat until**). `[2, 1, 0]` is the
 * first step of the second path of the third block. A list is addressed the same way without the last index.
 */
export type Address = readonly number[];
/** What **Add…** offers (SM-WF-7); `agent` puts a request to Ordin into the message box instead. */
export type AddChoice = 'agent' | 'if' | 'ask_me' | 'for_each' | 'repeat_until' | 'run_workflow';
/** **Decided by**: Ordin, one of the application's checks, or you. */
export type DeciderChoice = 'ordin' | 'person' | ApplicationCheck;
export const APPLICATION_CHECKS: readonly ApplicationCheck[] = ['list_has_items', 'step_failed', 'check_found_shortfall', 'document_changed'];

// SPEC-GAP-1: SM-WF-7 bounds the maximum and the number of choices by "file.limits' company maximum for that
// kind", but `WorkflowFileLimits` carries no such field. These are the bounds `workflows.check` enforces
// (crates/ordin-host/src/wff.rs: paths 2..=4, max_items 1..=50, max_times 1..=10), so the screen never offers
// a value the check refuses.
const MAX_ITEMS = 50;
const MAX_TIMES = 10;
const MAX_PATHS = 4;
/** The default maximum of a new **For each** or **Repeat until** (SM-WF-7). */
const NEW_BLOCK_MAX = 3;

/** The list a list address names, in `file`; `null` when the address names no list. */
export function listAt(file: WorkflowFile, at: Address): WorkflowFileStep[] | null {
  let list: WorkflowFileStep[] = file.steps;
  for (let i = 0; i < at.length; i += 2) {
    const block = list[at[i] as number];
    const path = at[i + 1] ?? 0;
    if (block === undefined) return null;
    if (block.kind === 'if') {
      const named = block.paths[path];
      if (named === undefined) return null;
      list = named.steps;
    } else if (block.kind === 'for_each' || block.kind === 'repeat_until') list = block.steps;
    else return null;
  }
  return list;
}

/** The step or block at an address, in `file`. */
export function stepAt(file: WorkflowFile, at: Address): WorkflowFileStep | null {
  return listAt(file, at.slice(0, -1))?.[at[at.length - 1] as number] ?? null;
}

/** The key that tells repository folders apart. */
export const folderKey = (f: RepositoryFolder): string => `${f.host}\n${f.repository}\n${f.folder}`;

/** Every position drawn in `steps`, nested ones included. */
function positionsOf(steps: WorkflowFileStep[], into: Set<string>): Set<string> {
  for (const step of steps) {
    into.add(step.position);
    if (step.kind === 'if') for (const path of step.paths) positionsOf(path.steps, into);
    else if (step.kind === 'for_each' || step.kind === 'repeat_until') positionsOf(step.steps, into);
  }
  return into;
}

export function cloneFile(file: WorkflowFile): WorkflowFile {
  return JSON.parse(JSON.stringify(file)) as WorkflowFile;
}

/** The version a screen without an explicit one acts on: the one the view holds, else the newest line. */
export function currentVersion(view: WorkflowView): number {
  return view.version ?? view.versions.reduce((n, v) => Math.max(n, v.version), 0);
}

/** The value of one input on the screen (SM-WF-16 item 3): text, the lines of a list, or a chosen document. */
export type InputValue = string | ContentRef | null;

/** SM-WF-16 item 5: the three limits **Run** sends, in the order the screen draws them. */
export const LIMIT_KEYS = ['wall_clock_minutes', 'max_rounds', 'failure_repeat_limit'] as const;
export type LimitKey = (typeof LIMIT_KEYS)[number];

export class WorkflowController {
  view = $state.raw<WorkflowView | null>(null);
  error = $state.raw<ServiceError | null>(null);
  panelError = $state.raw<ServiceError | null>(null);
  panel = $state<Panel>(null);
  workspaces = $state.raw<Workspace[]>([]);
  editing = $state(false);
  draft = $state.raw<WorkflowFile | null>(null);
  problems = $state.raw<CheckProblem[]>([]);
  notices = $state.raw<CheckProblem[]>([]);
  changeNote = $state('');
  askingDiscard = $state(false);
  renameName = $state('');
  renameEmpty = $state(false);
  duplicateName = $state('');
  duplicateTo = $state('');
  savedAs = $state<number | null>(null);
  renamedFrom = $state<string | null>(null);
  /** SM-WF-16: what the screen says before **Run** (`workflows.run_facts`); `null` until it answers or without it. */
  facts = $state.raw<WorkflowRunFacts | null>(null);
  /** SM-WF-16 item 3: the inputs' values, by label, kept on the screen only. */
  values = $state<Record<string, InputValue>>({});
  /** SM-WF-16 item 5: this run's limits, starting at the workflow's own. */
  limits = $state<WorkflowRunLimits>({ max_rounds: 1, wall_clock_minutes: 1, failure_repeat_limit: 1 });
  starting = $state(false);
  startError = $state.raw<ServiceError | null>(null);
  /** The import check's notices, shown at the top until the screen closes (SM-WF-5). */
  importNotices = $state.raw<CheckProblem[]>([]);
  readonly announcer = new Announcer();
  readonly #handle: Handle;
  readonly #onclosed: () => void;
  readonly #onchanged: () => void;
  readonly #onstarted: (crewRunId: string) => void;
  #original = '';
  /** The distinct folders **Share…** offers (SM-WF-11), read when the panel opens. */
  shareFolders = $state.raw<RepositoryFolder[]>([]);
  shareFolder = $state('');
  shareFoldersRead = $state(false);
  shareSent = $state(false);
  sentBack = $state(false);

  /**
   * `onchanged` re-reads the tree after `workflows.share`, `send_back` and `keep_as_own`, which raise no
   * `workspace_changed` (SA-SM-WF-03).
   */
  constructor(
    handle: Handle,
    readonly workflowId: string,
    readonly workspaceId: string | null,
    onclosed: () => void = () => undefined,
    onchanged: () => void = () => undefined,
    onstarted: (crewRunId: string) => void = () => undefined,
  ) {
    this.#onstarted = onstarted;
    this.#handle = handle;
    this.#onclosed = onclosed;
    this.#onchanged = onchanged;
    this.importNotices = pendingNotices.get(workflowId) ?? [];
    pendingNotices.delete(workflowId);
  }

  get missingAgent(): boolean {
    return this.view?.agents.some((a) => a.presence === 'missing') ?? false;
  }
  /** **Share…** is offered only on a saved workflow that is not shared (SM-WF-10 item 3). */
  get canShare(): boolean {
    return this.view !== null && !this.view.workflow.shared && this.view.workflow.state === 'saved';
  }
  get imported(): boolean {
    return this.view?.workflow.state === 'not_saved_yet';
  }
  get dirty(): boolean {
    return this.editing && this.draft !== null && JSON.stringify(this.draft) !== this.#original;
  }

  async load(): Promise<void> {
    const out = await this.#handle.call('workflows.get', { workflow_id: this.workflowId });
    if (out.kind === 'error') return void (this.error = out.error);
    this.error = null;
    this.view = out.result;
    this.limits = {
      max_rounds: out.result.file.limits.max_rounds,
      wall_clock_minutes: out.result.file.limits.wall_clock_minutes,
      failure_repeat_limit: out.result.file.limits.failure_repeat_limit,
    };
    const version = out.result.version;
    if (version !== null && version !== undefined && out.result.workflow.state !== 'not_saved_yet') {
      const facts = await this.#handle.call('workflows.run_facts', { workflow_id: this.workflowId, version });
      this.facts = facts.kind === 'ok' ? facts.result : null;
    }
    if (this.codingPlaces(out.result.file).length > 0) await this.loadCodeSettings();
  }

  /** SM-WF-16 item 5: the most a limit may be; the workflow's own value until the facts answer. */
  limitMax(key: LimitKey): number {
    return this.facts?.maxima[key] ?? this.view?.file.limits[key] ?? 1;
  }

  /** SM-WF-16 item 5: − and + move a limit by one, from 1 to its maximum. */
  stepLimit(key: LimitKey, by: 1 | -1): void {
    this.limits[key] = Math.min(this.limitMax(key), Math.max(1, this.limits[key] + by));
  }

  /** SM-WF-16 item 1: the first required input without a value, or `null` when all have one. */
  get firstMissingInput(): string | null {
    for (const input of this.view?.file.inputs ?? []) {
      if (!input.required) continue;
      const v = this.values[input.label];
      if (v === null || v === undefined || (typeof v === 'string' && v.trim() === '')) return input.label;
    }
    return null;
  }

  /** SM-WF-16 item 1: why **Run** is unavailable, as a catalogue key and its arguments, or `null`. */
  get runBlocked(): { id: string; args?: Record<string, string> } | null {
    if (this.view === null) return { id: 'workflow-run-missing-agent' };
    if (this.missingAgent) return { id: 'workflow-run-missing-agent' };
    const label = this.firstMissingInput;
    return label === null ? null : { id: 'workflow-run-needs-input', args: { label } };
  }

  /** SM-WF-16: the inputs **Run** sends, one per filled field. */
  runInputs(): WorkflowRunInput[] {
    const out: WorkflowRunInput[] = [];
    for (const input of this.view?.file.inputs ?? []) {
      const v = this.values[input.label];
      if (v === null || v === undefined) continue;
      if (typeof v !== 'string') out.push({ label: input.label, value: { kind: 'document', content: v } });
      else if (input.kind === 'list') {
        const items = v.split('\n').map((l) => l.trim()).filter((l) => l !== '');
        if (items.length > 0) out.push({ label: input.label, value: { kind: 'list', items } });
      } else if (v.trim() !== '') out.push({ label: input.label, value: { kind: 'text', text: v } });
    }
    return out;
  }

  /** SM-WF-16: **Run** starts the run at once (`workflows.start`), once at a time; `ok` opens its progress. */
  async start(): Promise<void> {
    const view = this.view;
    if (view === null || this.starting || this.runBlocked !== null) return;
    const version = currentVersion(view);
    this.starting = true;
    const out = await this.#handle.call('workflows.start', {
      workflow_id: this.workflowId,
      version,
      inputs: this.runInputs(),
      limits: { ...this.limits },
    });
    this.starting = false;
    if (out.kind === 'error') return void (this.startError = out.error);
    this.startError = null;
    this.announcer.say(stripIsolates(t('workflow-started')));
    this.#onstarted(out.result.crew_run_id);
  }

  /** **Save to this workspace** on an imported workflow. */
  async saveImported(): Promise<void> {
    const view = this.view;
    if (view === null) return;
    const out = await this.#handle.call('workflows.save', {
      workflow_id: this.workflowId,
      base_version: view.version ?? null,
      change_note: stripIsolates(t('workflow-imported-note-text')),
      file: view.file,
    });
    if (out.kind === 'error') return void (this.error = out.error);
    this.savedAs = out.result.version;
    await this.load();
  }

  /** **Discard** of an imported workflow that was not saved. */
  async discardImported(): Promise<void> {
    const out = await this.#handle.call('workflows.discard_draft', { workflow_id: this.workflowId });
    if (out.kind === 'error') return void (this.error = out.error);
    this.#onclosed();
  }

  async restore(version: number): Promise<void> {
    const out = await this.#handle.call('workflows.restore', { workflow_id: this.workflowId, version });
    if (out.kind === 'error') return void (this.error = out.error);
    this.error = null;
    await this.load();
  }

  /**
   * Starts an action a tree menu asked for (SM-WF-3). **Run…** only brings the screen forward: the screen puts
   * focus on its first empty required input, since the inputs are filled there (SM-WF-16).
   */
  perform(action: WorkflowAction): void {
    if (action === 'run') return;
    else if (action === 'change') this.startEdit();
    else this.openPanel(action);
  }

  openPanel(panel: Exclude<Panel, null>): void {
    this.panelError = null;
    this.panel = panel;
    const view = this.view;
    if (view === null) return;
    if (panel === 'rename') {
      this.renameName = view.file.name;
      this.renameEmpty = false;
    } else if (panel === 'duplicate') {
      // A name that is sent to the core carries no bidirectional isolate marks.
      this.duplicateName = stripIsolates(t('workflow-copy-of', { name: view.file.name }));
      this.duplicateTo = view.workflow.workspace_id;
      void this.#loadWorkspaces();
    } else if (panel === 'share') {
      this.shareSent = false;
      void this.#loadShareFolders();
    }
  }
  closePanel(): void {
    this.panel = null;
    this.panelError = null;
  }

  async #loadShareFolders(): Promise<void> {
    const view = this.view;
    if (view === null) return;
    this.shareFoldersRead = false;
    const out = await this.#handle.call('workflows.list_in_repositories', { workspace_id: view.workflow.workspace_id });
    this.shareFoldersRead = true;
    if (out.kind === 'error') return void (this.panelError = out.error);
    const seen = new Map<string, RepositoryFolder>();
    for (const file of out.result) if (!seen.has(folderKey(file.folder))) seen.set(folderKey(file.folder), file.folder);
    this.shareFolders = [...seen.values()];
    this.shareFolder = this.shareFolders[0] !== undefined ? folderKey(this.shareFolders[0]) : '';
  }

  /** **Share…** in the panel: the folder exactly as `list_in_repositories` returned it, and the version shown. */
  async share(): Promise<void> {
    const view = this.view;
    const folder = this.shareFolders.find((f) => folderKey(f) === this.shareFolder);
    if (view === null || folder === undefined) return;
    const out = await this.#handle.call('workflows.share', { workflow_id: this.workflowId, version: currentVersion(view), folder });
    if (out.kind === 'error') return void (this.panelError = out.error);
    this.closePanel();
    this.shareSent = true;
    this.#onchanged();
    await this.load();
  }

  /** **Send back…** on a shared workflow changed here (SM-WF-10 item 1). */
  async sendBack(): Promise<void> {
    const out = await this.#handle.call('workflows.send_back', { workflow_id: this.workflowId });
    if (out.kind === 'error') return void (this.error = out.error);
    this.error = null;
    this.sentBack = true;
    this.#onchanged();
    await this.load();
  }

  /** **Keep it as my own**: the workflow stops following the repository; the screen reads it again. */
  async keepAsOwn(): Promise<void> {
    const out = await this.#handle.call('workflows.keep_as_own', { workflow_id: this.workflowId });
    if (out.kind === 'error') return void (this.error = out.error);
    this.error = null;
    this.#onchanged();
    await this.load();
  }

  /** **Use the newer version** (SM-WF-10 item 2): the saved version is announced as a save is. */
  async useNewer(): Promise<void> {
    const out = await this.#handle.call('workflows.use_newer', { workflow_id: this.workflowId });
    if (out.kind === 'error') return void (this.error = out.error);
    this.error = null;
    this.savedAs = out.result.version;
    this.announcer.say(t('workflow-saved-as', { version: out.result.version }));
    await this.load();
  }

  async #loadWorkspaces(): Promise<void> {
    const out = await this.#handle.call('workspaces.list', { filter: 'active' });
    if (out.kind === 'ok') this.workspaces = out.result;
  }

  /** The workspace choice: this one first, then the others of `workspaces.list`. */
  get workspaceChoices(): Workspace[] {
    const here = this.view?.workflow.workspace_id;
    const all = this.workspaces;
    return [...all.filter((w) => w.id === here), ...all.filter((w) => w.id !== here)];
  }

  /** **Rename**: an empty name is refused in place and not sent; `WFF_NAME_DUPLICATE` keeps the panel open. */
  async rename(): Promise<void> {
    const view = this.view;
    if (view === null) return;
    const name = this.renameName.trim();
    if (name === '') {
      this.renameEmpty = true;
      return;
    }
    this.renameEmpty = false;
    const old = view.file.name;
    const out = await this.#handle.call('workflows.rename', { workflow_id: this.workflowId, name });
    if (out.kind === 'error') return void (this.panelError = out.error);
    this.renamedFrom = old;
    this.closePanel();
    this.announcer.say(t('workflow-renamed-from', { name: old }));
    await this.load();
  }

  async duplicate(): Promise<void> {
    const view = this.view;
    if (view === null) return;
    const out = await this.#handle.call('workflows.duplicate', {
      workflow_id: this.workflowId,
      version: currentVersion(view),
      name: this.duplicateName.trim(),
      to_workspace_id: this.duplicateTo,
    });
    if (out.kind === 'error') return void (this.panelError = out.error);
    this.closePanel();
  }

  /** **Export…**: `workflows.export`, then the save dialog through `files.save_export`; a cancelled dialog draws nothing. */
  async export(): Promise<void> {
    const view = this.view;
    if (view === null) return;
    const out = await this.#handle.call('workflows.export', { workflow_id: this.workflowId, version: currentVersion(view) });
    if (out.kind === 'error') return void (this.panelError = out.error);
    const saved = await this.#handle.call('files.save_export', { file_name: out.result.file_name, text: out.result.yaml });
    if (saved.kind === 'error' && saved.error.code !== DIALOG_CANCELLED) return void (this.panelError = saved.error);
    this.closePanel();
  }

  /** **Remove…** after the confirmation (D11); the tab closes on `ok`. */
  async remove(): Promise<void> {
    const out = await this.#handle.call('workflows.remove', { workflow_id: this.workflowId, confirmed: true });
    this.closePanel();
    if (out.kind === 'error') return void (this.error = out.error);
    this.#onclosed();
  }

  // ---- the editor (SM-NS-5.3) ---------------------------------------------------------------------

  startEdit(): void {
    const view = this.view;
    if (view === null) return;
    this.draft = cloneFile(view.file);
    this.#original = JSON.stringify(this.draft);
    this.problems = [];
    this.notices = [];
    this.changeNote = '';
    this.askingDiscard = false;
    this.askingRemove = null;
    this.savedAs = null;
    this.editing = true;
    // SM-CG-8.4: the Repository choice needs the workspace's repositories open as projects.
    if (this.codingRepositories.length === 0) void this.loadCodeSettings();
  }

  // ---- coding steps and Commit when it finishes (SM-CG-8.2, SM-CG-8.3) ------------------------------

  /** The workspace's switch per linked repository (`workspaces.code_settings`), by place id. */
  codeSettings = $state.raw<Record<string, boolean>>({});
  /** The linked repositories' names, by place id. */
  repositoryNames = $state.raw<Record<string, string>>({});

  /** The places the workflow's coding steps change, nested steps included. */
  codingPlaces(file: WorkflowFile | null = this.editing ? this.draft : (this.view?.file ?? null)): string[] {
    const found = new Set<string>();
    const walk = (steps: WorkflowFileStep[]): void => {
      for (const step of steps) {
        if (step.kind === 'agent' && step.code_in) found.add(step.code_in);
        else if (step.kind === 'if') for (const path of step.paths) walk(path.steps);
        else if (step.kind === 'for_each' || step.kind === 'repeat_until') walk(step.steps);
      }
    };
    walk(file?.steps ?? []);
    return [...found];
  }

  /** SM-CG-8.2: the switch is allowed only where the workspace's switch is on for every coding step's repository. */
  get commitAllowed(): boolean {
    const places = this.codingPlaces();
    return places.length > 0 && places.every((p) => this.codeSettings[p] === true);
  }

  /** SM-CG-8.3: the branch a workflow that commits uses, `workflow/<name slug>/<YYYY-MM-DD>` (PRJ-WFC-2). */
  branchFor(name: string, today: Date = new Date()): string {
    const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 100) || 'workflow';
    return `workflow/${slug}/${today.toISOString().slice(0, 10)}`;
  }

  // spec: ordin-desktop/components/ScreensModule#SM-CG-8
  async loadCodeSettings(): Promise<void> {
    const workspaceId = this.view?.workflow.workspace_id ?? this.workspaceId;
    if (workspaceId === null || workspaceId === undefined) return;
    const settings = await this.#handle.call('workspaces.code_settings', { workspace_id: workspaceId });
    if (settings.kind === 'ok') this.codeSettings = Object.fromEntries(settings.result.map((s) => [s.place_id, s.workflows_may_commit]));
    const links = await this.#handle.call('workspaces.links', { workspace_id: workspaceId });
    if (links.kind === 'ok') {
      this.repositoryNames = Object.fromEntries(links.result.filter((l) => l.place_id).map((l) => [l.place_id as string, l.display_name]));
      // SM-CG-8.4: the Repository choice lists the active repository links open as projects.
      const repositories = links.result.filter((l) => l.kind === 'git_repository_folder' && l.state === 'active' && l.place_id);
      const open: string[] = [];
      for (const link of repositories) {
        const project = await this.#handle.call('projects.for_place', { place_id: link.place_id as string });
        if (project.kind === 'ok' && project.result) open.push(link.place_id as string);
      }
      this.codingRepositories = open;
    }
  }

  /** SM-CG-8.4: the places a coding step may change: the workspace's repository links open as projects. */
  codingRepositories = $state.raw<string[]>([]);

  /** SM-CG-8.4: the step's **Repository**: a place makes it a coding step there; `null` (None) makes it not one. */
  // spec: ordin-desktop/components/ScreensModule#SM-CG-8
  setStepCodeIn(at: Address | number, placeId: string | null): void {
    this.#edit(at, (step) => {
      if (step.kind !== 'agent') return;
      if (placeId === null) delete step.code_in;
      else step.code_in = placeId;
    });
    if (this.draft !== null && this.draft.commit_when_finishes && !this.commitAllowed) {
      this.draft = { ...this.draft, commit_when_finishes: false };
    }
  }

  /** SM-CG-8.2: the workflow's own switch, saved with the workflow as `commit_when_finishes`. */
  setCommitWhenFinishes(on: boolean): void {
    if (this.draft === null) return;
    this.draft = { ...this.draft, commit_when_finishes: on && this.commitAllowed };
  }

  /** The workspace's other workflows, for **Run another workflow** (SM-WF-7), read once per editing session. */
  otherWorkflows = $state.raw<WorkflowSummary[]>([]);
  /** The block whose **Remove block** is asking on the screen (SM-WF-7). */
  askingRemove = $state.raw<Address | null>(null);
  #othersRead = false;

  async loadOtherWorkflows(): Promise<WorkflowSummary[]> {
    const view = this.view;
    if (view === null) return [];
    if (this.#othersRead) return this.otherWorkflows;
    const all: WorkflowSummary[] = [];
    let cursor: string | null = null;
    do {
      const out: CommandOutcome<ResultOf<'workflows.list'>> = await this.#handle.call('workflows.list', { workspace_id: view.workflow.workspace_id, cursor });
      if (out.kind === 'error') {
        this.error = out.error;
        return this.otherWorkflows;
      }
      all.push(...out.result.items);
      cursor = out.result.next_cursor ?? null;
    } while (cursor !== null);
    this.#othersRead = true;
    this.otherWorkflows = all.filter((w) => w.workflow_id !== this.workflowId && w.state !== 'not_saved_yet');
    return this.otherWorkflows;
  }

  setStepLine(at: Address | number, line: string): void {
    this.#edit(at, (step) => {
      if (step.kind === 'agent') step.line = line;
    });
  }
  setInputLabel(index: number, label: string): void {
    this.#update((file) => {
      const input = file.inputs[index];
      if (input !== undefined) input.label = label;
    });
  }
  removeInput(index: number): void {
    this.#update((file) => void file.inputs.splice(index, 1));
  }
  /** **Remove step** of an agent step; a block asks first (`askRemove`). */
  removeStep(at: Address | number): void {
    const addr = typeof at === 'number' ? [at] : at;
    this.#update((file) => void listAt(file, addr.slice(0, -1))?.splice(addr[addr.length - 1] as number, 1));
  }
  /** **Remove block** asks `workflow-remove-block-question` on the screen before anything changes. */
  askRemove(at: Address): void {
    this.askingRemove = at;
  }
  /** **Remove block** in the question: the block and the steps inside it go. */
  confirmRemove(): void {
    const at = this.askingRemove;
    this.askingRemove = null;
    if (at !== null) this.removeStep(at);
  }
  /** **Keep it** in the question. */
  keepBlock(): void {
    this.askingRemove = null;
  }
  /** **Move up** (`-1`) / **Move down** (`+1`): a step or block swaps with its neighbour in its own list. */
  moveStep(at: Address | number, direction: -1 | 1): void {
    const addr = typeof at === 'number' ? [at] : at;
    const index = addr[addr.length - 1] as number;
    this.#update((file) => {
      const list = listAt(file, addr.slice(0, -1));
      const a = list?.[index];
      const b = list?.[index + direction];
      if (list === null || a === undefined || b === undefined) return;
      list[index] = b;
      list[index + direction] = a;
    });
  }

  /**
   * **Add…** at the end of the list at `list` (SM-WF-7): a new block with empty words, one empty path (two for
   * **If**), the maximum 3 and, for **Run another workflow**, the first other workflow of `workflows.list`.
   * `agent` adds nothing here: the screen puts `workflow-add-agent-ask` into the message box.
   */
  async add(list: Address, choice: Exclude<AddChoice, 'agent'>): Promise<void> {
    let block: WorkflowFileStep;
    if (choice === 'if') {
      block = {
        kind: 'if',
        position: '',
        decided_by: { by: 'ordin', words: '' },
        paths: [
          { name: stripIsolates(t('workflow-path-yes')), steps: [] },
          { name: stripIsolates(t('workflow-path-otherwise')), steps: [] },
        ],
      };
    } else if (choice === 'ask_me') {
      block = { kind: 'if', position: '', decided_by: { by: 'person', words: '' }, paths: [{ name: '', steps: [] }] };
    } else if (choice === 'for_each') {
      block = { kind: 'for_each', position: '', list: this.listChoices(list)[0] ?? { input: '' }, max_items: NEW_BLOCK_MAX, steps: [] };
    } else if (choice === 'repeat_until') {
      block = { kind: 'repeat_until', position: '', decided_by: { by: 'ordin', words: '' }, max_times: NEW_BLOCK_MAX, steps: [] };
    } else {
      const others = await this.loadOtherWorkflows();
      block = { kind: 'run_workflow', position: '', workflow: others[0]?.name ?? '' };
    }
    this.#update((file) => void listAt(file, list)?.push(block));
  }

  /** **Decided by** (SM-WF-7); choosing you turns an **If** into **Ask me**, and the words are kept. */
  setDecidedBy(at: Address, choice: DeciderChoice): void {
    this.#edit(at, (step) => {
      if (step.kind !== 'if' && step.kind !== 'repeat_until') return;
      const was = step.decided_by;
      const words = was.by === 'application' ? '' : was.words;
      if (choice === 'ordin' || choice === 'person') step.decided_by = { by: choice, words };
      // SM-WF-7 (amended): the step already named is kept, else the nearest earlier step.
      else step.decided_by = { by: 'application', check: choice, step: was.by === 'application' ? was.step : (this.earlierSteps(at).at(-1) ?? '') };
    });
  }
  /** The step an application check reads (SM-WF-7, amended). */
  setDeciderStep(at: Address, position: string): void {
    this.#edit(at, (step) => {
      if ((step.kind === 'if' || step.kind === 'repeat_until') && step.decided_by.by === 'application') step.decided_by.step = position;
    });
  }
  /** The positions of the agent steps before the block at `at`, in its own list and the lists that hold it. */
  earlierSteps(at: Address): string[] {
    return this.listChoices(at.slice(0, -1), at[at.length - 1]).flatMap((s) => ('step' in s ? [s.step] : []));
  }
  /** A block's words (1–200 characters; the input bounds them, `workflows.check` refuses an empty one). */
  setWords(at: Address, words: string): void {
    this.#edit(at, (step) => {
      if ((step.kind === 'if' || step.kind === 'repeat_until') && step.decided_by.by !== 'application') step.decided_by.words = words;
    });
  }
  setList(at: Address, list: ListSource): void {
    this.#edit(at, (step) => {
      if (step.kind === 'for_each') step.list = list;
    });
  }
  /** The maximum with − and +, from 1 up to the bound of its kind. */
  setMax(at: Address, max: number): void {
    this.#edit(at, (step) => {
      if (step.kind === 'for_each') step.max_items = Math.min(Math.max(1, max), MAX_ITEMS);
      else if (step.kind === 'repeat_until') step.max_times = Math.min(Math.max(1, max), MAX_TIMES);
    });
  }
  maxOf(step: WorkflowFileStep): number {
    return step.kind === 'for_each' ? MAX_ITEMS : step.kind === 'repeat_until' ? MAX_TIMES : 0;
  }
  setCallee(at: Address, workflow: string): void {
    this.#edit(at, (step) => {
      if (step.kind === 'run_workflow') step.workflow = workflow;
    });
  }
  setPathName(at: Address, path: number, name: string): void {
    this.#edit(at, (step) => {
      const named = step.kind === 'if' ? step.paths[path] : undefined;
      if (named !== undefined) named.name = name;
    });
  }
  /** **Add a choice** on **Ask me**, up to the bound of paths. */
  addChoice(at: Address): void {
    this.#edit(at, (step) => {
      if (step.kind === 'if' && step.decided_by.by === 'person' && step.paths.length < MAX_PATHS) step.paths.push({ name: '', steps: [] });
    });
  }
  canAddChoice(step: WorkflowFileStep): boolean {
    return step.kind === 'if' && step.decided_by.by === 'person' && step.paths.length < MAX_PATHS;
  }

  /**
   * The lists a **For each** at `list` can go through: the inputs whose kind is `list`, then the earlier steps
   * of the same list and of the lists that hold it (SM-WF-7).
   */
  listChoices(list: Address, before?: number): ListSource[] {
    const file = this.draft;
    if (file === null) return [];
    const inputs: ListSource[] = file.inputs.filter((i) => i.kind === 'list').map((i) => ({ input: i.label }));
    const steps: ListSource[] = [];
    for (let depth = 0; depth <= list.length; depth += 2) {
      const holder = listAt(file, list.slice(0, depth));
      const until = depth < list.length ? (list[depth] as number) : (before ?? holder?.length ?? 0);
      for (const step of holder?.slice(0, until) ?? []) if (step.kind === 'agent') steps.push({ step: step.position });
    }
    return [...inputs, ...steps];
  }

  #edit(at: Address | number, change: (step: WorkflowFileStep) => void): void {
    const addr = typeof at === 'number' ? [at] : at;
    this.#update((file) => {
      const step = stepAt(file, addr);
      if (step !== null) change(step);
    });
  }
  #update(change: (file: WorkflowFile) => void): void {
    if (this.draft === null) return;
    const next = cloneFile(this.draft);
    change(next);
    this.draft = next;
  }

  /** The problems that name a step by its position, and the ones that name nothing drawn (`at` unmatched). */
  problemsAt(position: string): CheckProblem[] {
    return this.problems.filter((p) => p.at === position);
  }
  get unplacedProblems(): CheckProblem[] {
    const positions = positionsOf(this.draft?.steps ?? [], new Set());
    return this.problems.filter((p) => !positions.has(p.at));
  }

  /** **Save**: `workflows.check`; any problem is drawn and nothing is saved; else `workflows.save` with the change note. */
  async save(): Promise<boolean> {
    const view = this.view;
    const file = this.draft;
    if (view === null || file === null || this.changeNote.trim() === '') return false;
    const checked = await this.#handle.call('workflows.check', { workspace_id: view.workflow.workspace_id, file });
    if (checked.kind === 'error') {
      this.error = checked.error;
      return false;
    }
    this.error = null;
    this.problems = checked.result.problems;
    this.notices = checked.result.notices;
    if (checked.result.problems.length > 0) return false;
    const out = await this.#handle.call('workflows.save', {
      workflow_id: this.workflowId,
      base_version: view.version ?? null,
      change_note: this.changeNote.trim(),
      file,
    });
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    this.savedAs = out.result.version;
    this.editing = false;
    this.draft = null;
    this.announcer.say(t('workflow-saved-as', { version: out.result.version }));
    await this.load();
    return true;
  }

  cancel(): void {
    if (this.dirty) this.askingDiscard = true;
    else this.#leave();
  }
  discardChanges(): void {
    this.#leave();
  }
  keepChanging(): void {
    this.askingDiscard = false;
  }
  #leave(): void {
    this.editing = false;
    this.draft = null;
    this.askingDiscard = false;
    this.problems = [];
    this.notices = [];
  }
}
