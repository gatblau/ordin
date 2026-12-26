<script lang="ts">
  // Adds a relation to an element from its card (SM-RG-13): the kind, worded from this element's side, then
  // the other element. Only the kinds the register accepts for the element's type are offered.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Element } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { elementsOf, kebab, kindWords, outcome, RELATIONS } from './register-model';

  let { handle, element, onclose, onsaved }: { handle: BackendHandle; element: Element; onclose: () => void; onsaved: () => void } = $props();

  // One way per direction: between two of the same type a relation can run either way.
  const ways = $derived(RELATIONS.flatMap(([kind, from, to]) => [
    ...(from === element.core_type ? [{ key: `out.${kind}.${to}`, kind, out: true, other: to }] : []),
    ...(to === element.core_type ? [{ key: `in.${kind}.${from}`, kind, out: false, other: from }] : []),
  ]));
  let chosen = $state('');
  let other = $state('');
  let others = $state<Element[]>([]);
  let error = $state<ServiceError | null>(null);
  const way = $derived(ways.find((w) => w.key === chosen) ?? null);
  const wordsOf = (w: (typeof ways)[number]): string =>
    t(w.out ? 'register-relation-out' : 'register-relation-in', { kind: kindWords([w.kind]), type: t(`register-type-${kebab(w.other)}`), name: element.name });

  $effect(() => {
    const asked = way;
    other = '';
    others = [];
    if (asked === null) return;
    void elementsOf(handle, 'local', [asked.other]).then((got) => {
      if (asked !== way) return;
      others = got.items.filter((e) => e.id !== element.id);
      error = got.error;
    });
  });
  async function add(): Promise<void> {
    if (way === null || other === '') return;
    const [from, to] = way.out ? [element.id, other] : [other, element.id];
    const got = outcome(await handle.call('register.upsert_relation', { relation: { kind: way.kind, from, to } }));
    error = got.error;
    if (got.value !== null) onsaved();
  }
</script>

<form class="relation-form" data-testid="relation-form" aria-label={t('register-add-relation')} onsubmit={(e) => { e.preventDefault(); void add(); }}>
  <label>{t('register-relation-kind')} <select data-field="kind" value={chosen} onchange={(e) => (chosen = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#each ways as w (w.key)}<option value={w.key}>{wordsOf(w)}</option>{/each}</select></label>
  <label>{t('register-relation-other')} <select data-field="other" disabled={way === null} value={other} onchange={(e) => (other = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#each others as o (o.id)}<option value={o.id}>{o.name}</option>{/each}</select></label>
  <ErrorLine {error} />
  <div class="actions">
    <button type="submit" class="small" disabled={other === ''}>{t('register-relation-save')}</button>
    <button type="button" class="small" onclick={onclose}>{t('register-form-cancel')}</button>
  </div>
</form>

<style>
  .relation-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    padding: var(--space-sm);
    border-radius: var(--radius-md);
    background: var(--color-chip);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
  }
  .actions {
    display: flex;
    gap: var(--space-sm);
  }
</style>
