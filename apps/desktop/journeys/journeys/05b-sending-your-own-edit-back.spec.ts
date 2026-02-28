// Sending your own edit back (plan 12 Phase 6; ScreensModule.md SM-CE, SM-SB): the person opens the linked
// Confluence page Rates, changes a line in the page editor, presses Done, then Send back…; the change waits
// for their approval on the Send back card and only then reaches Confluence, as the file they saved, byte
// for byte. Needs journeys 02 and 05 (the workspace, its Confluence link, and Rates already sent back once).
//
// spec: ordin-desktop/components/ScreensModule#SM-SB-1
// spec: ordin-desktop/components/ScreensModule#SM-SB-2
// spec: ordin-desktop/components/ScreensModule#SM-CE-5
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { where } from '../support/ordin';
import { expect, test } from '../support/test';
import { confluencePage } from '../support/stand-ins';
import { openWorkspace, regions, showPlaces, words } from '../support/ui';

/** What the linked copy of the Confluence page Rates holds now ('' while there is none). */
function ratesCopy(): string {
  const found = readdirSync(where.linkedCopies, { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('Rates.confluence.xhtml'));
  return found.length ? readFileSync(join(where.linkedCopies, found[found.length - 1]), 'utf8') : '';
}

test('sending your own edit back: a page changed in the editor reaches Confluence only after approval', async ({ app }) => {
  const { page } = app;
  const { screen, tree, conversation } = regions(page);
  const inTree = (name: string | RegExp) => tree.getByRole('button', { name: typeof name === 'string' ? words(name) : name }).first();
  const before = confluencePage('Rates');
  let saved = '';

  await app.step('the person opens the linked page Rates', async () => {
    await openWorkspace(page, 'Supplier review');
    await showPlaces(page, 'Supplier review');
    // The linked place lists its pages as files (OrdinDesktop.md DSK-CFP-2).
    // The place may still be open from journey 05; clicking it again would close it.
    const place = tree.locator('[role=treeitem]', { has: page.locator('.tree-row', { hasText: /^\s*Supplier pages\s*$/ }) }).first();
    if ((await place.getAttribute('aria-expanded')) !== 'true') await place.locator(':scope > .tree-line > button.tree-row').click();
    await expect(place).toHaveAttribute('aria-expanded', 'true');
    await inTree(/^Rates/).click();
    // The page is shown in its own sandboxed frame (PreviewPane).
    await expect(screen.locator('iframe').contentFrame().getByText(/Kestrel Freight: 1,100 GBP per container/)).toBeVisible();
  });

  await app.step('they change a line in the page editor and press Done', async () => {
    await screen.getByRole('button', { name: 'Edit', exact: true }).click();
    const editor = screen.locator('[contenteditable=true]').first();
    await editor.getByText(/Kestrel Freight: 1,100 GBP per container/).click();
    await page.keyboard.press('End');
    await page.keyboard.type(' Reviewed each January.');
    await screen.getByRole('button', { name: 'Done', exact: true }).click();
    await expect.poll(ratesCopy, { message: 'the linked copy holds the edit', timeout: 30_000 }).toContain('Reviewed each January.');
    saved = ratesCopy();
    expect(saved, 'the heading is written back as it was').toContain('<h1>Rates</h1>');
    expect(confluencePage('Rates')?.v, 'nothing has gone to Confluence yet').toBe(before?.v);
  });

  await app.step('they press Send back…, say what changed and press Send', async () => {
    await screen.getByRole('button', { name: 'Send back…', exact: true }).click();
    await screen.getByLabel('What changed').fill('Rates reviewed each January');
    await screen.getByRole('button', { name: 'Send', exact: true }).click();
    await expect(screen.getByText('Waiting for your approval to send it back.').first()).toBeVisible();
    await expect(screen.getByRole('button', { name: 'Send back…', exact: true })).toBeHidden();
    expect(confluencePage('Rates')?.v, 'still nothing in Confluence before the approval').toBe(before?.v);
  });

  await app.step('they open the card and approve it; Confluence holds the saved file byte for byte', async () => {
    await conversation.getByRole('button', { name: 'Open' }).last().click();
    await expect(screen.getByText(/Rates/).first()).toBeVisible();
    await screen.getByRole('button', { name: 'Send back', exact: true }).click();
    await expect.poll(() => confluencePage('Rates')?.v, { timeout: 60_000 }).toBe((before?.v ?? 0) + 1);
    expect(confluencePage('Rates')?.body).toBe(saved);
  });
});
