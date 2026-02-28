// Places approval cards among the conversation's items and folds decided ones (ScreensModule SM-FD-1 to SM-FD-3).
import type { ApprovalCard } from '../service-api/types.gen';

/** One decided card in a fold. */
export interface FoldedCard {
  card: ApprovalCard;
  state: 'approved' | 'rejected';
}

/** One entry of the conversation: an item, a waiting card, or a run of decided cards. */
export type Entry<I> = { kind: 'item'; item: I } | { kind: 'card'; card: ApprovalCard } | { kind: 'fold'; key: string; cards: FoldedCard[] };

// spec: ordin-desktop/components/ScreensModule#SM-FD-1
// spec: ordin-desktop/components/ScreensModule#SM-FD-2
// spec: ordin-desktop/components/ScreensModule#SM-FD-3
/**
 * Puts each card after every item at or before its `created_at` (cards with equal times keep their given
 * order), keeps pending cards whole, folds adjacent approved and rejected cards, and drops every other card.
 * `stateOf` returns `pending` for a card still waiting.
 */
export function placeCards<I extends { at: string }>(
  items: readonly I[],
  cards: readonly ApprovalCard[],
  stateOf: (card: ApprovalCard) => string | undefined,
): Entry<I>[] {
  const shown = cards
    .map((card, index) => ({ card, index, state: stateOf(card) }))
    .filter((c) => c.state === 'pending' || c.state === 'approved' || c.state === 'rejected')
    .sort((a, b) => time(a.card.created_at) - time(b.card.created_at) || a.index - b.index);
  const out: Entry<I>[] = [];
  let next = 0;
  const pushCard = (card: ApprovalCard, state: string): void => {
    if (state === 'pending') {
      out.push({ kind: 'card', card });
      return;
    }
    const last = out[out.length - 1];
    const folded: FoldedCard = { card, state: state as FoldedCard['state'] };
    if (last !== undefined && last.kind === 'fold') last.cards.push(folded);
    else out.push({ kind: 'fold', key: `fold:${card.approval_id}`, cards: [folded] });
  };
  for (const item of items) {
    const at = time(item.at);
    while (next < shown.length && time(shown[next]!.card.created_at) < at) {
      pushCard(shown[next]!.card, shown[next]!.state!);
      next += 1;
    }
    out.push({ kind: 'item', item });
  }
  for (; next < shown.length; next += 1) pushCard(shown[next]!.card, shown[next]!.state!);
  return out;
}

function time(at: string): number {
  const t = Date.parse(at);
  return Number.isNaN(t) ? 0 : t;
}
