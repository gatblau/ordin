// Progress and count text ("2 of 3 documents", "Items worked through: 3 of 10", "Now: … — step 2 of 5") is
// drawn in --color-text-muted on the card's own background, never on the `.count` badge's waiting fill, and
// reaches WCAG AA (4.5:1) in both themes (11 §10, UX-A6). The ratios are computed from tokens.css.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const read = (path: string): string => readFileSync(fileURLToPath(new URL(path, import.meta.url)), 'utf8');
const TOKENS = read('../src/styles/tokens.css');

/** The fallback hex value of a token in the block that starts at `selector` (the brand pack's value aside). */
function token(selector: string, name: string): string {
  const start = TOKENS.indexOf(selector);
  expect(start).toBeGreaterThanOrEqual(0);
  const block = TOKENS.slice(start, TOKENS.indexOf('\n}', start));
  const line = new RegExp(`--${name}:\\s*(?:var\\([^,]+,\\s*)*(#[0-9A-Fa-f]{6})`).exec(block);
  expect(line, `--${name} in ${selector}`).not.toBeNull();
  return line![1]!;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}
function ratio(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
}

const THEMES = { light: ':root {', dark: ":root[data-theme='dark'] {" } as const;

describe('progress and count text contrast', () => {
  for (const [theme, selector] of Object.entries(THEMES)) {
    it(`muted text reaches 4.5:1 on every background a progress line sits on (${theme})`, () => {
      const muted = token(selector, 'color-text-muted');
      for (const bg of ['color-surface', 'color-background', 'color-chip', 'color-accent-soft']) {
        expect(ratio(muted, token(selector, bg)), `${theme}: text-muted on ${bg}`).toBeGreaterThanOrEqual(4.5);
      }
    });

    it(`muted text on the count badge's waiting fill fails, so a muted count never wears .count (${theme})`, () => {
      expect(ratio(token(selector, 'color-text-muted'), token(selector, 'color-waiting'))).toBeLessThan(4.5);
      // The badge's own number stays readable.
      expect(ratio(token(selector, 'color-on-status'), token(selector, 'color-waiting'))).toBeGreaterThanOrEqual(4.5);
    });
  }

  it('the task form draws its documents count as muted text, not the .count badge', () => {
    const form = read('../src/lib/views/tasks/TaskFormView.svelte');
    expect(form).toContain(`<span class="documents-count">{t('task-form-documents-count'`);
    expect(form).not.toMatch(/class="count"[^>]*>\{t\('task-form-documents-count'/);
  });
});
