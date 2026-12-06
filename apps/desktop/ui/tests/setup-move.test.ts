// The question to move ordin to the person's Applications folder (ScreensModule.md SM-FS-14): one test per
// Gherkin scenario.
import { beforeAll, describe, expect, it } from 'vitest';

import App from '../src/App.svelte';
import { err, ok, settle } from './support/fake-backend';
import { appWith, html, loadWindowCatalogue } from './support/ssr';
import { text } from './settings-support';

beforeAll(loadWindowCatalogue);

const NOT_INSTALLED = ok({ installed: false, target: '/Users/asha/Applications/ordin.app' });
const READY = ok({ needs_guided: false, progress: { done: 0, total: 0, running: false, steps: [] }, attachments: [] });

describe('The question to move ordin (SM-FS-14)', () => {
  it('Happy path — the question comes before the checks, and Move ordin sends the move', async () => {
    const { app, transport } = await appWith((t) => {
      t.on('app.install_place', NOT_INSTALLED);
      t.on('app.move_to_applications', () => new Promise(() => undefined) as never);
    });
    expect(app.firstStart.phase).toBe('move');
    expect(transport.commandsSent()).not.toContain('setup.status');
    const out = text(html(App, { app }, app));
    expect(out).toContain('Move ordin to your Applications folder?');
    expect(out).toContain('No administrator is needed.');
    expect(out).toContain('Move ordin');
    expect(out).toContain('Not now');
    void app.firstStart.moveToApplications();
    await settle();
    expect(transport.sentOf('app.move_to_applications')).toHaveLength(1);
    expect(app.firstStart.moving).toBe(true);
    expect(text(html(App, { app }, app))).toContain('Moving ordin…');
  });

  // Smoke test 2026-12-06: the logo tile was an empty `--color-primary` square (black). It holds the mark
  // (VisualDesign.md V6 *Brand*).
  it('the logo tile holds the brand mark', async () => {
    const { app } = await appWith((t) => {
      t.on('app.install_place', NOT_INSTALLED);
    });
    const out = html(App, { app }, app);
    expect(out).toMatch(/<span class="logo[^"]*"[^>]*>\s*<svg class="brand-mark/);
  });

  it('Edge case — Not now carries on with first start, and nothing is moved', async () => {
    const { app, transport } = await appWith((t) => {
      t.on('app.install_place', NOT_INSTALLED);
      t.on('setup.status', READY);
    });
    await app.firstStart.notNow();
    expect(app.firstStart.phase).toBe('regions');
    expect(transport.sentOf('app.move_to_applications')).toHaveLength(0);
    expect(transport.sentOf('app.install_place')).toHaveLength(1);
  });

  it('Error path — a failed copy is drawn with Try again, and Not now stays', async () => {
    const { app } = await appWith((t) => {
      t.on('app.install_place', NOT_INSTALLED);
      t.on('app.move_to_applications', err('DSK_MOVE_COPY_FAILED', "ordin couldn't copy itself to your Applications folder.", { action: 'try_again' }));
    });
    await app.firstStart.moveToApplications();
    expect(app.firstStart.moving).toBe(false);
    expect(app.firstStart.moveError?.code).toBe('DSK_MOVE_COPY_FAILED');
    const out = text(html(App, { app }, app));
    expect(out).toContain("ordin couldn't copy itself to your Applications folder.");
    expect(out).toContain('Try again');
    expect(out).toContain('Not now');
  });

  // OrdinDesktop.md DSK-MOVE-6: the line names the main Applications folder when the copy goes there,
  // and an older copy the move cannot remove is named with its folder.
  it('Edge case — the main Applications folder, and an older copy that stays (DSK-MOVE-6)', async () => {
    const { app } = await appWith((t) => {
      t.on('app.install_place', ok({ installed: false, target: '/Applications/ordin.app' }));
    });
    const out = text(html(App, { app }, app));
    expect(out).toContain('It goes in the Applications folder. Any older copy of ordin goes to the Bin');
    expect(out).not.toContain('stays in');
    const { app: locked } = await appWith((t) => {
      t.on('app.install_place', ok({ installed: false, target: '/Users/asha/Applications/ordin.app', older_copy: '/Applications/ordin.app' }));
    });
    const lockedOut = text(html(App, { app: locked }, locked));
    expect(lockedOut).toContain('in your home folder');
    expect(lockedOut).toContain('An older copy of ordin stays in');
    expect(lockedOut).toContain('/Applications');
  });

  it('Edge case — ordin already installed, or a backend without the command: nothing new is drawn', async () => {
    for (const answer of [ok({ installed: true, target: '' }), err('SVC_NOT_IN_THIS_VERSION', 'Not here.')]) {
      const { app, transport } = await appWith((t) => {
        t.on('app.install_place', answer);
        t.on('setup.status', READY);
      });
      expect(app.firstStart.phase).toBe('regions');
      expect(transport.commandsSent()).toContain('setup.status');
    }
  });
});
