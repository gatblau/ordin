<script lang="ts">
  // **Delete…** (SM-RG-28): chosen items, whole kinds or everything, with the numbers of what would go, a
  // way to export first, and a confirmation with the same numbers. For everything the person also types
  // the number of items. The register deletes only what it counted, so a changed count comes back here.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-28
  // spec: ordin-desktop/components/ScreensModule#SM-RG-53
  import { onMount } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';

  import { t } from '../../i18n/fluent';
  import type { CoreType, DeleteCount, DeleteWhat, ReportAnswer } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import ElementList from './ElementList.svelte';
  import ExportForm from './ExportForm.svelte';
  import { planningOf } from './planning-model';
  import { countWords, kebab, outcome, type RegisterHandle } from './register-model';
  import { inventoryOf } from './view-layouts';

  interface Props {
    handle: RegisterHandle;
    /** Whether a team is connected: its register stays as it is until a publish. */
    connected: boolean;
    /** Whether Ordin sends the deletions to the team by itself. */
    inStep?: boolean;
    /** The register's name. */
    register: string;
    onclose: () => void;
    ondeleted: (words: string) => void;
  }
  let { handle, connected, inStep = false, register, onclose, ondeleted }: Props = $props();

  /** The most items one deletion names. */
  const IDS_MAX = 2_000;
  type Scope = DeleteWhat['scope'];
  const SCOPES: readonly Scope[] = ['items', 'kinds', 'everything'];
  /** The planning records that are deleted as whole kinds, beside the types of element. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-43
  const PLANS = ['targets', 'patterns', 'principles'] as const;
  let scope = $state<Scope>('items');
  const ids = new SvelteSet<string>();
  const kinds = new SvelteSet<string>();
  let inventory = $state.raw<ReportAnswer | null>(null);
  let plans = $state({ targets: 0, patterns: 0, principles: 0 });
  let count = $state.raw<DeleteCount | null>(null);
  let error = $state<ServiceError | null>(null);
  let stale = $state(false);
  let asking = $state(false);
  let busy = $state(false);
  let typed = $state('');
  /** The export stands on this page, so that what was chosen here is still chosen after it. */
  let exporting = $state(false);
  let exported = $state('');
  let heading = $state<HTMLElement | null>(null);

  const groups = $derived(inventoryOf(inventory).groups);
  const rows = $derived([
    ...groups.flatMap((g) => g.cards.map((c) => ({ key: c.type as string, words: t(`register-type-${kebab(c.type)}`), count: c.active + c.archived }))),
    ...PLANS.filter((k) => plans[k] > 0).map((k) => ({ key: k as string, words: t(`register-${k}`), count: plans[k] })),
  ]);
  const what = $derived.by((): DeleteWhat | null => {
    if (scope === 'everything') return { scope };
    if (scope === 'items') return ids.size === 0 || ids.size > IDS_MAX ? null : { scope, ids: [...ids] };
    if (kinds.size === 0) return null;
    return { scope, types: [...kinds].filter((k) => !(PLANS as readonly string[]).includes(k)) as CoreType[], targets: kinds.has('targets'), patterns: kinds.has('patterns'), principles: kinds.has('principles') };
  });
  const total = $derived(count === null ? 0 : count.elements + count.relations + count.planning + count.fields);

  onMount(() => {
    heading?.focus();
    void readKinds();
  });
  async function readKinds(): Promise<void> {
    const [report, targets, patterns, principles] = await Promise.all([handle.call('register.report', { tier: 'local', key: 'inventory', params: {} }), planningOf(handle, 'local', 'target'), planningOf(handle, 'local', 'pattern'), planningOf(handle, 'local', 'principle')]);
    const got = outcome(report);
    inventory = got.value;
    plans = { targets: targets.items.length, patterns: patterns.items.length, principles: principles.items.length };
    error = got.error ?? targets.error ?? patterns.error ?? principles.error;
  }

  let asked = 0;
  async function recount(of: DeleteWhat | null): Promise<void> {
    const mine = ++asked;
    count = null;
    if (of === null) return;
    const got = outcome(await handle.call('register.count_deletion', { what: of }));
    if (mine !== asked) return;
    count = got.value;
    if (got.error !== null) error = got.error;
  }
  $effect(() => {
    stale = false;
    error = null;
    void recount(what);
  });

  async function remove(): Promise<void> {
    if (what === null || count === null || busy) return;
    busy = true;
    const expect = count;
    const got = outcome(await handle.call('register.delete_many', { what, expect }));
    busy = false;
    asking = false;
    if (got.value !== null) return ondeleted(t('register-delete-done', { count: total }));
    if (got.error?.code !== 'RGS_VERSION_STALE') {
      error = got.error;
      return;
    }
    stale = true;
    await Promise.all([recount(what), readKinds()]);
  }
  function ask(): void {
    typed = '';
    asking = true;
  }
  const tick = (set: SvelteSet<string>, key: string, on: boolean): void => void (on ? set.add(key) : set.delete(key));
</script>

<svelte:window onkeydown={(e) => { if (e.key !== 'Escape' || asking || e.defaultPrevented) return; if (exporting) exporting = false; else onclose(); }} />

<section class="delete-page" aria-labelledby="register-delete-heading" data-testid="delete-page">
  <div class="bar">
    <button type="button" class="danger" disabled={total === 0 || busy} onclick={ask}>{t('register-delete-verb', { count: total })}</button>
    <button type="button" onclick={onclose}>{t('register-form-cancel')}</button>
    <h3 id="register-delete-heading" bind:this={heading} tabindex="-1">{t('register-delete-title', { register })}</h3>
  </div>
  <ErrorLine {error} />
  <fieldset>
    <legend>{t('register-delete-which')}</legend>
    {#each SCOPES as s (s)}<label><input type="radio" name="scope" value={s} bind:group={scope} /> {t(`register-delete-scope-${s}`)}</label>{/each}
  </fieldset>
  <div class="count" role="status">
    {#if stale}<p>{t('register-delete-stale')}</p>{/if}
    {#if count !== null}<p><strong>{countWords(count)}</strong></p>
    {:else if scope === 'items' && ids.size > IDS_MAX}<p>{t('register-delete-too-many')}</p>
    {:else if what === null}<p>{t('register-delete-choose')}</p>{/if}
  </div>
  {#if connected}<p class="hint">{t(inStep ? 'register-delete-team-in-step' : 'register-delete-team')}</p>{/if}
  {#if exporting}<ExportForm {handle} {register} tier="local" onclose={() => (exporting = false)} onsaved={(words) => { exported = words; exporting = false; }} />
  {:else}<p><button type="button" onclick={() => (exporting = true)}>{t('register-delete-export')}</button> <span role="status">{exported}</span></p>{/if}
  {#if scope === 'items'}
    <ElementList {handle} tier="local" ticked={ids} ontick={(id, on) => tick(ids, id, on)} />
  {:else if scope === 'kinds'}
    <ul class="kinds">
      {#each rows as r (r.key)}<li><label><input type="checkbox" name="kind" value={r.key} checked={kinds.has(r.key)} onchange={(e) => tick(kinds, r.key, e.currentTarget.checked)} /> {r.words} · {r.count}</label></li>{/each}
    </ul>
  {/if}
</section>

{#if asking && count !== null}
  <ConfirmDialog
    title={t('register-delete-ask-many', { count: total, register })} body={countWords(count)} verb={t('register-delete-verb', { count: total })} initialFocus="cancel"
    blocked={busy || (scope === 'everything' && typed.trim() !== String(total))} onconfirm={() => void remove()} oncancel={() => (asking = false)}
  >
    {#if connected}<p>{t(inStep ? 'register-delete-team-in-step' : 'register-delete-team')}</p>{/if}
    {#if scope === 'everything'}<label class="typed">{t('register-delete-type', { count: String(total) })} <input type="text" inputmode="numeric" autocomplete="off" bind:value={typed} /></label>{/if}
  </ConfirmDialog>
{/if}

<style>
  .delete-page {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  .delete-page p {
    margin: 0;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    align-items: center;
  }
  .bar h3 {
    margin: 0 0 0 var(--space-sm);
  }
  .bar h3:focus {
    outline: none;
  }
  fieldset {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-md);
    margin: 0;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
  }
  .hint {
    color: var(--color-text-muted);
  }
  .kinds {
    list-style: none;
    margin: 0;
    padding: 0;
  }
</style>
