// SM-MRC-1 (amended February 2026; user decision): the Memory row of a workspace has a ⋯ menu (and a
// right-click menu) holding Clear memory…, which opens the Forget everything dialog for that workspace.
import { beforeAll, describe, expect, it } from 'vitest';

import MemoryTreeRow from '../src/lib/shell/MemoryTreeRow.svelte';
import { backendWith, text, WS } from './fixed-support';
import { R1_GROUPS } from './support/fake-backend';
import { html, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

describe('the Memory row (SM-MRC-1)', () => {
  it('Happy path — a local backend offers Clear memory… in the row menu', async () => {
    const { state } = await backendWith({ groups: R1_GROUPS });
    const closed = html(MemoryTreeRow, { backend: state, workspaceId: WS });
    expect(text(closed)).toContain('Memory');
    expect(closed).toContain('aria-haspopup="menu"');
    expect(text(closed)).not.toContain('Clear memory…');
    const open = html(MemoryTreeRow, { backend: state, workspaceId: WS, initialMenu: true });
    expect(open).toContain('role="menu"');
    expect(text(open)).toContain('Clear memory…');
  });

  it('Edge case — a server backend offers no menu, as the Memory screen offers no Forget everything there', async () => {
    const { state } = await backendWith({ groups: R1_GROUPS, kind: 'server' });
    const row = html(MemoryTreeRow, { backend: state, workspaceId: WS, initialMenu: true });
    expect(row).not.toContain('aria-haspopup="menu"');
    expect(text(row)).not.toContain('Clear memory…');
  });

  it('Edge case — a backend that does not answer memory.forget_everything offers no menu', async () => {
    const { state } = await backendWith({ groups: R1_GROUPS.filter((g) => g !== 'memory') });
    const row = html(MemoryTreeRow, { backend: state, workspaceId: WS, initialMenu: true });
    expect(text(row)).not.toContain('Clear memory…');
  });
});
