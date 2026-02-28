// The own folder's knowledge pages are shown under Knowledge only: every Documents list of the own folder
// leaves its `knowledge` folder out; any other place keeps a folder of that name (user decision, February 2026).
import { describe, expect, it } from 'vitest';

import { isKnowledgePath, isOwnFolder, withoutKnowledge } from '../src/lib/shell/own-folder';

const trees = new Map([
  ['w1', { places: [{ id: 'own', kind: 'workspace_folder' }, { id: 'link', kind: 'this_computer' }] }],
]) as unknown as Parameters<typeof isOwnFolder>[0]['trees'];
const backend = { trees };

describe('the own folder under Documents', () => {
  it.each([
    ['knowledge', true],
    ['knowledge/', true],
    ['knowledge/index.md', true],
    ['knowledge/sub/page.md', true],
    ['knowledge-notes.md', false],
    ['notes/knowledge', false],
    ['report.md', false],
  ])('%s is a knowledge path: %s', (path, expected) => {
    expect(isKnowledgePath(path)).toBe(expected);
  });

  it('knows the own folder from the trees already read', () => {
    expect(isOwnFolder(backend, 'own')).toBe(true);
    expect(isOwnFolder(backend, 'link')).toBe(false);
    expect(isOwnFolder(backend, 'unknown')).toBe(false);
  });

  it('leaves the knowledge folder out of the own folder only', () => {
    const items = [{ path: 'knowledge' }, { path: 'report.md' }, { path: 'outputs' }];
    expect(withoutKnowledge(items, true).map((e) => e.path)).toEqual(['report.md', 'outputs']);
    expect(withoutKnowledge(items, false).map((e) => e.path)).toEqual(['knowledge', 'report.md', 'outputs']);
  });
});
