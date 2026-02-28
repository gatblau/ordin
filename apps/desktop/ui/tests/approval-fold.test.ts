// @vitest-environment happy-dom
// Decided approval cards fold into one line, placed in conversation order (ScreensModule.md SM-FD-1 to SM-FD-5).
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeAll, describe, expect, it } from 'vitest';
import ApprovalFold from '../src/lib/approval/ApprovalFold.svelte';
import { placeCards, type Entry, type FoldedCard } from '../src/lib/approval/fold';
import type { ApprovalCard } from '../src/lib/service-api/types.gen';
import { APP_KEY } from '../src/lib/shell/context';
import { approvalCard } from './support/fake-backend';
import { appWith, loadWindowCatalogue } from './support/ssr';

beforeAll(loadWindowCatalogue);

let drawn: ReturnType<typeof mount> | null = null;
afterEach(() => {
  if (drawn !== null) void unmount(drawn);
  drawn = null;
  document.body.innerHTML = '';
});

const text = (el: Element | null): string => (el?.textContent ?? '').replace(/[⁨⁩]/g, '').replace(/\s+/g, ' ').trim();
const at = (hhmm: string): string => `2026-02-17T${hhmm}:00.000Z`;
const card = (id: string, hhmm: string, verb = 'Write'): ApprovalCard =>
  approvalCard({ approval_id: id, created_at: at(hhmm), verb, question: `Question ${id}?` }) as unknown as ApprovalCard;
const item = (id: string, hhmm: string) => ({ id, at: at(hhmm) });

/** A compact picture of the entries: item ids, `card:<id>` for a waiting card, `fold:<id>=<state>,…` for a fold. */
function shape(entries: Entry<{ id: string; at: string }>[]): string[] {
  return entries.map((e) =>
    e.kind === 'item' ? e.item.id : e.kind === 'card' ? `card:${e.card.approval_id}` : `fold:${e.cards.map((c) => `${c.card.approval_id}=${c.state}`).join(',')}`,
  );
}

describe('placeCards (SM-FD-1 to SM-FD-3)', () => {
  const cases: { name: string; items: { id: string; at: string }[]; cards: ApprovalCard[]; states: Record<string, string>; want: string[] }[] = [
    {
      name: 'Happy path — decided cards between two messages fold into one line',
      items: [item('m1', '10:00'), item('m2', '10:05')],
      cards: [card('a', '10:01'), card('b', '10:02'), card('c', '10:03')],
      states: { a: 'approved', b: 'approved', c: 'rejected' },
      want: ['m1', 'fold:a=approved,b=approved,c=rejected', 'm2'],
    },
    {
      name: 'a waiting card stays whole and splits the folds',
      items: [],
      cards: [card('a', '10:01'), card('b', '10:02'), card('c', '10:03')],
      states: { a: 'approved', b: 'pending', c: 'approved' },
      want: ['fold:a=approved', 'card:b', 'fold:c=approved'],
    },
    {
      name: 'expired and unknown cards are not drawn',
      items: [item('m1', '10:00')],
      cards: [card('a', '10:01'), card('b', '10:02')],
      states: { a: 'expired' },
      want: ['m1'],
    },
    {
      name: 'a card at the same time as an item comes after it; equal cards keep their order',
      items: [item('m1', '10:00'), item('m2', '10:01')],
      cards: [card('b', '10:00'), card('a', '10:00')],
      states: { a: 'pending', b: 'pending' },
      want: ['m1', 'card:b', 'card:a', 'm2'],
    },
    {
      name: 'cards are placed by time, not by the order they arrived in',
      items: [item('m1', '10:00'), item('m2', '10:10')],
      cards: [card('late', '10:11'), card('early', '10:05')],
      states: { late: 'rejected', early: 'approved' },
      want: ['m1', 'fold:early=approved', 'm2', 'fold:late=rejected'],
    },
  ];
  for (const c of cases) {
    it(c.name, () => {
      expect(shape(placeCards(c.items, c.cards, (k) => c.states[k.approval_id]))).toEqual(c.want);
    });
  }
});

async function drawFold(cards: FoldedCard[], forTask: string[] = []) {
  const { app } = await appWith();
  for (const id of forTask) app.local.approvedForTask.add(id);
  const target = document.createElement('div');
  document.body.appendChild(target);
  drawn = mount(ApprovalFold as never, { target, props: { backend: app.local, cards } as never, context: new Map<unknown, unknown>([[APP_KEY, app]]) });
  flushSync();
  return target;
}

describe('the fold line (SM-FD-3 to SM-FD-5)', () => {
  it('reads "2 approved · 1 declined", expands in order, and folds again', async () => {
    const target = await drawFold([
      { card: card('a', '10:01', 'Write'), state: 'approved' },
      { card: card('b', '10:02', 'Run'), state: 'approved' },
      { card: card('c', '10:03', 'Write'), state: 'rejected' },
    ]);
    const button = target.querySelector('button')!;
    expect(text(button)).toBe('2 approved · 1 declined');
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(target.querySelectorAll('li')).toHaveLength(0);
    button.click();
    flushSync();
    expect(button.getAttribute('aria-expanded')).toBe('true');
    expect([...target.querySelectorAll('li .decided')].map(text)).toEqual(['Approved: Write.', 'Approved: Run.', 'Declined: Write.']);
    button.click();
    flushSync();
    expect(target.querySelectorAll('li')).toHaveLength(0);
  });

  it('Edge case — only declined cards read "2 declined"', async () => {
    const target = await drawFold([
      { card: card('a', '10:01'), state: 'rejected' },
      { card: card('b', '10:02'), state: 'rejected' },
    ]);
    expect(text(target.querySelector('button'))).toBe('2 declined');
  });

  it('a single approved card reads "1 approved"', async () => {
    const target = await drawFold([{ card: card('a', '10:01'), state: 'approved' }]);
    expect(text(target.querySelector('button'))).toBe('1 approved');
  });

  it('Edge case — a card approved for its task keeps its line when expanded (SM-TA-2)', async () => {
    const target = await drawFold([{ card: card('a', '10:01', 'Run'), state: 'approved' }], ['a']);
    target.querySelector('button')!.click();
    flushSync();
    expect(text(target.querySelector('li .decided'))).toBe("Approved for this task: Run. Ordin won't ask again for this until the task ends.");
  });
});
