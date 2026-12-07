// View preferences remembered on this computer only (Data Model): localStorage keys prefixed
// `ordin.view.`. A value that fails to parse is replaced by its default and `UI_STORAGE_UNAVAILABLE`
// is recorded once. Nothing else is stored: no block content, card, message text or path.
//
// spec: ordin-desktop/components/ScreensModule#UI_STORAGE_UNAVAILABLE
import type { DiagnosticSink } from '../backend/backend';

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export const KEYS = {
  rail: 'ordin.view.panel.rail',
  conversation: 'ordin.view.panel.conversation',
  tabs: 'ordin.view.tabs',
  expanded: 'ordin.view.tree.expanded',
  /** What the Facts list groups by, per workspace (ScreensModule.md SM-SF-27). */
  memoryGroupBy: 'ordin.view.memory.group_by',
  /** Which side panes are collapsed to a strip (amended January 2026; user decision; Approved by the user January 2026). */
  collapsed: 'ordin.view.panel.collapsed',
  /** Settings › Memory "How memory is shown" (SM-NS-1.9; amended January 2026; user decision; Approved by the user January 2026). */
  memoryShown: 'ordin.view.memory.shown',
  /** The agent-work layout and the panes' collapsed state to restore when it is left (amended January 2026; user decision; Approved by the user January 2026). */
  agentWork: 'ordin.view.panel.agent_work',
  /** The agent layout's two splits, the conversation's share in percent (ScreensModule.md SM-WL-2). */
  agentWorkSplit: 'ordin.view.panel.agent_work_split',
  /** Focus on this screen and the panes' collapsed state to restore when it is left (ScreensModule.md SM-WL-4). */
  focus: 'ordin.view.panel.focus',
  /** The workspaces whose Knowledge row is unfolded, as `<backend id>:<workspace id>` (ScreensModule.md SM-KT-1). */
  knowledgeUnfolded: 'ordin.view.tree.knowledge_unfolded',
  /** The workspaces whose Workflows row is unfolded, as `<backend id>:<workspace id>` (ScreensModule.md SM-WF-1). */
  workflowsUnfolded: 'ordin.view.tree.workflows_unfolded',
  /** The window's text size, as a percentage of the default (ScreensModule.md SM-TS-3). */
  textSize: 'ordin.view.text_size',
  /** The Commit pane's height in the side rail, in pixels, per workspace (ScreensModule.md SM-CP-1). */
  commitPaneHeight: 'ordin.view.commit_pane_height',
} as const;

/** The Commit pane's height in the side rail, in pixels (SM-CP-1). */
export const COMMIT_PANE = { min: 160, max: 900, default: 320 } as const;

/** The conversation's share of the width left in the agent layout, in percent (SM-WL-2). */
export const AGENT_SPLIT = { min: 30, max: 75 } as const;
export interface AgentSplit {
  talking: number;
  reviewing: number;
}
export const AGENT_SPLIT_DEFAULT: AgentSplit = { talking: 60, reviewing: 40 };
const clampShare = (v: unknown, fallback: number): number =>
  typeof v === 'number' && Number.isFinite(v) ? Math.min(AGENT_SPLIT.max, Math.max(AGENT_SPLIT.min, Math.round(v))) : fallback;

/** The steps of the window's text size, in percent (ScreensModule.md SM-TS-2). */
export const TEXT_SIZES = [90, 100, 110, 120, 130, 150] as const;
export type TextSizePercent = (typeof TEXT_SIZES)[number];
export const TEXT_SIZE_DEFAULT: TextSizePercent = 100;
const isTextSize = (v: unknown): v is TextSizePercent => (TEXT_SIZES as readonly unknown[]).includes(v);

/** The choices of "Facts shown before Show more" (SM-NS-1.9). */
export const MEMORY_PAGE_SIZES = [10, 25, 50, 100] as const;
export type MemoryPageSize = (typeof MEMORY_PAGE_SIZES)[number];

/**
 * Settings › Memory "How memory is shown" (SM-NS-1.9): what the Facts list groups by when a workspace has
 * no choice of its own, how many facts a group shows before **Show more**, and whether a fact's details
 * start open. The defaults are today's: by thing, 50, closed.
 */
export interface MemoryShown {
  groupBy: string;
  pageSize: MemoryPageSize;
  detailsOpen: boolean;
}
export const MEMORY_SHOWN_DEFAULT: MemoryShown = { groupBy: 'thing', pageSize: 50, detailsOpen: false };

/** The side panes that collapse: the side tree (`rail`) and the conversation beside the screen area. */
export interface Collapsed {
  rail: boolean;
  conversation: boolean;
}

/** Default widths are the prototype's (290 and 420; ScreensModule amendment January 2026, item 3). */
export const RAIL = { min: 200, max: 480, default: 290 } as const;
export const CONVERSATION = { min: 280, max: 640, default: 420 } as const;
export const MAX_TABS = 6;

function isRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}
function isStringList(v: unknown): v is string[] {
  return Array.isArray(v) && v.every((s) => typeof s === 'string');
}

export class ViewPrefs {
  #storage: StorageLike | null;
  #diagnostics: DiagnosticSink | undefined;
  #reported = false;

  constructor(storage: StorageLike | null | undefined, diagnostics?: DiagnosticSink) {
    this.#storage = storage ?? null;
    this.#diagnostics = diagnostics;
  }

  #unavailable(): void {
    if (this.#reported) return;
    this.#reported = true;
    this.#diagnostics?.record('UI_STORAGE_UNAVAILABLE');
  }

  #read<T>(key: string, fallback: T, valid: (v: unknown) => v is T): T {
    try {
      if (this.#storage === null) throw new Error('no storage');
      const raw = this.#storage.getItem(key);
      if (raw === null) return fallback;
      const parsed: unknown = JSON.parse(raw);
      if (valid(parsed)) return parsed;
      throw new Error('unparsable');
    } catch {
      this.#unavailable();
      return fallback;
    }
  }

  #write(key: string, value: unknown): void {
    try {
      if (this.#storage === null) throw new Error('no storage');
      this.#storage.setItem(key, JSON.stringify(value));
    } catch {
      this.#unavailable();
    }
  }

  #width(key: string, range: { min: number; max: number; default: number }): number {
    const v = this.#read<number>(key, range.default, (x): x is number => typeof x === 'number' && Number.isFinite(x));
    return Math.min(range.max, Math.max(range.min, Math.round(v)));
  }

  railWidth(): number {
    return this.#width(KEYS.rail, RAIL);
  }
  setRailWidth(px: number): number {
    const v = Math.min(RAIL.max, Math.max(RAIL.min, Math.round(px)));
    this.#write(KEYS.rail, v);
    return v;
  }
  collapsed(): Collapsed {
    const v = this.#read<Record<string, unknown>>(KEYS.collapsed, {}, isRecord);
    return { rail: v.rail === true, conversation: v.conversation === true };
  }
  setCollapsed(value: Collapsed): void {
    this.#write(KEYS.collapsed, { rail: value.rail, conversation: value.conversation });
  }
  /** The agent-work layout: `null` when it is off, else the collapsed state to restore when it is left. */
  agentWork(): { restore: Collapsed } | null {
    const v = this.#read<Record<string, unknown>>(KEYS.agentWork, {}, isRecord);
    if (v.on !== true || !isRecord(v.restore)) return null;
    return { restore: { rail: v.restore.rail === true, conversation: v.restore.conversation === true } };
  }
  setAgentWork(value: { restore: Collapsed } | null): void {
    this.#write(KEYS.agentWork, value === null ? { on: false } : { on: true, restore: { rail: value.restore.rail, conversation: value.restore.conversation } });
  }
  /** Focus on this screen (SM-WL-4): `null` when it is off, else the collapsed state to restore when it is left. */
  // spec: ordin-desktop/components/ScreensModule#SM-WL-4
  focus(): { restore: Collapsed } | null {
    const v = this.#read<Record<string, unknown>>(KEYS.focus, {}, isRecord);
    if (v.on !== true || !isRecord(v.restore)) return null;
    return { restore: { rail: v.restore.rail === true, conversation: v.restore.conversation === true } };
  }
  setFocus(value: { restore: Collapsed } | null): void {
    this.#write(KEYS.focus, value === null ? { on: false } : { on: true, restore: { rail: value.restore.rail, conversation: value.restore.conversation } });
  }
  /** The agent layout's splits (SM-WL-2), each kept within 30–75. */
  // spec: ordin-desktop/components/ScreensModule#SM-WL-2
  agentWorkSplit(): AgentSplit {
    const v = this.#read<Record<string, unknown>>(KEYS.agentWorkSplit, {}, isRecord);
    return { talking: clampShare(v.talking, AGENT_SPLIT_DEFAULT.talking), reviewing: clampShare(v.reviewing, AGENT_SPLIT_DEFAULT.reviewing) };
  }
  setAgentWorkSplit(value: AgentSplit): AgentSplit {
    const kept = { talking: clampShare(value.talking, AGENT_SPLIT_DEFAULT.talking), reviewing: clampShare(value.reviewing, AGENT_SPLIT_DEFAULT.reviewing) };
    this.#write(KEYS.agentWorkSplit, kept);
    return kept;
  }
  conversationWidth(): number {
    return this.#width(KEYS.conversation, CONVERSATION);
  }
  setConversationWidth(px: number): number {
    const v = Math.min(CONVERSATION.max, Math.max(CONVERSATION.min, Math.round(px)));
    this.#write(KEYS.conversation, v);
    return v;
  }

  #lists(key: string): Record<string, string[]> {
    const raw = this.#read<Record<string, unknown>>(key, {}, isRecord);
    const out: Record<string, string[]> = {};
    for (const [k, v] of Object.entries(raw)) if (isStringList(v)) out[k] = v;
    return out;
  }

  /** The screen keys open in `<backend id>:<workspace id>`, at most 6. */
  tabs(scope: string): string[] {
    return (this.#lists(KEYS.tabs)[scope] ?? []).slice(0, MAX_TABS);
  }
  setTabs(scope: string, screenKeys: string[]): void {
    const all = this.#lists(KEYS.tabs);
    all[scope] = screenKeys.slice(0, MAX_TABS);
    this.#write(KEYS.tabs, all);
  }

  /** SM-SF-27: what the Facts list of `workspaceId` groups by; `fallback` when nothing valid is stored. */
  memoryGroupBy<T extends string>(workspaceId: string, valid: (v: unknown) => v is T, fallback: T): T {
    const all = this.#read<Record<string, unknown>>(KEYS.memoryGroupBy, {}, isRecord);
    const one = all[workspaceId];
    return valid(one) ? one : fallback;
  }
  setMemoryGroupBy(workspaceId: string, groupBy: string): void {
    const all = this.#read<Record<string, unknown>>(KEYS.memoryGroupBy, {}, isRecord);
    all[workspaceId] = groupBy;
    this.#write(KEYS.memoryGroupBy, all);
  }

  /** SM-NS-1.9: Settings › Memory "How memory is shown"; each field falls back to its default on its own. */
  memoryShown(validGroupBy: (v: unknown) => boolean = (v) => typeof v === 'string'): MemoryShown {
    const v = this.#read<Record<string, unknown>>(KEYS.memoryShown, {}, isRecord);
    return {
      groupBy: typeof v.groupBy === 'string' && validGroupBy(v.groupBy) ? v.groupBy : MEMORY_SHOWN_DEFAULT.groupBy,
      pageSize: (MEMORY_PAGE_SIZES as readonly unknown[]).includes(v.pageSize) ? (v.pageSize as MemoryPageSize) : MEMORY_SHOWN_DEFAULT.pageSize,
      detailsOpen: typeof v.detailsOpen === 'boolean' ? v.detailsOpen : MEMORY_SHOWN_DEFAULT.detailsOpen,
    };
  }
  setMemoryShown(value: MemoryShown): void {
    this.#write(KEYS.memoryShown, { groupBy: value.groupBy, pageSize: value.pageSize, detailsOpen: value.detailsOpen });
  }

  /** Expanded tree node keys; `fallback` (the open workspace) when nothing is stored. */
  expanded(fallback: string[] = []): string[] {
    return this.#read<string[]>(KEYS.expanded, fallback, isStringList);
  }
  setExpanded(nodeKeys: string[]): void {
    this.#write(KEYS.expanded, nodeKeys);
  }

  /** The Knowledge rows unfolded in the tree (SM-KT-1), kept apart from `expanded`, which holds workspaces only. */
  knowledgeUnfolded(): string[] {
    return this.#read<string[]>(KEYS.knowledgeUnfolded, [], isStringList);
  }
  setKnowledgeUnfolded(nodeKeys: string[]): void {
    this.#write(KEYS.knowledgeUnfolded, nodeKeys);
  }

  /** The Workflows rows unfolded in the tree (SM-WF-1), kept as the Knowledge rows are. */
  workflowsUnfolded(): string[] {
    return this.#read<string[]>(KEYS.workflowsUnfolded, [], isStringList);
  }
  setWorkflowsUnfolded(nodeKeys: string[]): void {
    this.#write(KEYS.workflowsUnfolded, nodeKeys);
  }

  /** SM-CP-1: the Commit pane's height in the rail for `workspaceId`, kept within its range. */
  // spec: ordin-desktop/components/ScreensModule#SM-CP-1
  commitPaneHeight(workspaceId: string): number {
    const v = this.#read<Record<string, unknown>>(KEYS.commitPaneHeight, {}, isRecord)[workspaceId];
    const px = typeof v === 'number' && Number.isFinite(v) ? v : COMMIT_PANE.default;
    return Math.min(COMMIT_PANE.max, Math.max(COMMIT_PANE.min, Math.round(px)));
  }
  setCommitPaneHeight(workspaceId: string, px: number): number {
    const v = Math.min(COMMIT_PANE.max, Math.max(COMMIT_PANE.min, Math.round(px)));
    const all = this.#read<Record<string, unknown>>(KEYS.commitPaneHeight, {}, isRecord);
    all[workspaceId] = v;
    this.#write(KEYS.commitPaneHeight, all);
    return v;
  }

  /** The window's text size (SM-TS-3); a value that is not one of the steps reads as the default. */
  // spec: ordin-desktop/components/ScreensModule#SM-TS-3
  // spec: ordin-desktop/components/ScreensModule#SM-TS-3
  textSize(): TextSizePercent {
    // 115 was a step until 2026-12-06; it reads as 120, the nearest step above, so the text does not shrink.
    const v = this.#read<TextSizePercent | 115>(KEYS.textSize, TEXT_SIZE_DEFAULT, (x): x is TextSizePercent | 115 => x === 115 || isTextSize(x));
    return v === 115 ? 120 : v;
  }
  setTextSize(percent: TextSizePercent): void {
    this.#write(KEYS.textSize, percent);
  }
}

/** The WebView's localStorage when it is there and usable; `null` otherwise. */
export function browserStorage(): StorageLike | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}
