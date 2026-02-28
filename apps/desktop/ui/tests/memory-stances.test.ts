// A fact reads as one sentence (ScreensModule.md SM-STN-1 to SM-STN-5, plan 13 Phase 13): stance,
// subject, link word, value, with no `·` or dash; the Stances section of Kinds of fact.
import { beforeAll, describe, expect, it, vi } from 'vitest';

import * as wiring from '../src/lib/backend/wiring';
import { stripIsolates, t as rawT } from '../src/lib/i18n/fluent';
import { MemoryController, namesAStatedPosition } from '../src/lib/views/fixed/memory-controller.svelte';
import { AgentNames, factSentence, tripleLine } from '../src/lib/views/fixed/facts';
import FactLine from '../src/lib/views/fixed/FactLine.svelte';
import { err, ok, settle } from './support/fake-backend';
import { html, loadWindowCatalogue } from './support/ssr';
import { backendWith, text, WS } from './fixed-support';
import { thingId, uid } from './support/ids';

beforeAll(loadWindowCatalogue);
const t = (id: string, args?: Record<string, string | number>) => stripIsolates(rawT(id, args));
const plain = (markup: string): string => stripIsolates(text(markup)).replace(/\s+/g, ' ').trim();

const SUBJECT = { id: thingId('easy'), name: 'making the correct way the easy way' };
const commitment = {
  subject: SUBJECT,
  predicate: { key: 'oftenUsing', label: 'often using' },
  object: { kind: 'text', value: 'the simplest, most boring solution' },
  stance: { key: 'commitTo', label: 'commit to' },
};
const goal = {
  subject: { id: thingId('goal'), name: 'Manchester zero carbon goal' },
  predicate: { key: 'targetYear', label: 'target year' },
  object: { kind: 'number', value: '2038' },
};
const fact = (id: string, triple: unknown) => ({
  id: uid(id), statement: `Statement ${id}`, kind: 'known', true_from: '2026-01-10T00:00:00Z', written_at: '2026-01-10T00:00:00Z',
  came_from: { kind: 'person' }, fading: false, may_be_out_of_date: false, needs_check: false, triple,
});
// `text` reads each tag as a space, so the full stop after the value's tag is joined back.
const claimOf = (out: string): string => plain(out.match(/<p class="statement claim[^"]*">([\s\S]*?)<\/p>/)?.[1] ?? '').replace(/ \.$/, '.');

const stance = (key: string, label: string, fact_count: number) => ({ key, label, fact_count, added_by: { kind: 'ordin' } });

async function controller(setup: Parameters<typeof backendWith>[0] = {}) {
  vi.spyOn(wiring, 'heldWrites').mockResolvedValue({ kind: 'not_wired' });
  vi.spyOn(wiring, 'citationsToConfirm').mockResolvedValue({ kind: 'not_wired' });
  const b = await backendWith({ ...setup, setup: (tr) => { tr.on('agents.list', ok([])); tr.on('memory.list', ok({ items: [], next_cursor: null })); setup.setup?.(tr); } });
  return { ...b, c: new MemoryController(b.handle, WS) };
}

describe('SM-STN-1 — a fact reads as one sentence', () => {
  const names = new AgentNames();

  it('Happy path — a fact with a stance', () => {
    const out = html(FactLine, { fact: fact('s', commitment), names, onopenthing: () => undefined });
    expect(claimOf(out)).toBe('Commit to making the correct way the easy way often using the simplest, most boring solution.');
    expect(claimOf(out)).not.toMatch(/[·–—]/);
    // The value is drawn in semibold.
    expect(out).toMatch(/<b class="value[^"]*">(<!--[^>]*-->)*the simplest, most boring solution(<!--[^>]*-->)*<\/b>/);
    expect(stripIsolates(out)).toContain('aria-label="Commit to making the correct way the easy way often using the simplest, most boring solution."');
  });

  it('Happy path — a fact without a stance starts with its subject, in upper case for display only', () => {
    const out = html(FactLine, { fact: fact('g', goal), names, onopenthing: () => undefined });
    expect(claimOf(out)).toBe('Manchester zero carbon goal target year 2038.');
    const lower = { ...goal, subject: { id: thingId('kestrel'), name: 'kestrel' } };
    expect(claimOf(html(FactLine, { fact: fact('k', lower), names, onopenthing: () => undefined }))).toBe('Kestrel target year 2038.');
  });

  it('Edge — a value that ends in a full stop gets no second one', () => {
    const ends = { ...goal, object: { kind: 'text', value: 'Done.' } };
    expect(factSentence(ends as never)).toBe('Manchester zero carbon goal target year Done.');
  });

  it('Edge — a fact about the centre drops its subject: <Stance> <link word> <value>.', () => {
    expect(factSentence(commitment as never, true)).toBe('Commit to often using the simplest, most boring solution.');
    expect(factSentence(goal as never, true)).toBe('Target year 2038.');
  });

  it('SM-STN-3 — an older note draws its statement as before', () => {
    expect(tripleLine({ triple: null, statement: 'An older note' } as never)).toBe('An older note');
    expect(tripleLine({ triple: commitment, statement: 'x' } as never)).toBe(
      'Commit to making the correct way the easy way often using the simplest, most boring solution.',
    );
  });
});

describe('SM-STN-4 — stances that look alike', () => {
  const vocabulary = {
    terms: [],
    stances: [stance('relyOn', 'rely on', 4), stance('relyingOn', 'relying on', 1)],
    alike: [['relyOn', 'relyingOn']],
  };

  it('Happy path — Merge sends memory.merge_stance with the stance with fewer facts as key', async () => {
    const { c, transport } = await controller({
      setup: (tr) => {
        tr.on('memory.vocabulary', ok(vocabulary));
        tr.on('memory.merge_stance', ok(stance('relyOn', 'rely on', 5)));
      },
    });
    await c.loadWords();
    expect(c.stances.map((s) => s.label)).toEqual(['rely on', 'relying on']);
    expect(c.alike).toEqual([['relyOn', 'relyingOn']]);
    expect(t('memory-stances-alike', { a: c.stanceLabel('relyOn'), b: c.stanceLabel('relyingOn') })).toBe('“rely on” and “relying on” look alike. Merge them?');
    await c.mergeStances('relyOn', 'relyingOn');
    expect(transport.sentOf('memory.merge_stance')[0]?.input).toEqual({ workspace_id: WS, key: 'relyingOn', into: 'relyOn' });
    await settle();
    expect(c.announcer.text).toBe(t('memory-stances-merged'));
    expect(transport.sentOf('memory.vocabulary')).toHaveLength(2);
  });

  it('Not alike sends memory.stances_not_alike and reads the vocabulary again', async () => {
    const { c, transport } = await controller({
      setup: (tr) => {
        tr.on('memory.vocabulary', ok(vocabulary));
        tr.on('memory.stances_not_alike', ok({}));
      },
    });
    await c.loadWords();
    await c.stancesNotAlike('relyOn', 'relyingOn');
    expect(transport.sentOf('memory.stances_not_alike')[0]?.input).toEqual({ workspace_id: WS, a: 'relyOn', b: 'relyingOn' });
    expect(transport.sentOf('memory.vocabulary')).toHaveLength(2);
  });

  it('Error case — the stance is gone: its sentence is shown and the vocabulary is read again', async () => {
    const { c, transport } = await controller({
      setup: (tr) => {
        tr.on('memory.vocabulary', ok(vocabulary));
        tr.on('memory.merge_stance', err('MEM_STANCE_UNKNOWN', 'That stance is not in this memory.'));
      },
    });
    await c.loadWords();
    await c.mergeStances('relyOn', 'relyingOn');
    expect(c.errorOn('stances')?.code).toBe('MEM_STANCE_UNKNOWN');
    expect(transport.sentOf('memory.vocabulary')).toHaveLength(2);
  });

  it('the messages read as the spec says', () => {
    expect(t('memory-stances-title')).toBe('Stances');
    expect(t('memory-stances-merge')).toBe('Merge');
    expect(t('memory-stances-not-alike')).toBe('Not alike');
    expect(t('memory-stances-merged')).toBe('Stances merged.');
  });
});

describe('SM-STN-5 — a link word that is a stated position', () => {
  it('names the words MEM-ST-6 names, singular or with a final s', () => {
    for (const label of ['commitment', 'Preferences', 'rule', 'policy', 'requirements']) expect(namesAStatedPosition(label), label).toBe(true);
    for (const label of ['often using', 'decision date', 'target year']) expect(namesAStatedPosition(label), label).toBe(false);
    expect(t('memory-word-a-stance')).toBe('A stated position, not a kind of fact. Use Merge into… to move these facts to a better kind.');
  });
});
