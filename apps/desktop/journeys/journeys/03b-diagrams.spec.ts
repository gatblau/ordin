// Mermaid diagrams in a document, in the real window (plan 21 Phase 5): a document of 20 diagrams is drawn
// within the time budget, drawn again when the theme changes, and a diagram carrying a script is drawn
// without it. Needs journey 02's workspace and its folder Sample documents.
import type { Page } from '@playwright/test';
import { expect, test } from '../support/test';
import { openWorkspace, openWorkspacePart, regions, showPlaces, words } from '../support/ui';

/** SM-MM-9: the first diagram within 1 s of the document opening, all 20 within 3 s. */
const FIRST_MS = 1000;
const ALL_MS = 3000;
const DIAGRAMS = 20;

/**
 * Starts a clock in the page and records, from that moment, when the first drawn diagram and the
 * `count`-th appear on the screen. Read the times back with `drawTimes`.
 */
async function startDrawClock(page: Page, count: number): Promise<void> {
  await page.evaluate((wanted) => {
    const w = window as unknown as { __diagramTimes: { first?: number; all?: number } };
    const start = performance.now();
    w.__diagramTimes = {};
    const drawn = () => document.querySelectorAll('#screen-panel figure.diagram svg').length;
    const look = () => {
      const n = drawn();
      if (n >= 1 && w.__diagramTimes.first === undefined) w.__diagramTimes.first = performance.now() - start;
      if (n >= wanted && w.__diagramTimes.all === undefined) {
        w.__diagramTimes.all = performance.now() - start;
        observer.disconnect();
      }
    };
    const observer = new MutationObserver(look);
    observer.observe(document.documentElement, { subtree: true, childList: true });
  }, count);
}

async function drawTimes(page: Page): Promise<{ first?: number; all?: number }> {
  return page.evaluate(() => (window as unknown as { __diagramTimes: { first?: number; all?: number } }).__diagramTimes);
}

test('diagrams in a document', async ({ app }) => {
  const { page } = app;
  const { screen, tree } = regions(page);
  const inTree = (name: RegExp) => tree.getByRole('button', { name }).first();
  const drawings = screen.locator('figure.diagram svg');

  await app.step('the person opens Sample documents in Supplier review', async () => {
    await openWorkspace(page, 'Supplier review');
    await openWorkspacePart(page, 'Supplier review', 'Documents');
    await showPlaces(page, 'Supplier review');
    // Journey 03 may have left the row unfolded, and a click would fold it again; the tree may still be
    // loading, so the row is given a moment to show its files before it is clicked.
    const unfolded = await inTree(/^Diagrams\.md/).waitFor({ state: 'visible', timeout: 5000 }).then(
      () => true,
      () => false,
    );
    if (!unfolded) await inTree(words('Sample documents')).click();
    await expect(inTree(/^Diagrams\.md/)).toBeVisible();
  });

  await app.step('a document of 20 diagrams shows each as a drawing, the first within 1 s and all within 3 s (SM-MM-9)', async () => {
    await startDrawClock(page, DIAGRAMS);
    await inTree(/^Diagrams\.md/).click();
    await expect(drawings).toHaveCount(DIAGRAMS);
    // A diagram is drawn, not shown as its text (SM-MM-3).
    await expect(screen.locator('pre', { hasText: 'flowchart LR' })).toHaveCount(0);
    const times = await drawTimes(page);
    test.info().annotations.push({ type: 'diagram times (ms)', description: `first ${Math.round(times.first ?? -1)}, all ${Math.round(times.all ?? -1)}` });
    expect(times.first, 'first diagram drawn (ms)').toBeLessThanOrEqual(FIRST_MS);
    expect(times.all, `all ${DIAGRAMS} diagrams drawn (ms)`).toBeLessThanOrEqual(ALL_MS);
  });

  await app.step('zooming in makes the diagrams larger with the text (SM-ZM-2)', async () => {
    const heading = screen.getByRole('heading', { name: 'Diagram 1', exact: true });
    const first = drawings.first();
    const width = async () => (await first.boundingBox())?.width ?? 0;
    const textHeight = async () => (await heading.boundingBox())?.height ?? 0;
    const [w100, t100] = [await width(), await textHeight()];
    // 100% to 125%, then 150%.
    await screen.getByRole('button', { name: 'Zoom in' }).click();
    await screen.getByRole('button', { name: 'Zoom in' }).click();
    await expect.poll(textHeight).toBeGreaterThan(t100 * 1.4);
    const ratio = (await width()) / w100;
    expect(ratio, 'diagram width at 150% over its width at 100%').toBeGreaterThan(1.45);
    expect(ratio, 'diagram width at 150% over its width at 100%').toBeLessThan(1.55);
    await screen.getByRole('button', { name: 'Zoom out' }).click();
    await screen.getByRole('button', { name: 'Zoom out' }).click();
  });

  await app.step('when the theme changes, every diagram is drawn again in it (SM-MM-8)', async () => {
    const before = await page.evaluate(() => document.documentElement.getAttribute('data-theme'));
    // Pele colours a drawing with CSS variables, so a drawing made again can be the same markup; what
    // SM-MM-8 asks is that it is drawn again, so the test marks the drawing and waits for a new one.
    const first = () => screen.locator('figure.diagram svg').first();
    await page.evaluate(() => document.documentElement.setAttribute('data-theme', 'light'));
    await expect(drawings).toHaveCount(DIAGRAMS);
    // Let a redraw caused by the change to light finish before marking the light drawing.
    await page.waitForTimeout(1000);
    await first().evaluate((svg) => svg.setAttribute('data-journey-seen', ''));
    await page.evaluate(() => document.documentElement.setAttribute('data-theme', 'dark'));
    await expect.poll(() => first().evaluate((svg) => svg.hasAttribute('data-journey-seen'))).toBe(false);
    await expect(drawings).toHaveCount(DIAGRAMS);
    // The person's own choice comes back.
    await page.evaluate((theme) => {
      if (theme === null) document.documentElement.removeAttribute('data-theme');
      else document.documentElement.setAttribute('data-theme', theme);
    }, before);
  });

  await app.step('a diagram with a script in a label and a javascript: link is drawn without either (SM-MM-6)', async () => {
    await inTree(/^Unsafe diagram\.md/).click();
    await expect(screen.getByText('The paragraph after the diagram.')).toBeVisible();
    await expect(drawings).toHaveCount(1);
    const drawing = screen.locator('figure.diagram').first();
    expect(await drawing.locator('script').count(), 'script elements').toBe(0);
    expect(await drawing.locator('foreignObject').count(), 'foreignObject elements').toBe(0);
    const unsafe = await drawing.evaluate((figure) => {
      const found: string[] = [];
      for (const el of figure.querySelectorAll('*')) {
        for (const attr of el.attributes) {
          if (/^on/i.test(attr.name)) found.push(`${el.tagName} ${attr.name}`);
          if (/^\s*javascript:/i.test(attr.value)) found.push(`${el.tagName} ${attr.name}=${attr.value}`);
        }
      }
      return found;
    });
    expect(unsafe, 'event handlers or javascript: addresses').toEqual([]);
    expect(await page.evaluate(() => (window as unknown as { __unsafe?: number }).__unsafe), 'the label\'s script ran').toBeUndefined();
  });
});
