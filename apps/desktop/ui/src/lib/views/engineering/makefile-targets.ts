// A Makefile's targets, read from the editor's text (SM-MK-1, SM-MK-2).
//
// spec: ordin-desktop/components/ScreensModule#SM-MK-1
// spec: ordin-desktop/components/ScreensModule#SM-MK-2

/** SM-MK-1: `Makefile`, `makefile` or `GNUmakefile`, or a name ending in `.mk`. */
export function isMakefile(path: string): boolean {
  const name = path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
  return name === 'Makefile' || name === 'makefile' || name === 'GNUmakefile' || (name.endsWith('.mk') && name.length > 3);
}

/**
 * SM-MK-2: a line that does not start with a tab or `#`, whose text before the first `:` holds one or more
 * names separated by spaces, and where that `:` does not begin `:=` or `::=`. A name starting with `.` or
 * holding `%` or `$` is not a target. Names are listed once, in the order of the file.
 *
 * Text before the `:` that holds `=` is an assignment (`URL = http://…`), not a list of names, so its line
 * gives no target.
 */
export function makeTargets(text: string): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  for (const raw of text.split('\n')) {
    const line = raw.endsWith('\r') ? raw.slice(0, -1) : raw;
    if (line.startsWith('\t') || line.startsWith('#')) continue;
    const at = line.indexOf(':');
    if (at < 0) continue;
    const rest = line.slice(at);
    if (rest.startsWith(':=') || rest.startsWith('::=')) continue;
    const before = line.slice(0, at);
    if (before.includes('=')) continue;
    for (const name of before.split(/\s+/)) {
      if (name === '' || name.startsWith('.') || name.includes('%') || name.includes('$')) continue;
      if (seen.has(name)) continue;
      seen.add(name);
      out.push(name);
    }
  }
  return out;
}
