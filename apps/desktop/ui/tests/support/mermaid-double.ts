// Test doubles for the drawing library (Pele, SM-MM-6 as amended 2026-02-28) and DOMPurify: DOMPurify cannot
// sanitise SVG under happy-dom. A test file that shows a diagram in the editor mocks both with these:
// `vi.mock('pele', () => import('./support/mermaid-double').then((m) => m.peleModule))` and the same for
// `dompurify` with `purifyModule`. The real libraries are checked under jsdom in `diagram-pele.test.ts`.

/** Every text the double was asked to draw, in order. */
export const rendered: string[] = [];

/** The double draws one text node holding the last node name after `-->`, so a test can see what was drawn. */
export const peleModule = {
  render: (text: string): { svg: string } => {
    if (text.startsWith('not a diagram')) throw Object.assign(new Error('Syntax error'), { code: 'syntax' });
    rendered.push(text);
    const shown = /-->\s*(\w+)\s*$/.exec(text)?.[1] ?? 'drawn';
    return { svg: `<svg xmlns="http://www.w3.org/2000/svg"><g><text>${shown}</text></g></svg>` };
  },
};

export const purifyModule = {
  default: {
    // The double parses with a template, as tests may; the screens' own source never builds markup from text.
    sanitize: (svg: string): DocumentFragment => {
      const template = document.createElement('template');
      template.innerHTML = svg;
      return template.content;
    },
  },
};
