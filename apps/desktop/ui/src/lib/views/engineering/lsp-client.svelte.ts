// The code editor's language helper (SM-ED-1 to SM-ED-5): the document's opening, edits, saving and
// closing go to the helper through `projects.lsp_send`; completion answers and problems come back on
// the editor session's stream (`StreamMessage` of kind `lsp`, the helper's own JSON-RPC message).
//
// spec: ordin-desktop/components/ScreensModule#SM-ED-1
import type { StreamMessage } from '../../backend/backend';
import type { ServiceError } from '../../service-api/types.gen';
import type { Handle } from '../fixed/util';
import type { StreamSource } from './terminal-controller.svelte';

/** At most one `didChange` per this many milliseconds (SM-ED-2). */
export const CHANGE_EVERY_MS = 300;
/** A completion with no answer by then gives no items (SM-ED-3). */
export const COMPLETION_WAIT_MS = 5000;

export interface HelperItem {
  label: string;
  kind: number | null;
  insertText: string;
}

export interface HelperProblem {
  /** 1 error, 2 warning, 3 information, 4 hint (LSP `DiagnosticSeverity`). */
  severity: number;
  message: string;
  startLine: number;
  startCharacter: number;
  endLine: number;
  endCharacter: number;
}

/**
 * Two URIs name the same document when they are equal after percent-decoding, with a drive letter
 * compared without case: `file:///c%3A/x/a.go` is `file:///C:/x/a.go` (plan 29 FU-007).
 */
// spec: ordin-desktop/components/ScreensModule#SM-ED-4
export function sameDocument(a: string, b: string): boolean {
  return documentKey(a) === documentKey(b);
}

function documentKey(uri: string): string {
  if (!uri.startsWith('file://')) return uri;
  let path = uri.slice('file://'.length);
  try {
    path = decodeURIComponent(path);
  } catch {
    // A malformed escape keeps the text as written.
  }
  return path.replace(/^\/([A-Za-z]):/, (_, drive: string) => `/${drive.toLowerCase()}:`);
}

function itemsOf(result: unknown): HelperItem[] {
  const list = Array.isArray(result) ? result : (result as { items?: unknown } | null)?.items;
  if (!Array.isArray(list)) return [];
  return list.flatMap((raw) => {
    const item = raw as { label?: unknown; kind?: unknown; insertText?: unknown; textEdit?: { newText?: unknown } };
    if (typeof item.label !== 'string') return [];
    const insert = typeof item.insertText === 'string' ? item.insertText : typeof item.textEdit?.newText === 'string' ? item.textEdit.newText : item.label;
    return [{ label: item.label, kind: typeof item.kind === 'number' ? item.kind : null, insertText: insert }];
  });
}

function problemsOf(diagnostics: unknown): HelperProblem[] {
  if (!Array.isArray(diagnostics)) return [];
  return diagnostics.flatMap((raw) => {
    const d = raw as { severity?: unknown; message?: unknown; range?: { start?: { line?: unknown; character?: unknown }; end?: { line?: unknown; character?: unknown } } };
    const start = d.range?.start;
    const end = d.range?.end;
    if (typeof d.message !== 'string' || typeof start?.line !== 'number' || typeof end?.line !== 'number') return [];
    return [
      {
        severity: typeof d.severity === 'number' ? d.severity : 1,
        message: d.message,
        startLine: start.line,
        startCharacter: typeof start.character === 'number' ? start.character : 0,
        endLine: end.line,
        endCharacter: typeof end.character === 'number' ? end.character : 0,
      },
    ];
  });
}

export interface LspSession {
  stream: string;
  documentUri: string;
  language: string;
}

export class LspClient {
  /** The last refusal of `projects.lsp_send`, drawn once under the server line (SM-ED-5). */
  error = $state.raw<ServiceError | null>(null);
  readonly #handle: Handle;
  readonly #session: LspSession;
  readonly #onProblems: (problems: HelperProblem[]) => void;
  #unsubscribe: (() => void) | null = null;
  #version = 1;
  #nextId = 1;
  #pending = new Map<number, (items: HelperItem[]) => void>();
  #changeTimer: ReturnType<typeof setTimeout> | null = null;
  #lastChange = 0;
  #changeText: string | null = null;
  #closed = false;

  constructor(handle: Handle, streams: StreamSource, session: LspSession, onProblems: (problems: HelperProblem[]) => void) {
    this.#handle = handle;
    this.#session = session;
    this.#onProblems = onProblems;
    this.#unsubscribe = streams.subscribe(session.stream, (m) => this.#hear(m));
  }

  #hear(m: StreamMessage): void {
    if (m.kind !== 'lsp' || typeof m.payload !== 'object' || m.payload === null) return;
    const message = m.payload as { id?: unknown; method?: unknown; result?: unknown; params?: { uri?: unknown; diagnostics?: unknown } };
    if (typeof message.id === 'number' && this.#pending.has(message.id) && message.method === undefined) {
      const answer = this.#pending.get(message.id);
      this.#pending.delete(message.id);
      answer?.(itemsOf(message.result));
      return;
    }
    if (message.method === 'textDocument/publishDiagnostics' && typeof message.params?.uri === 'string' && sameDocument(message.params.uri, this.#session.documentUri)) {
      this.#onProblems(problemsOf(message.params.diagnostics));
    }
  }

  async #send(message: Record<string, unknown>): Promise<boolean> {
    if (this.#closed) return false;
    const out = await this.#handle.call('projects.lsp_send', { session: this.#session.stream, message: { jsonrpc: '2.0', ...message } });
    if (out.kind === 'error') {
      this.error = out.error;
      return false;
    }
    this.error = null;
    return true;
  }

  #document(): { uri: string } {
    return { uri: this.#session.documentUri };
  }

  /** SM-ED-1: the document as it is shown, version 1. */
  open(text: string): Promise<boolean> {
    return this.#send({ method: 'textDocument/didOpen', params: { textDocument: { ...this.#document(), languageId: this.#session.language, version: 1, text } } });
  }

  /** SM-ED-2: the whole text, at most once per `CHANGE_EVERY_MS`; the last text waiting is sent. */
  // spec: ordin-desktop/components/ScreensModule#SM-ED-2
  change(text: string): void {
    this.#changeText = text;
    if (this.#changeTimer !== null) return;
    const wait = Math.max(0, this.#lastChange + CHANGE_EVERY_MS - Date.now());
    this.#changeTimer = setTimeout(() => void this.#flushChange(), wait);
  }

  async #flushChange(): Promise<void> {
    this.#changeTimer = null;
    const text = this.#changeText;
    this.#changeText = null;
    if (text === null) return;
    this.#lastChange = Date.now();
    this.#version += 1;
    await this.#send({ method: 'textDocument/didChange', params: { textDocument: { ...this.#document(), version: this.#version }, contentChanges: [{ text }] } });
  }

  async saved(): Promise<void> {
    if (this.#changeTimer !== null) {
      clearTimeout(this.#changeTimer);
      await this.#flushChange();
    }
    await this.#send({ method: 'textDocument/didSave', params: { textDocument: this.#document() } });
  }

  /** SM-ED-3: the helper's items at a position; none when no answer comes within `COMPLETION_WAIT_MS`. */
  // spec: ordin-desktop/components/ScreensModule#SM-ED-3
  async complete(line: number, character: number): Promise<HelperItem[]> {
    const id = this.#nextId++;
    const answer = new Promise<HelperItem[]>((resolve) => {
      this.#pending.set(id, resolve);
      setTimeout(() => {
        if (this.#pending.delete(id)) resolve([]);
      }, COMPLETION_WAIT_MS);
    });
    const sent = await this.#send({ id, method: 'textDocument/completion', params: { textDocument: this.#document(), position: { line, character } } });
    if (!sent) {
      this.#pending.delete(id);
      return [];
    }
    return answer;
  }

  /** SM-ED-2: `didClose` before the session closes; nothing is sent afterwards. */
  async close(): Promise<void> {
    if (this.#changeTimer !== null) {
      clearTimeout(this.#changeTimer);
      this.#changeTimer = null;
    }
    await this.#send({ method: 'textDocument/didClose', params: { textDocument: this.#document() } });
    this.#closed = true;
    this.#unsubscribe?.();
    this.#unsubscribe = null;
    for (const resolve of this.#pending.values()) resolve([]);
    this.#pending.clear();
  }
}
