// The source scan: what the module must never contain, and the one file allowed to reach the Bridge.
// It reads every file under src/ at test time, so another worker's files are covered with no change here.
import { readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

const files = import.meta.glob(['../src/**/*.ts', '../src/**/*.svelte'], { query: '?raw', import: 'default', eager: true }) as Record<string, string>;
const sources = Object.entries(files)
  .map(([path, content]) => ({ path: path.replace('../src/', 'src/'), content }))
  .filter((f) => !f.path.endsWith('.gen.ts'));

const offenders = (pattern: RegExp, except: (path: string) => boolean = () => false): string[] =>
  sources.filter((f) => !except(f.path) && pattern.test(f.content)).map((f) => f.path);

describe('source scan', () => {
  it('finds the module sources', () => {
    expect(sources.length).toBeGreaterThan(20);
    expect(sources.some((f) => f.path === 'src/lib/backend/tauri.ts')).toBe(true);
  });

  it('a go button sets its own background, so a default go button is never accent text on the primary fill', () => {
    const css = readFileSync(new URL('../src/styles/tokens.css', import.meta.url), 'utf8');
    const rule = /button\.go\s*\{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(rule).toMatch(/background:\s*var\(--color-surface\)/);
  });

  it('no markup from data: {@html, innerHTML and the other ways to build elements from text', () => {
    for (const pattern of [/\{@html/, /\binnerHTML\b/, /\bouterHTML\b/, /\binsertAdjacentHTML\b/, /document\.write\b/, /\bcreateContextualFragment\b/]) {
      expect(offenders(pattern), String(pattern)).toEqual([]);
    }
    // The one parser: a brand pack's icon set, read into a detached document and copied element by element
    // through an allowlist with createElementNS (cross-cutting/VisualDesign.md, Internal Logic step 8).
    expect(offenders(/\bDOMParser\b/, (p) => p === 'src/lib/icons/sprite.ts')).toEqual([]);
  });

  it('no network call of its own: fetch, XMLHttpRequest, WebSocket, EventSource', () => {
    for (const pattern of [/\bfetch\s*\(/, /\bXMLHttpRequest\b/, /\bWebSocket\b/, /\bEventSource\b/, /\bsendBeacon\b/]) {
      expect(offenders(pattern), String(pattern)).toEqual([]);
    }
  });

  it('SA-UI-01 — only lib/backend/tauri.ts imports @tauri-apps/api', () => {
    // An import, a re-export or a dynamic import of the package; a comment naming it is not one.
    const imports = /(?:\bfrom\s*|\bimport\s*\(?\s*|\brequire\s*\(\s*)['"]@tauri-apps\//;
    expect(offenders(imports, (p) => p === 'src/lib/backend/tauri.ts')).toEqual([]);
    expect(offenders(imports)).toEqual(['src/lib/backend/tauri.ts']);
  });

  // Plan 04: Svelte's getContext works only while a component is set up. Called from a click handler, an
  // effect or a helper it throws, appOrNull() turns that into null, and the click silently does nothing
  // (a PDF row in Documents, test.1). The app context is read once, at the top level of a component's
  // script (two-space indent), and passed on from there.
  it('the app context is read only while a component is set up, never in a handler or a helper', () => {
    // Not `canvas.getContext(`: a drawing surface's own method (register/picture-files.ts).
    const lookup = /(?<!\bcanvas\.)\b(?:appOrNull|getApp|getContext)\(/;
    const found: string[] = [];
    for (const { path, content } of sources) {
      if (path === 'src/lib/views/fixed/util.ts' || path === 'src/lib/shell/context.ts') continue;
      if (!path.endsWith('.svelte')) {
        content.split('\n').forEach((line, i) => {
          if (lookup.test(line) && !/^\s*(\/\/|\*)/.test(line)) found.push(`${path}:${i + 1}`);
        });
        continue;
      }
      let inScript = false;
      content.split('\n').forEach((line, i) => {
        if (/<script\b/.test(line)) inScript = true;
        else if (/<\/script>/.test(line)) inScript = false;
        else if (lookup.test(line) && !/^\s*\/\//.test(line) && !(inScript && /^ {2}\S/.test(line))) found.push(`${path}:${i + 1}`);
      });
    }
    expect(found).toEqual([]);
  });

  it('no eval or dynamic function construction', () => {
    expect(offenders(/\beval\s*\(|new Function\s*\(/)).toEqual([]);
  });

  it('SA-I18N-01 — no literal user-facing words in templates: the words come from the catalogue', () => {
    const found: string[] = [];
    for (const { path, content } of sources.filter((f) => f.path.endsWith('.svelte'))) {
      let template = content
        .replace(/<script[\s\S]*?<\/script>/g, '')
        .replace(/<style[\s\S]*?<\/style>/g, '')
        .replace(/<!--[\s\S]*?-->/g, '');
      // Remove expressions, innermost braces first, so `=>` and `{ ... }` bodies do not look like text.
      for (let i = 0; i < 12 && /\{[^{}]*\}/.test(template); i++) template = template.replace(/\{[^{}]*\}/g, '');
      for (const attr of template.matchAll(/\b(aria-label|aria-description|title|placeholder|alt)="([^"]*[A-Za-z]{2,}[^"]*)"/g)) found.push(`${path}: ${attr[1]}="${attr[2]}"`);
      const text = template.replace(/<[^>]*>/g, '\n');
      for (const line of text.split('\n')) if (/[A-Za-z]{2,}/.test(line)) found.push(`${path}: ${line.trim()}`);
    }
    expect(found).toEqual([]);
  });
});

// Icons (ScreensModule.md amendment *Icons*, SM-IC-2, SM-IC-3; cross-cutting/VisualDesign.md V8
// *Accessibility*): the whole-window rules, checked over the markup of every component.
describe('icons — the whole window', () => {
  const svelte = sources.filter((f) => f.path.endsWith('.svelte'));
  /** A component's markup: no script, no style, no comment. */
  const markup = (content: string): string =>
    content.replace(/<script[\s\S]*?<\/script>/g, '').replace(/<style[\s\S]*?<\/style>/g, '').replace(/<!--[\s\S]*?-->/g, '');

  it('no character stands in for an icon: no ›, × or ⋯ in markup (prose comments exempt)', () => {
    const found = svelte.filter((f) => /[›×⋯]/.test(markup(f.content))).map((f) => f.path);
    expect(found).toEqual([]);
  });

  it('every icon is drawn through Icon.svelte: no other component writes <use> or an #i- reference', () => {
    const found = sources.filter((f) => f.path !== 'src/lib/icons/Icon.svelte' && (/<use\b/.test(f.path.endsWith('.svelte') ? markup(f.content) : '') || /['"]#i-[a-z]/.test(f.content))).map((f) => f.path);
    expect(found).toEqual([]);
    const icon = svelte.find((f) => f.path === 'src/lib/icons/Icon.svelte');
    expect(markup(icon!.content)).toContain('aria-hidden="true" focusable="false"');
  });

  // spec: ordin-desktop/components/ScreensModule#SM-IB-1
  it('Save, Save token and Done are drawn as icons, and so is the Cancel beside them', () => {
    const catalogue = Object.values(import.meta.glob('../../../../crates/ordin-localisation/catalogues/en-GB/*.ftl', { query: '?raw', import: 'default', eager: true }) as Record<string, string>).join('\n');
    const named = (...verbs: string[]): Set<string> => new Set(Array.from(catalogue.matchAll(/^([a-z0-9-]+) = (.*)$/gm)).filter((m) => verbs.includes((m[2] ?? '').trim())).map((m) => m[1] ?? ''));
    const [saves, cancels] = [named('Save', 'Save token', 'Done'), named('Cancel')];
    expect(saves.size).toBeGreaterThan(5);
    const wrong = (content: string): string[] => {
      const buttons = Array.from(markup(content).matchAll(/<button\b[\s\S]*?<\/button>/g)).map((m) => {
        const keys = Array.from(m[0].matchAll(/'([a-z0-9-]+)'/g)).map((k) => k[1] ?? '');
        // Its own words outside any tag: an icon with its verb written beside it is no icon button's pair.
        return { at: m.index, end: m.index + m[0].length, icon: /<Icon\b/.test(m[0]), save: keys.some((k) => saves.has(k)), cancel: keys.some((k) => cancels.has(k)) };
      });
      return buttons.flatMap((b, n) => {
        const next = buttons[n + 1];
        const mixed = b.save && next?.cancel && next.at - b.end < 40 && next.icon !== b.icon;
        return [...(b.save && !b.icon ? [`words only at ${b.at}`] : []), ...(mixed ? [`a mixed pair at ${b.at}`] : [])];
      });
    };
    // The rule finds what it is for.
    expect(wrong("<button>{t('doc-save')}</button>")).toHaveLength(1);
    expect(wrong("<button aria-label={t('edit-done')}><Icon name=\"check\" /></button><button>{t('edit-cancel')}</button>")).toHaveLength(1);
    expect(wrong("<button aria-label={t('edit-done')}><Icon name=\"check\" /></button> <button aria-label={t('edit-cancel')}><Icon name=\"remove\" /></button>")).toEqual([]);
    const found = svelte.flatMap((f) => {
      // The question asked when a screen with unsaved changes is closed keeps its words.
      const content = f.path === 'src/lib/views/principles/PrinciplesScreen.svelte' ? f.content.replace(/<div class="question" role="alertdialog"[\s\S]*?<\/div>/, '') : f.content;
      return wrong(content).map((w) => `${f.path}: ${w}`);
    });
    expect(found).toEqual([]);
    const pair = markup(svelte.find((f) => f.path === 'src/lib/views/SaveButtons.svelte')?.content ?? '');
    expect(pair.indexOf('name="check"')).toBeGreaterThan(0);
    expect(pair.indexOf('name="remove"')).toBeGreaterThan(pair.indexOf('name="check"'));
  });

  // spec: ordin-desktop/components/ScreensModule#SM-IB-2
  it('a Cancel in words is found only where the button beside it deletes, sends, shares, starts a task or leads on', () => {
    const inWords = new Set([
      'views/ConfirmDialog', 'views/ContinueDialog', 'views/principles/PrinciplesScreen', 'views/fixed/ForgetEverythingDialog', 'views/Settings/KnowledgeSourcesDialog',
      'views/register/ArchitecturePrinciples', 'views/register/DeletePage', 'views/register/DeleteRegisterPage', 'views/register/ElementCard', 'views/register/LeanixImportPage', 'views/register/ReferencePatterns', 'views/register/TargetArchitectures',
      'views/authoring/DocumentPage', 'views/authoring/WorkflowScreen', 'views/fixed/MoveTeamWorkspaceDialog', 'views/fixed/TeamWorkspaceShareDialog',
      'views/tasks/TaskFormView', 'views/tasks/DocumentBrowser', 'views/fixed/OpenTeamWorkspaceDialog', 'views/Settings/MakeLanguageDialog',
    ].map((f) => `src/lib/${f}.svelte`));
    const catalogue = Object.values(import.meta.glob('../../../../crates/ordin-localisation/catalogues/en-GB/*.ftl', { query: '?raw', import: 'default', eager: true }) as Record<string, string>).join('\n');
    const cancels = new Set(Array.from(catalogue.matchAll(/^([a-z0-9-]+) = Cancel$/gm)).map((m) => m[1]));
    expect(cancels.size).toBeGreaterThan(3);
    const found = svelte.filter((f) => Array.from(markup(f.content).matchAll(/<button\b[\s\S]*?<\/button>/g)).some((m) =>
      !/<Icon\b|role="menuitem"/.test(m[0]) && Array.from(m[0].matchAll(/'([a-z0-9-]+)'/g)).some((k) => cancels.has(k[1])))).map((f) => f.path);
    expect(found.filter((p) => !inWords.has(p))).toEqual([]);
  });

  it('every icon-only button is one of the six allowed kinds, with a non-empty aria-label and title', () => {
    // V8 *Accessibility*: a tree row's action and More actions, a document screen's More actions, a screen
    // tab's or conversation tab's Close, Hide the conversation and Dictate. Each lives in one of these files.
    // From revision 0.72.0 (UX-A87) also a screen header's content controls, a list row's own control and a
    // pane's tools; each such file is listed with the decision that draws it.
    const allowed = new Set([
      'src/lib/shell/WorkspaceTree.svelte',
      // Save or Done, and Cancel, at the end of every form (SM-IB-1, UX-A116; Approved 2026-12-26).
      // spec: ordin-desktop/components/ScreensModule#SM-IB-1
      'src/lib/views/SaveButtons.svelte',
      // spec: ordin-desktop/components/ScreensModule#SM-IB-2
      'src/lib/views/IconButton.svelte',
      'src/lib/shell/DocumentsTreeGroup.svelte',
      'src/lib/shell/TreeFolder.svelte',
      'src/lib/shell/AgentsTreeGroup.svelte',
      'src/lib/views/EarlierConversations.svelte',
      'src/lib/views/authoring/DocumentPage.svelte',
      // A workflow screen's More actions (11 §4, amended January 2026): Run stays visible, the rest are in ⋯.
      'src/lib/views/authoring/WorkflowScreen.svelte',
      'src/lib/shell/ScreenTabs.svelte',
      'src/lib/shell/ConversationPanel.svelte',
      'src/lib/shell/MessageBox.svelte',
      // The editor's toolbar (SM-NS-4.6, amended January 2026, user decision; Approved by the user January
      // 2026): icon buttons as a word processor draws them, each named and with a tooltip and its shortcut.
      'src/lib/editor/MarkdownEditor.svelte',
      // The Confluence page editor's toolbar, the same as the Markdown editor's (SM-CE-4).
      // spec: ordin-desktop/components/ScreensModule#SM-CE-4
      'src/lib/editor/ConfluenceEditor.svelte',
      // Amended January 2026 (user decision): the Documents overview row's ⋯ (SM-DS-6), an agent page's ⋯
      // (SM-AG-8), a report's ⋯ (SM-DB-1) and a dashboard's Refresh (SM-DB-4).
      'src/lib/views/publish/DocumentMenu.svelte',
      'src/lib/views/fixed/Agents.svelte',
      'src/lib/blocks/kinds/Report.svelte',
      'src/lib/views/fixed/Dashboards.svelte',
      // A dashboard row's ⋯ in the side tree, holding Refresh, Export and Remove… (SM-DB-7, amended January
      // 2026; user decision; Approved by the user January 2026).
      // spec: ordin-desktop/components/ScreensModule#SM-DB-7
      'src/lib/shell/DashboardsTreeGroup.svelte',
      // The Knowledge row's arrow, which unfolds its pages (SM-KT-1, plan 10 Phase 9; Approved by the user
      // 2026-02-12); a tree node's arrow, as the workspace row draws it (UX-A14).
      // spec: ordin-desktop/components/ScreensModule#SM-KT-1
      'src/lib/shell/KnowledgeTreeGroup.svelte',
      // The arrow of the Knowledge row that holds Wiki and Memory (SM-KG-1; Approved by the user 2026-12-28).
      // spec: ordin-desktop/components/ScreensModule#SM-KG-1
      'src/lib/shell/KnowledgeGroup.svelte',
      // The ⋯ of the Code row, each repository and each file in the side tree (SM-CG-1 to SM-CG-3).
      // spec: ordin-desktop/components/ScreensModule#SM-CG-1
      // And a repository row's Open terminal beside its ⋯ (SM-TM-1, UX-A107; Approved 2026-12-07).
      // spec: ordin-desktop/components/ScreensModule#SM-TM-1
      'src/lib/shell/CodeTreeGroup.svelte',
      // The Workflows row's arrow and the ⋯ of the row and of each workflow (SM-WF-1, SM-WF-3, SM-WF-4).
      'src/lib/shell/WorkflowsTreeGroup.svelte',
      // The Minutes row's ⋯ (Record…, Make minutes from a file…) and a job row's ⋯ in the side tree
      // (SM-MIN-18, SM-MIN-19, user decision 2026-11-22).
      // spec: ordin-desktop/components/ScreensModule#SM-MIN-18
      'src/lib/shell/MinutesTreeGroup.svelte',
      // A minutes item's ⋯ (SM-MIN-13) and a minutes page's Save and Show transcript (SM-MIN-14): icon
      // buttons in a screen's header, allowed by the UX guidelines from revision 0.72.0 (UX-A87, user
      // decision 2026-11-22).
      // spec: ordin-desktop/components/ScreensModule#SM-MIN-13
      // spec: ordin-desktop/components/ScreensModule#SM-MIN-14
      'src/lib/views/minutes/MinutesMenu.svelte',
      'src/lib/views/minutes/MinutesPage.svelte',
      // A failing criterion's ⋯ on a builder run's screen, holding Waive (SM-AB-5).
      // spec: ordin-desktop/components/ScreensModule#SM-AB-5
      'src/lib/views/authoring/BuilderRun.svelte',
      // A fact line's secondary actions (SM-SF-13, amended January 2026; user decision; Approved by the user
      // January 2026): Details, Correct, History, Keep it, Remember everywhere, Forget and Open the page as
      // small icon buttons in the editor toolbar's style, each named and with a tooltip.
      'src/lib/views/fixed/FactLine.svelte',
      // The agent work strip's New coding task…, Show/Hide the agent work and Open, and the New coding task
      // dialog's Start and Cancel (SM-RST-2, SM-RST-3, SM-RST-5; UX-A109; user decision 2026-12-07).
      // spec: ordin-desktop/components/ScreensModule#SM-RST-2
      'src/lib/shell/AgentRuns.svelte',
      'src/lib/shell/NewCodingTaskDialog.svelte',
      // Hide and show the side panel and the conversation (SM-PC-1, amended January 2026; user decision;
      // Approved by the user January 2026), and the agent-work layout (SM-PC-1, amended January 2026; user
      // decision; Approved by the user January 2026).
      'src/App.svelte',
      // A knowledge page's Back, Edit and Remove…, and Show the page's details in its edit form (SM-KN-2,
      // amended January 2026; user decision; Approved by the user January 2026).
      'src/lib/views/fixed/Knowledge.svelte',
      // Diagnostics: Save logs for support…, Clear logs…, Save…, Show more and a journal row's details
      // (SM-NS-3, amended January 2026; user decision; Approved by the user January 2026).
      'src/lib/views/Diagnostics.svelte',
      // Search and the Workspaces menu in the side rail (SM-WS-1, SM-TW-3), a kind of fact's Rename and Merge into… and
      // a thing's Change topic… (SM-SF-17, SM-SF-27), and Open all, Close all and Copy on what an agent is made of
      // (SM-NS-11), amended January 2026; user decision; Approved by the user January 2026.
      'src/lib/shell/SideRail.svelte',
      // Text size in the side rail's top row, beside Language (SM-TS-1, Draft 2026-12-06; G-TS-1 asks the
      // user to extend UX-A91's allowance to it).
      // spec: ordin-desktop/components/ScreensModule#SM-TS-1
      'src/lib/shell/TextSizeMenu.svelte',
      'src/lib/views/fixed/Memory.svelte',
      'src/lib/views/parts/InstalledFilesView.svelte',
      // Settings › Agents and models: a model row's Use the default (SM-AGM-1, amended January 2026; user
      // decision; Approved by the user January 2026).
      'src/lib/views/Settings/AgentsSettings.svelte',
      // Settings › Sign-ins: the chevron that shows and hides a row's ways to sign in (SM-NS-2.7, amended
      // January 2026; user decision; Approved by the user January 2026).
      'src/lib/views/Settings/SignIns.svelte',
      // The code editor's toolbar: Save, Discard edits, Show in Code, Open in [IDE] and ⋯ (SM-TB-3,
      // SM-TB-5, UX-A103; approved by the user 2026-12-07).
      // spec: ordin-desktop/components/ScreensModule#SM-TB-3
      'src/lib/views/engineering/CodeEditor.svelte',
      'src/lib/views/engineering/OpenInIde.svelte',
      // The Commit pane's close button (SM-CP-1) and a file diff's Open in editor (SM-CP-3), UX-A106;
      // Approved 2026-12-07.
      // spec: ordin-desktop/components/ScreensModule#SM-CP-1
      // spec: ordin-desktop/components/ScreensModule#SM-CP-3
      'src/lib/views/engineering/CommitPane.svelte',
      'src/lib/views/engineering/FileDiff.svelte',
      // The team panel's tool row in the tree-row icon style: Describe this folder…, Check how well ordin
      // finds this knowledge, Read another team's knowledge… and ⋯ (SM-TK-4, UX-A87; Approved by the user
      // 2026-12-12); its sync button moved to the workspace's ⋯ menu (SM-TW-SY-15).
      // spec: ordin-desktop/components/ScreensModule#SM-TK-4
      // spec: ordin-desktop/components/ScreensModule#SM-TW-SY-15
      'src/lib/views/fixed/TeamPanel.svelte',
      // The principles screen's row controls: Move up, Move down and Remove, icon buttons with their verbs as
      // accessible name and tooltip (SM-AU-3, UX-A14 as amended in 0.72.0; Approved by the user 2026-02-26).
      // spec: ordin-desktop/components/ScreensModule#SM-AU-3
      'src/lib/views/principles/PrinciplesScreen.svelte',
      // Settings › LeanIX: Disconnect… is in the panel's ⋯ menu (SM-LX-5; ADR-149; Approved by the user).
      // spec: ordin-desktop/components/ScreensModule#SM-LX-5
      'src/lib/views/Settings/Leanix.svelte',
      // The arrow that shows and hides the views under Architecture (SM-RG-11; the tree's own arrow, UX-A14).
      // spec: ordin-desktop/components/ScreensModule#SM-RG-11
      'src/lib/shell/ArchitectureTreeGroup.svelte',
      // The register screen's ⋯ (SM-RG-1) and the element card's ⋯ (SM-RG-7); Approved by the user 2026-12-22.
      // spec: ordin-desktop/components/ScreensModule#SM-RG-1
      // spec: ordin-desktop/components/ScreensModule#SM-RG-7
      'src/lib/views/register/RegisterScreen.svelte',
      'src/lib/views/register/ElementCard.svelte',
      // The ⋯ of a target, a line, a pattern, a role and a cell of the pattern table (SM-RG-17, SM-RG-18).
      // spec: ordin-desktop/components/ScreensModule#SM-RG-17
      // spec: ordin-desktop/components/ScreensModule#SM-RG-18
      'src/lib/views/register/PlanningMenu.svelte',
      // The same ⋯ on a row of a principle's table, whose menu is drawn when it is opened (SM-RG-41; Approved by the user 2026-12-27).
      // spec: ordin-desktop/components/ScreensModule#SM-RG-41
      'src/lib/views/register/ArchitecturePrinciples.svelte',
      // Zoom in, Zoom out and Fit at the corner of a picture (SM-RG-30; Approved by the user 2026-12-26).
      // spec: ordin-desktop/components/ScreensModule#SM-RG-30
      'src/lib/views/register/PictureView.svelte',
      // The Documents screen's ⋯, with New document… (SM-ND-1; Approved by the user 2026-12-27).
      // spec: ordin-desktop/components/ScreensModule#SM-ND-1
      'src/lib/views/fixed/Documents.svelte',
      // The pluses that add an extra field (SM-RG-27) and a register (SM-RG-37); Approved by the user 2026-12-26.
      // spec: ordin-desktop/components/ScreensModule#SM-RG-27
      // spec: ordin-desktop/components/ScreensModule#SM-RG-37
      'src/lib/views/Settings/RegisterSetUp.svelte',
      'src/lib/views/Settings/ArchitectureRegister.svelte',
    ]);
    const offenders: string[] = [];
    let seen = 0;
    for (const f of svelte) {
      // Attributes may hold `{…}` expressions (with `=>` and one level of braces inside).
      for (const m of markup(f.content).matchAll(/<(button|summary)\b((?:[^>{]|\{(?:[^{}]|\{[^{}]*\})*\})*)>([\s\S]*?)<\/\1>/g)) {
        const [, , attributes, content] = m as unknown as [string, string, string, string];
        if (!/^\s*<Icon\b[^>]*\/>\s*$/.test(content)) continue;
        seen += 1;
        const named = /aria-label=\{[^}]+\}|aria-label="[^"]+"/.test(attributes) && /\btitle=\{[^}]+\}|\btitle="[^"]+"/.test(attributes);
        if (!allowed.has(f.path) || !named) offenders.push(`${f.path}: ${m[0].slice(0, 120)}`);
      }
    }
    expect(seen).toBeGreaterThan(0);
    expect(offenders).toEqual([]);
  });
});
