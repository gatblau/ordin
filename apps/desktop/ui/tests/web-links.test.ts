// @vitest-environment happy-dom
// Web links in Markdown text (ScreensModule.md SM-WBL-1 to SM-WBL-3, amendment 2026-12-18): a link to an
// http or https address is a real link showing its address, and following it asks the program to open
// the person's browser (`app.open_link`) instead of going anywhere in this window. Any other link stays
// its words only.
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';

import { isWebLink } from '../src/lib/blocks/markdown';
import MarkdownView from '../src/lib/blocks/MarkdownView.svelte';
import { APP_KEY } from '../src/lib/shell/context';
import { pageBlocks } from '../src/lib/views/fixed/wikilinks';
import { err, ok, settle } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const clean = (s: string | null | undefined): string => (s ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();

async function draw(source: string, answer = ok({})) {
  const { app, transport } = await appWith((t) => t.on('app.open_link', answer));
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(MarkdownView as never, { target, props: { source } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  flushSync();
  return { target, transport };
}

describe('SM-WBL-1 which links are web links', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WBL-1
  it('only an absolute http or https address with a host', () => {
    for (const good of ['https://www.thoughtworks.com/radar/faq', 'http://example.com', 'HTTPS://example.com/a?b=c#d']) {
      expect(isWebLink(good), good).toBe(true);
    }
    for (const bad of ['javascript:alert(1)', 'file:///etc/passwd', 'data:text/html,x', 'mailto:a@example.com', 'docs/a.md', '/abs', '//example.com', 'ftp://example.com', 'https://', `https://example.com/${'a'.repeat(2048)}`, '']) {
      expect(isWebLink(bad), bad).toBe(false);
    }
  });
});

describe('SM-WBL-1 a web link shows where it goes', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WBL-1
  it('Happy path — the words are followed by the address, in a focusable link', async () => {
    const { target } = await draw('| Source |\n| --- |\n| [Technology Radar FAQ](https://www.thoughtworks.com/radar/faq) |\n');
    const links = target.querySelectorAll('a');
    expect(links).toHaveLength(1);
    const a = links[0] as HTMLAnchorElement;
    expect(clean(a.textContent)).toBe('Technology Radar FAQ (https://www.thoughtworks.com/radar/faq)');
    expect(a.getAttribute('href')).toBe('https://www.thoughtworks.com/radar/faq');
    expect(a.getAttribute('rel')).toBe('noopener noreferrer');
    a.focus();
    expect(document.activeElement).toBe(a);
  });

  it('Edge — words that are the address show it once', async () => {
    const { target } = await draw('See [https://example.com/x](https://example.com/x).');
    expect(clean(target.querySelector('a')?.textContent)).toBe('https://example.com/x');
  });

  it('Edge — any other target is its words only and never a link', async () => {
    const { target } = await draw('[a](javascript:alert%281%29) [b](file:///etc/passwd) [c](docs/c.md) [d](mailto:d@example.com) [e](data:text/html,x)');
    expect(target.querySelectorAll('a')).toHaveLength(0);
    expect(clean(target.textContent)).toBe('a b c d e');
  });
});

describe('SM-WBL-2 following a web link', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WBL-2
  it('Happy path — a click asks the program to open the address and this window does not go there', async () => {
    const { target, transport } = await draw('Read [the FAQ](https://www.thoughtworks.com/radar/faq).');
    const click = new MouseEvent('click', { bubbles: true, cancelable: true });
    (target.querySelector('a') as HTMLAnchorElement).dispatchEvent(click);
    await settle();
    flushSync();
    expect(click.defaultPrevented).toBe(true);
    expect(transport.sentOf('app.open_link').map((r) => r.input)).toEqual([{ url: 'https://www.thoughtworks.com/radar/faq' }]);
    expect(clean(target.textContent)).toBe('Read the FAQ (https://www.thoughtworks.com/radar/faq).');
  });

  it('Error — the browser could not be opened: the sentence shows under the text', async () => {
    const sentence = "ordin couldn't open your web browser. Open it yourself and try again.";
    const { target } = await draw('Read [the FAQ](https://example.com/faq).', err('CRED_BROWSER_FAILED', sentence, { action: 'try_again' }));
    (target.querySelector('a') as HTMLAnchorElement).dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
    await settle();
    flushSync();
    expect(clean(target.textContent)).toContain(sentence);
  });
});

describe('SM-WBL-3 knowledge pages', () => {
  // spec: ordin-desktop/components/ScreensModule#SM-WBL-3
  it('a web link in a page is a web link; a page link stays a page link and other links stay words', () => {
    const blocks = pageBlocks('[FAQ](https://example.com/faq) [Rates](Rates) [Day rates](Day%20rates.md)', [{ name: 'Day rates' }] as never, 'knowledge/Paying.md');
    const inlines = (blocks[0] as { inlines: { kind: string }[] }).inlines;
    expect(inlines.map((p) => p.kind)).toEqual(['web_link', 'text', 'words', 'text', 'page_link']);
    expect(inlines[0]).toEqual({ kind: 'web_link', text: 'FAQ', target: 'https://example.com/faq' });
  });
});
