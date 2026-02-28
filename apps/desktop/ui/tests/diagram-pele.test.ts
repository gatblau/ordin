// @vitest-environment jsdom
// The real drawing library and the real DOMPurify (ScreensModule.md SM-MM-6, SM-MM-7, amended 2026-02-28;
// plan 21 FU-005). These run under jsdom: under happy-dom, DOMPurify strips the outer <svg> even from a
// hand-written one, so a sanitising test there passes or fails for the wrong reason. The diagrams are the
// journey's own sample documents. The prototype is frozen first, as the window freezes it
// (`tauri.conf.json`: `freezePrototype`), so Pele must draw without assigning to its properties.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { beforeAll, describe, expect, it, vi } from 'vitest';

import type { DrawResult } from '../src/lib/blocks/mermaid';

const SAMPLES = join(__dirname, '..', '..', 'journeys', 'fixtures', 'Sample documents');
const fences = (file: string): string[] =>
  [...readFileSync(join(SAMPLES, file), 'utf8').matchAll(/```mermaid\n([\s\S]*?)```/g)].map((m) => m[1] as string);

let drawDiagram: (text: string) => Promise<DrawResult>;
beforeAll(async () => {
  Object.freeze(Object.prototype);
  ({ drawDiagram } = await import('../src/lib/blocks/mermaid'));
});

const markup = (result: DrawResult): string => {
  expect(result.ok).toBe(true);
  const box = document.createElement('div');
  if (result.ok) box.append(result.svg);
  return box.innerHTML;
};

describe('SM-MM-6 the real Pele and DOMPurify, under a frozen prototype', () => {
  it('every diagram of Diagrams.md is drawn as an SVG', async () => {
    const all = fences('Diagrams.md');
    expect(all).toHaveLength(20);
    for (const text of all) expect(markup(await drawDiagram(text))).toMatch(/^<svg[\s>]/);
  });

  it('the unsafe diagram is drawn with no script, handler, javascript: address or foreignObject', async () => {
    const [text] = fences('Unsafe diagram.md');
    const drawn = markup(await drawDiagram(text as string));
    expect(drawn).toMatch(/^<svg[\s>]/);
    expect(drawn).not.toMatch(/<script/i);
    expect(drawn).not.toMatch(/\son[a-z]+=/i);
    expect(drawn).not.toMatch(/javascript:/i);
    expect(drawn).not.toMatch(/foreignObject/i);
  });

  it('SM-MM-7: text that is not a diagram is not drawn, with reason invalid', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    expect(await drawDiagram('not a diagram')).toEqual({ ok: false, reason: 'invalid' });
    warn.mockRestore();
  });

  it('SM-MM-7: a diagram over the 50,000-character limit is not drawn, with reason too_large', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    const huge = `flowchart TD\n${Array.from({ length: 6000 }, (_, i) => `  N${i}[node ${i}]`).join('\n')}`;
    expect(huge.length).toBeGreaterThan(50_000);
    expect(await drawDiagram(huge)).toEqual({ ok: false, reason: 'too_large' });
    warn.mockRestore();
  });
});
