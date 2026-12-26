<script lang="ts">
  // Adds a relation to an element from its card (SM-RG-13): the kind, worded from this element's side, then
  // the other element. Only the kinds the register accepts for the element's type are offered.
  //
  // With a `kind`, as from an initiative on the roadmap, only that kind is offered and it is filled in.
  //
  // The form is not always drawn beside the menu that opened it, so it brings itself into view and takes the
  // focus: on the roadmap it stands above the chart, which can be scrolled far past it.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  // spec: ordin-desktop/components/ScreensModule#SM-RG-25
  import { onMount } from 'svelte';

  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Element } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  // spec: ordin-desktop/components/ScreensModule#SM-IB-1
  import SaveButtons from '../SaveButtons.svelte';
  import { elementsOf, kebab, kindWords, outcome, RELATIONS } from './register-model';

  let { handle, element, kind = null, onclose, onsaved }: { handle: BackendHandle; element: Pick<Element, 'id' | 'name' | 'core_type'>; kind?: string | null; onclose: () => void; onsaved: () => void } = $props();

  // One way per direction: between two of the same type a relation can run either way.
  const ways = $derived(RELATIONS.flatMap(([k, from, to]) => (kind !== null && k !== kind ? [] : [
    ...(from === element.core_type ? [{ key: `out.${k}.${to}`, kind: k, out: true, other: to }] : []),
    ...(to === element.core_type && kind === null ? [{ key: `in.${k}.${from}`, kind: k, out: false, other: from }] : []),
  ])));
  // svelte-ignore state_referenced_locally
  let chosen = $state(kind === null ? '' : (ways[0]?.key ?? ''));
  let other = $state('');
  let others = $state<Element[]>([]);
  let error = $state<ServiceError | null>(null);
  let form = $state<HTMLFormElement | null>(null);
  onMount(() => {
    form?.scrollIntoView?.({ block: 'center' });
    form?.querySelector<HTMLElement>(kind === null ? '[data-field="kind"]' : '[data-field="other"]')?.focus({ preventScroll: true });
  });
  const way = $derived(ways.find((w) => w.key === chosen) ?? null);
  // The one that ends first is named from its own side too: "A – Has to end before – Initiative".
  const wordsOf = (w: (typeof ways)[number]): string => w.kind === 'waits_for' && !w.out ? t('register-relation-out', { kind: t('register-relation-ends-before'), type: t(`register-type-${kebab(w.other)}`), name: element.name }) :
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

<form bind:this={form} class="relation-form" data-testid="relation-form" aria-label={t('register-add-relation')}>
  <label>{t('register-relation-kind')} <select data-field="kind" value={chosen} onchange={(e) => (chosen = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#each ways as w (w.key)}<option value={w.key}>{wordsOf(w)}</option>{/each}</select></label>
  <label>{t('register-relation-other')} <select data-field="other" disabled={way === null} value={other} onchange={(e) => (other = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#each others as o (o.id)}<option value={o.id}>{o.name}</option>{/each}</select></label>
  <ErrorLine {error} />
  <div class="actions">
    <SaveButtons small main={false} verb={t('register-form-save')} blocked={other === ''} onsave={add} oncancel={onclose} />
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
