// SM-FBR-2: what an open code editor does when its file changes on disk (a coding run writing it, a save
// from elsewhere). The text on disk equal to the last text read or saved is no change; otherwise an editor
// with no unsaved edits takes the new text, and one with unsaved edits keeps them and says so.
//
// spec: ordin-desktop/components/ScreensModule#SM-FBR-2
export type DiskAnswer = 'same' | 'reload' | 'keep-edits';

export function onDiskText(disk: string, saved: string, dirty: boolean): DiskAnswer {
  if (disk === saved) return 'same';
  return dirty ? 'keep-edits' : 'reload';
}

/** The folder a repository path is in, as a `place_changed` names it: `a/b/c.rs` → `a/b`, `c.rs` → "". */
export function folderOfPath(path: string): string {
  const at = path.lastIndexOf('/');
  return at < 0 ? '' : path.slice(0, at);
}
