// The code editor's language helper (ScreensModule.md SM-ED-1 to SM-ED-5).
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { LspClient, sameDocument, CHANGE_EVERY_MS, COMPLETION_WAIT_MS, type HelperProblem } from '../src/lib/views/engineering/lsp-client.svelte';
import { StreamHub } from '../src/lib/shell/context';
import { err, ok, type FakeTransport } from './support/fake-backend';
import { backendWith } from './fixed-support';
import { uid } from './support/ids';

const DOC = 'file:///C:/r/main.go';

async function client(setup?: (t: FakeTransport) => void) {
  const { handle, transport } = await backendWith({
    setup: (t) => {
      t.on('projects.lsp_send', ok({}));
      setup?.(t);
    },
  });
  const hub = new StreamHub();
  const problems: HelperProblem[][] = [];
  const c = new LspClient(handle, hub, { stream: uid('ed-1'), documentUri: DOC, language: 'go' }, (p) => problems.push(p));
  const sent = () => transport.sentOf('projects.lsp_send').map((s) => (s.input as { message: { method?: string } }).message);
  return { c, hub, transport, problems, sent };
}

describe('SM-ED — the editor and its language helper', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-ED-4
  it('two URIs name the same document after percent-decoding, the drive letter without case', () => {
    expect(sameDocument('file:///c%3A/r/main.go', DOC)).toBe(true);
    expect(sameDocument('file:///C%3A/r/main.go', 'file:///c:/r/main.go')).toBe(true);
    expect(sameDocument('file:///home/a/x.go', 'file:///home/a/x.go')).toBe(true);
    expect(sameDocument('file:///C:/r/other.go', DOC)).toBe(false);
    expect(sameDocument('file:///home/A/x.go', 'file:///home/a/x.go')).toBe(false);
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ED-1
  it('Happy path — opening sends didOpen with the session document, the language id, version 1 and the text', async () => {
    const { c, transport } = await client();
    expect(await c.open('package main\n')).toBe(true);
    expect(transport.sentOf('projects.lsp_send')[0]?.input).toEqual({
      session: uid('ed-1'),
      message: { jsonrpc: '2.0', method: 'textDocument/didOpen', params: { textDocument: { uri: DOC, languageId: 'go', version: 1, text: 'package main\n' } } },
    });
  });

  it('Happy path — a Go file gets problems from its helper on Windows (SM-ED-1, SM-ED-4)', async () => {
    const { c, hub, problems } = await client();
    await c.open('x');
    const diag = { range: { start: { line: 2, character: 1 }, end: { line: 2, character: 5 } }, severity: 1, message: 'undefined: y' };
    hub.dispatch({ stream: uid('ed-1'), kind: 'lsp', payload: { jsonrpc: '2.0', method: 'textDocument/publishDiagnostics', params: { uri: 'file:///c%3A/r/main.go', diagnostics: [diag] } } });
    hub.dispatch({ stream: uid('ed-1'), kind: 'lsp', payload: { jsonrpc: '2.0', method: 'textDocument/publishDiagnostics', params: { uri: 'file:///c%3A/r/other.go', diagnostics: [diag] } } });
    expect(problems).toEqual([[{ severity: 1, message: 'undefined: y', startLine: 2, startCharacter: 1, endLine: 2, endCharacter: 5 }]]);
  });

  describe('timed', () => {
    beforeEach(() => vi.useFakeTimers());
    afterEach(() => vi.useRealTimers());

    // spec: ordin-desktop/components/ScreensModule#SM-ED-2
    it('edits send the whole text at most once per 300 ms; saving and closing are sent, closing last', async () => {
      const { c, sent } = await client();
      await c.open('a');
      c.change('ab');
      c.change('abc');
      await vi.advanceTimersByTimeAsync(0);
      c.change('abcd');
      await vi.advanceTimersByTimeAsync(CHANGE_EVERY_MS - 1);
      const changes = () => sent().filter((m) => m.method === 'textDocument/didChange') as Array<{ params: { textDocument: { version: number }; contentChanges: Array<{ text: string }> } }>;
      expect(changes().map((m) => m.params.contentChanges[0]?.text)).toEqual(['abc']);
      await vi.advanceTimersByTimeAsync(1);
      expect(changes().map((m) => [m.params.contentChanges[0]?.text, m.params.textDocument.version])).toEqual([
        ['abc', 2],
        ['abcd', 3],
      ]);
      await c.saved();
      await c.close();
      expect(sent().map((m) => m.method).slice(-2)).toEqual(['textDocument/didSave', 'textDocument/didClose']);
      c.change('late');
      await vi.advanceTimersByTimeAsync(CHANGE_EVERY_MS);
      expect(sent().map((m) => m.method).at(-1)).toBe('textDocument/didClose');
    });

    // spec: ordin-desktop/components/ScreensModule#SM-ED-3
    it('Happy path — completion items come from the helper; no answer within 5 s gives none', async () => {
      const { c, hub, transport } = await client();
      const asked = c.complete(3, 7);
      await vi.advanceTimersByTimeAsync(0);
      const message = (transport.sentOf('projects.lsp_send')[0]?.input as { message: { id: number; method: string; params: unknown } }).message;
      expect(message.method).toBe('textDocument/completion');
      expect(message.params).toEqual({ textDocument: { uri: DOC }, position: { line: 3, character: 7 } });
      hub.dispatch({ stream: uid('ed-1'), kind: 'lsp', payload: { jsonrpc: '2.0', id: message.id, result: { isIncomplete: false, items: [{ label: 'Println', kind: 3, insertText: 'Println' }, { label: 'Printf', kind: 3 }] } } });
      expect(await asked).toEqual([
        { label: 'Println', kind: 3, insertText: 'Println' },
        { label: 'Printf', kind: 3, insertText: 'Printf' },
      ]);
      const silent = c.complete(0, 0);
      await vi.advanceTimersByTimeAsync(COMPLETION_WAIT_MS);
      expect(await silent).toEqual([]);
    });
  });

  // spec: ordin-desktop/components/ScreensModule#SM-ED-5
  it('Error path — a refusal is kept once and clears on the next successful send', async () => {
    const { c, transport } = await client((t) => t.on('projects.lsp_send', err('PROJ_LSP_METHOD_NOT_ALLOWED', 'The editor cannot send that.')));
    expect(await c.open('x')).toBe(false);
    expect(c.error?.code).toBe('PROJ_LSP_METHOD_NOT_ALLOWED');
    transport.on('projects.lsp_send', ok({}));
    await c.saved();
    expect(c.error).toBeNull();
  });
});
