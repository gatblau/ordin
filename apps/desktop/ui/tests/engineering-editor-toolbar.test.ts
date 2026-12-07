// SM-TB-3: the code editor's toolbar; SM-ED-6: a missing language helper said from the editor, for every
// language, with Install or Check again instead of the generic refusal.
import { beforeAll, describe, expect, it } from 'vitest';

import CodeEditor from '../src/lib/views/engineering/CodeEditor.svelte';
import EditorHelperLine from '../src/lib/views/engineering/EditorHelperLine.svelte';
import { EditorHelper } from '../src/lib/views/engineering/editor-helper.svelte';
import { forgetProjects, rememberProject } from '../src/lib/views/engineering/projects';
import { ok, settle } from './support/fake-backend';
import { html, loadWindowCatalogue } from './support/ssr';
import { backendWith, buttons, PROJECT, text } from './fixed-support';

beforeAll(loadWindowCatalogue);

const GENERIC = "The language helper for this language isn't on this computer yet";

const plugin = (over: Record<string, unknown> = {}) => ({
  id: 'p-rust', language: 'rust', enabled: true, default_server: 'rust-analyzer', chosen_server: null, approved_servers: ['rust-analyzer'],
  pinned_version: null, source: 'agent_package', status: 'installed', server_settings: {}, ...over,
});

async function helperWith(missing: string | null, health: Record<string, unknown>, installed: Record<string, unknown> = { language: 'rust', state: 'ready', install_lines: [], version: '1.96.0', answer_ms: 800 }) {
  const b = await backendWith({
    setup: (tr) => {
      tr.on('projects.language_plugins', ok([plugin({ server_missing: missing })]));
      tr.on('projects.ides', ok([]));
      tr.on('projects.check_language_helper', ok(health));
      tr.on('projects.install_language_helper', ok(installed));
    },
  });
  let reopened = 0;
  const helper = new EditorHelper(b.handle, 'stream-1', 'rust', async () => {
    reopened += 1;
  }, 5);
  await helper.afterStartFailure();
  return { ...b, helper, reopened: () => reopened };
}

describe('SM-TB-3 — the code editor toolbar', () => {
  it('Happy path — Save and Discard edits are icon buttons named by their verbs, disabled while the text is unchanged', async () => {
    forgetProjects();
    const { state } = await backendWith({ setup: (tr) => tr.on('projects.ides', ok([])) });
    const out = html(CodeEditor, { backend: state, workspaceId: null, instance: `${PROJECT}:src/edge.rs` });
    expect(out).toContain('role="toolbar"');
    const save = buttons(out).find((b) => b.includes('aria-label="Save"'));
    const discard = buttons(out).find((b) => b.includes('aria-label="Discard my edits"'));
    expect(save).toBeDefined();
    expect(save).toContain('title="Save"');
    expect(save).toContain('disabled');
    expect(discard).toBeDefined();
    expect(discard).toContain('title="Discard my edits"');
    expect(discard).toContain('disabled');
    // The ⋯ menu's button is in the toolbar.
    expect(buttons(out).some((b) => b.includes('aria-haspopup="menu"') && b.includes('More actions for'))).toBe(true);
  });
});

describe('SM-TB-5 — the code editor toolbar after the smoke test', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-TB-5
  it('Happy path — Show in Code is a toolbar button; with several IDEs no IDE button is drawn beside the ⋯ menu', async () => {
    forgetProjects();
    const { state } = await backendWith({
      setup: (tr) => tr.on('projects.ides', ok([{ id: 'idea', name: 'IntelliJ IDEA', enabled: true }, { id: 'code', name: 'VS Code', enabled: true }])),
    });
    rememberProject(state.handle.id, { id: PROJECT, place_id: 'place-1', display_name: 'ordin' } as never);
    const out = html(CodeEditor, { backend: state, workspaceId: null, instance: `${PROJECT}:src/edge.rs` });
    const show = buttons(out).find((b) => b.includes('aria-label="Show in Code"'));
    expect(show).toBeDefined();
    expect(show).toContain('title="Show in Code"');
    expect(buttons(out).some((b) => b.includes('aria-label="Open in an IDE"') || b.includes('Open in IntelliJ IDEA'))).toBe(false);
  });
});

describe('SM-ED-6 — a missing helper from the editor', () => {
  it('Error path — rust-analyzer missing: the Rust sentence with Install, never the generic one; ready after Install opens the session again', async () => {
    const { helper, transport, reopened } = await helperWith('setup-language-server-missing-rust', { language: 'rust', state: 'not_installed', install_lines: [] });
    expect(transport.sentOf('projects.check_language_helper').map((s) => s.input)).toEqual([{ language: 'rust' }]);
    const out = text(html(EditorHelperLine, { helper }));
    expect(out).toContain('The Rust language helper (rust-analyzer) isn');
    expect(out).toContain('Install');
    expect(out).not.toContain(GENERIC);
    await helper.install();
    expect(transport.sentOf('projects.install_language_helper').map((s) => s.input)).toEqual([{ language: 'rust' }]);
    expect(helper.readyAfterAction).toBe(true);
    expect(reopened()).toBe(0);
  });

  it('Error path — the project pins a Rust without rust-analyzer: its own sentence with Check again, which checks then reopens', async () => {
    const { helper, transport, reopened } = await helperWith('setup-language-server-missing-rust-toolchain', { language: 'rust', state: 'ready', install_lines: [], version: '1.96.0', answer_ms: 500 });
    // Settings' check runs outside the project and would read ready, so none is sent until the person asks.
    expect(transport.sentOf('projects.check_language_helper')).toHaveLength(0);
    const out = text(html(EditorHelperLine, { helper }));
    expect(out).toContain("rust-analyzer isn't installed for this project's Rust version.");
    expect(out).toContain('rustup component add rust-analyzer');
    expect(out).toContain('Check again');
    expect(out).not.toContain('Install');
    expect(out).not.toContain('Ready');
    expect(out).not.toContain(GENERIC);
    await helper.checkAgain();
    await settle();
    expect(transport.sentOf('projects.check_language_helper')).toHaveLength(1);
    expect(reopened()).toBe(1);
  });

  it('Error path — TypeScript itself missing for the project: its sentence with Check again', async () => {
    const b = await backendWith({
      setup: (tr) => {
        tr.on('projects.language_plugins', ok([plugin({ id: 'p-ts', language: 'typescript', default_server: 'typescript-language-server', approved_servers: ['typescript-language-server'], server_missing: 'setup-language-server-typescript-missing' })]));
      },
    });
    const helper = new EditorHelper(b.handle, 'stream-2', 'typescript', async () => undefined, 5);
    await helper.afterStartFailure();
    const out = text(html(EditorHelperLine, { helper }));
    expect(out).toContain("TypeScript itself isn't");
    expect(out).toContain('Check again');
    expect(out).not.toContain(GENERIC);
  });

  it('runs once per session', async () => {
    const { helper, transport } = await helperWith('setup-language-server-missing-rust', { language: 'rust', state: 'not_installed', install_lines: [] });
    await helper.afterStartFailure();
    expect(transport.sentOf('projects.language_plugins')).toHaveLength(1);
  });
});
