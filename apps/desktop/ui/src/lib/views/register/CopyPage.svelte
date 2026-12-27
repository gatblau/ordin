<script lang="ts">
  // **Copy from another register…** (SM-RG-52): elements and reference patterns of one of the person's other
  // registers are ticked and copied together into the register of this workspace, all of them or none.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  import { onMount } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';

  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Copied, Pattern, PlanningOut, RegisterName, RegisterSummary } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import ElementList from './ElementList.svelte';
  import EmptyView from './EmptyView.svelte';
  import { planningOf } from './planning-model';
  import { outcome, registerAt } from './register-model';

  interface Props {
    handle: BackendHandle;
    workspaceId: string;
    /** The register of the workspace, which is copied into. */
    into: RegisterName;
    /** The person's other registers. */
    others: RegisterSummary[];
    /** Whether the patterns stand before the elements. */
    patternsFirst: boolean;
    onclose: () => void;
    /** The register copied from is gone: the registers are to be read again. */
    ongone: () => void;
    oncopied: (copied: Copied, from: string) => void;
  }
  let { handle, workspaceId, into, others, patternsFirst, onclose, ongone, oncopied }: Props = $props();
  /** The most items copied at once. */
  const MOST = 100;
  // svelte-ignore state_referenced_locally
  let from = $state(others.length === 1 ? (others[0]?.id ?? '') : '');
  const elements = new SvelteSet<string>();
  const patterns = new SvelteSet<string>();
  let error = $state<ServiceError | null>(null);
  let busy = $state(false);
  let heading = $state<HTMLElement | null>(null);
  /** Counts the times the lists are to be read again. */
  let stamp = $state(0);
  let found = $state.raw<PlanningOut[] | null>(null);
  let unread = $state<ServiceError | null>(null);

  const theirs = $derived(from === '' ? null : registerAt(handle, { in: 'named', register: from }));
  const count = $derived(elements.size + patterns.size);
  const room = $derived(MOST - count);

  onMount(() => heading?.focus());
  function choose(id: string): void {
    from = id;
    elements.clear();
    patterns.clear();
    error = null;
  }
  function tick(set: SvelteSet<string>, id: string, on: boolean): void {
    if (!on) set.delete(id);
    else if (count < MOST) set.add(id);
  }
  async function readPatterns(): Promise<void> {
    const asked = theirs;
    if (asked === null) return;
    const got = await planningOf(asked, 'local', 'pattern');
    if (asked !== theirs) return;
    unread = got.error;
    found = got.error === null ? got.items.sort((a, b) => nameOf(a).localeCompare(nameOf(b))) : null;
  }
  $effect(() => {
    void theirs;
    void stamp;
    found = null;
    unread = null;
    void readPatterns();
  });
  const nameOf = (p: PlanningOut): string => (p.record as Pattern).name;

  /** Unticks what the other register no longer holds. */
  async function keepWhatExists(): Promise<void> {
    const register = theirs;
    if (register === null) return;
    const gone = async (set: SvelteSet<string>, name: 'register.get' | 'register.get_planning'): Promise<void> => {
      await Promise.all([...set].map(async (id) => {
        if (outcome(await register.call(name, { tier: 'local', id })).error?.code === 'RGS_NOT_FOUND') set.delete(id);
      }));
    };
    await Promise.all([gone(elements, 'register.get'), gone(patterns, 'register.get_planning')]);
    stamp += 1;
  }
  async function copy(): Promise<void> {
    if (busy || count === 0) return;
    busy = true;
    const what = [...[...elements].map((element) => ({ element })), ...[...patterns].map((pattern) => ({ pattern }))];
    const got = outcome(await handle.call('register.copy', { workspace_id: workspaceId, from, what }));
    if (got.value !== null) return oncopied(got.value, others.find((r) => r.id === from)?.name ?? '');
    if (got.error?.code === 'RGS_NOT_FOUND') await keepWhatExists();
    if (got.error?.code === 'RGS_REGISTER_UNKNOWN') {
      choose('');
      ongone();
    }
    error = got.error;
    busy = false;
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && !e.defaultPrevented) onclose(); }} />

{#snippet elementRows()}
  {#if theirs !== null}{#key stamp}<ElementList handle={theirs} tier="local" ticked={elements} ontick={(id, on) => tick(elements, id, on)} {room} empty="register-copy-no-elements" />{/key}{/if}
{/snippet}
{#snippet patternRows()}
  <section class="patterns" aria-labelledby="register-copy-patterns">
    <h3 id="register-copy-patterns">{t('register-patterns')}</h3>
    <ErrorLine error={unread} onretry={() => void readPatterns()} />
    {#if found !== null}
      {#each found as p (p.record.id)}
        <label data-id={p.record.id}><input type="checkbox" name="pattern" aria-label={nameOf(p)} checked={patterns.has(p.record.id)} disabled={room <= 0 && !patterns.has(p.record.id)} onchange={(e) => tick(patterns, p.record.id, e.currentTarget.checked)} />
          <span>{nameOf(p)}{#if (p.record as Pattern).status === 'archived'}{' '}<small>{t('register-status-archived')}</small>{/if}</span></label>
      {:else}<EmptyView message="register-copy-no-patterns" how={null} />{/each}
    {/if}
  </section>
{/snippet}

<section class="copy-page" aria-labelledby="register-copy-heading" data-testid="copy-page">
  <div class="bar">
    <button type="button" data-default="true" disabled={count === 0 || busy} onclick={() => void copy()}>{t('register-copy-verb')}</button>
    <button type="button" onclick={onclose}>{t('register-form-cancel')}</button>
    <h3 id="register-copy-heading" bind:this={heading} tabindex="-1">{t('register-copy-title', { register: into.name })}</h3>
  </div>
  <ErrorLine {error} />
  <label class="from">{t('register-copy-from')}
    <select name="from" value={from} disabled={busy} onchange={(e) => choose(e.currentTarget.value)}>
      {#if from === ''}<option value="">{t('register-copy-choose')}</option>{/if}
      {#each others as r (r.id)}<option value={r.id}>{r.name}</option>{/each}
    </select>
  </label>
  <p role="status">{t('register-copy-chosen', { count, register: into.name })}{#if room <= 0}{' '}{t('register-copy-most')}{/if}</p>
  {#if theirs !== null}
    {#if patternsFirst}{@render patternRows()}{@render elementRows()}{:else}{@render elementRows()}{@render patternRows()}{/if}
  {/if}
</section>

<style>
  .copy-page,
  .patterns {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  .patterns {
    gap: var(--space-06);
  }
  .copy-page p,
  .patterns h3 {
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
  .from {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
  }
  .patterns label {
    display: flex;
    gap: var(--space-sm);
    align-items: baseline;
  }
  small {
    color: var(--color-text-muted);
  }
</style>
