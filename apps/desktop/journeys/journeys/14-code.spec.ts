// Code (plan 29 Phase 9, FU-011; ScreensModule.md SM-CG-1 to SM-CG-4, SM-CG-5.4): a workspace that links a
// git repository shows Code after its other groups, the repository is under Code only, and a file of the
// repository opens in the code editor from the tree with its text drawn. Uses the Go fixture of the
// language-helper spike, copied into this run and made a git repository.
// spec: ordin-desktop/components/ScreensModule#SM-CG-1
// spec: ordin-desktop/components/ScreensModule#SM-CG-3
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { where } from '../support/ordin';
import { expect, test } from '../support/test';
import { createWorkspace, linkRepository, openWorkspace, regions, words, workspaceGroup, workspaceRow } from '../support/ui';

const WORKSPACE = 'Code review';
const REPOSITORY = 'go-fixture';

/** The Go fixture as a git repository of its own, inside this run's folder. */
function goRepository(): string {
  const folder = join(where.run, REPOSITORY);
  if (!existsSync(join(folder, '.git'))) {
    mkdirSync(folder, { recursive: true });
    cpSync(resolve(fileURLToPath(new URL('.', import.meta.url)), '../../../../crates/ordin-projects/tests/fixtures/go'), folder, { recursive: true });
    const git = (...args: string[]) => execFileSync('git', ['-C', folder, ...args], { encoding: 'utf8' });
    git('init', '-q', '-b', 'main');
    git('-c', 'user.name=Journeys', '-c', 'user.email=journeys@example.invalid', 'add', '.');
    git('-c', 'user.name=Journeys', '-c', 'user.email=journeys@example.invalid', 'commit', '-q', '-m', 'Go fixture');
  }
  return folder;
}

test('code', async ({ app }) => {
  const { page } = app;
  const { screen } = regions(page);
  const folder = goRepository();

  await app.step('the person links a git repository to a workspace', async () => {
    if ((await workspaceRow(page, WORKSPACE).count()) === 0) await createWorkspace(page, WORKSPACE);
    await openWorkspace(page, WORKSPACE);
    await linkRepository(page, folder, REPOSITORY);
  });

  const group = workspaceGroup(page, WORKSPACE);
  const code = group.getByTestId('tree-code');

  await app.step('Code is shown, and the repository is under Code only (SM-CG-1, SM-CG-5.4)', async () => {
    const row = workspaceRow(page, WORKSPACE);
    if ((await row.getAttribute('aria-expanded')) !== 'true') await row.locator('.tree-toggle').click();
    await expect(code).toBeVisible();
    // Code's repositories are drawn once the group is unfolded.
    if ((await code.getAttribute('aria-expanded')) !== 'true') await code.locator('.tree-row').first().click();
    await expect(code.getByText(words(REPOSITORY)).first()).toBeVisible({ timeout: 30_000 });
    // Documents draws each linked place as a `.tree-link` row; Code draws its repositories as plain rows.
    await expect(group.locator('.tree-link').filter({ hasText: words(REPOSITORY) })).toHaveCount(0);
  });

  await app.step('the fixture file opens in the code editor from the tree with its text (SM-CG-3, SM-ED-6)', async () => {
    await code.getByRole('button', { name: words(REPOSITORY) }).first().click();
    await code.getByRole('button', { name: words('main.go') }).first().click();
    await expect(screen.getByTestId('editor-failed')).toHaveCount(0);
    await expect(screen.getByText('package main').first()).toBeVisible({ timeout: 30_000 });
  });
});
