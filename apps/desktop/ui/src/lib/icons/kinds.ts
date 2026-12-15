// Which icon a place draws (cross-cutting/VisualDesign.md V8 *Where icons are drawn*), transcribed from
// the prototype's maps `KIND_ICO`, `ORIGIN_ICO`, `KICO` and the screen tabs' kinds.
//
// spec: ordin-desktop/components/ScreensModule#SM-IC-3
import type { IconName } from './sprite';

/** A one-line block card's icon by block kind; an approval's card `info`; every other kind `docs`. */
const BLOCK_KIND_ICON: Readonly<Record<string, IconName>> = {
  documents: 'docs',
  preview: 'word',
  document: 'md',
  changes: 'edit',
  plan_progress: 'run',
  result: 'task',
  memory: 'memory',
  knowledge: 'know',
  agent_library: 'agent',
  approval: 'info',
};

export function blockKindIcon(kind: string): IconName {
  return BLOCK_KIND_ICON[kind] ?? 'docs';
}

/** A screen tab's icon by screen identifier, for the screens other than a block's (V8 *Screen tab*). */
const SCREEN_ICON: Readonly<Record<string, IconName>> = {
  'earlier-conversations': 'history',
  terminal: 'term',
  'code-editor': 'code',
  'changes-waiting': 'edit',
  'file-diff': 'edit',
  workflow: 'keptcrew',
  agents: 'agent',
  'earlier-conversation': 'chat',
  'agent-draft': 'agent',
  'builder-run': 'agent',
  'add-to-workspace': 'plus',
  approval: 'info',
};

/**
 * A screen tab's kind icon: a block's screen draws its one-line card's icon (`blockKind`, when the block
 * is known), the screens V8 names theirs, and any other screen `docs`.
 */
export function screenTabIcon(screenId: string, blockKind?: string): IconName {
  if (screenId === 'block') return blockKind === undefined ? 'docs' : blockKindIcon(blockKind);
  return SCREEN_ICON[screenId] ?? 'docs';
}

/**
 * A file's kind icon (`KIND_ICO`), from its name's extension (*chosen here*: the screens hold file names,
 * not the prototype's kind words); `null` when the extension names none of V8's file kinds, so the place
 * applies its own fallback (`i-word`, `i-page`).
 */
export function fileKindIcon(name: string): IconName | null {
  const dot = name.lastIndexOf('.');
  const ext = dot < 0 ? '' : name.slice(dot + 1).toLowerCase();
  switch (ext) {
    case 'doc':
    case 'docx':
    case 'odt':
    case 'rtf':
      return 'word';
    case 'xls':
    case 'xlsx':
    case 'ods':
    case 'csv':
      return 'sheet';
    case 'ppt':
    case 'pptx':
    case 'odp':
      return 'slides';
    case 'pdf':
      return 'pdf';
    case 'md':
    case 'markdown':
      return 'md';
    case 'png':
    case 'jpg':
    case 'jpeg':
    case 'gif':
    case 'webp':
    case 'svg':
      return 'image';
    default:
      return null;
  }
}

/** The tint of a file-kind icon (V8 *Icon tile colour*): its kind's colour, `i-page` Confluence's, `i-md` none. */
export function fileKindTint(icon: IconName): string | undefined {
  switch (icon) {
    case 'word':
    case 'sheet':
    case 'slides':
    case 'pdf':
    case 'image':
      return icon;
    case 'page':
      return 'confluence';
    default:
      return undefined;
  }
}

/** A Code row's file-type icon by extension (SM-CT-2), each tinted by its own kind. */
const CODE_FILE_ICON: Readonly<Record<string, IconName>> = {
  go: 'lang-go',
  rs: 'lang-rust',
  ts: 'lang-ts',
  tsx: 'lang-ts',
  js: 'lang-js',
  mjs: 'lang-js',
  cjs: 'lang-js',
  jsx: 'lang-js',
  java: 'lang-java',
  py: 'lang-py',
  json: 'lang-json',
  yaml: 'lang-yaml',
  yml: 'lang-yaml',
  toml: 'lang-toml',
  sh: 'lang-sh',
  sql: 'lang-sql',
  html: 'lang-html',
  css: 'lang-css',
  svelte: 'lang-svelte',
};

/**
 * A file row's icon in the Code group (SM-CT-2): its language's, else the Documents tree's document or
 * image kind, else the plain file icon `code`, untinted.
 */
// spec: ordin-desktop/components/ScreensModule#SM-CT-2
export function codeFileIcon(name: string): IconName {
  const dot = name.lastIndexOf('.');
  const ext = dot < 0 ? '' : name.slice(dot + 1).toLowerCase();
  return CODE_FILE_ICON[ext] ?? fileKindIcon(name) ?? 'code';
}

/** The tint of a Code row's icon (SM-CT-2): a language icon its own kind, Markdown its own, others as V8. */
// spec: ordin-desktop/components/ScreensModule#SM-CT-2
export function codeFileTint(icon: IconName): string | undefined {
  if (icon.startsWith('lang-')) return icon;
  if (icon === 'md') return 'lang-md';
  return fileKindTint(icon);
}

/** A part of an agent repository by kind (`ptIco`). */
export function partKindIcon(kind: string): IconName {
  switch (kind) {
    case 'WorkspaceProfile':
      return 'agent';
    case 'Guideline':
      return 'md';
    case 'Rule':
    case 'OperatingMode':
      return 'key';
    case 'Memory':
      return 'memory';
    case 'ContextResource':
      return 'docs';
    case 'ToolBinding':
      return 'code';
    case 'Journey':
      return 'run';
    default:
      return 'task';
  }
}
