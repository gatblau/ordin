<script lang="ts">
  // **Copy from another register…** (SM-RG-52): elements, reference patterns and principles of one of the person's other
  // registers are ticked and copied together into the register of this workspace, all of them or none.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-52
  // spec: ordin-desktop/components/ScreensModule#SM-RG-43
  import { onMount, untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';

  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Copied, Pattern, PlanningOut, Principle, RegisterName } from '../../service-api/register.gen';
  import type { RegisterSummary, ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import SaveButtons from '../SaveButtons.svelte';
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
    onclose: () => void;
    /** The register copied from is gone: the registers are to be read again. */
    ongone: () => void;
    oncopied: (copied: Copied, from: string) => void;
  }
  let { handle, workspaceId, into, others, onclose, ongone, oncopied }: Props = $props();
  /** The most items copied at once. */
  const MOST = 100;
  // svelte-ignore state_referenced_locally
  let from = $state(others.length === 1 ? (others[0]?.id ?? '') : '');
  const elements = new SvelteSet<string>();
  const patterns = new SvelteSet<string>();
  const principles = new SvelteSet<string>();
  let error = $state<ServiceError | null>(null);
  let busy = $state(false);
  let heading = $state<HTMLElement | null>(null);
  /** Counts the times the lists are to be read again. */
  let stamp = $state(0);
  let found = $state.raw<Record<'pattern' | 'principle', PlanningOut[] | null>>({ pattern: null, principle: null });
  let unread = $state.raw<Record<'pattern' | 'principle', ServiceError | null>>({ pattern: null, principle: null });

  const theirs = $derived(from === '' ? null : registerAt(handle, { in: 'named', register: from }));
  const count = $derived(elements.size + patterns.size + principles.size);
  const room = $derived(MOST - count);

  onMount(() => heading?.focus());
  function choose(id: string): void {
    from = id;
    elements.clear();
    patterns.clear();
    principles.clear();
    error = null;
  }
  function tick(set: SvelteSet<string>, id: string, on: boolean): void {
    if (!on) set.delete(id);
    else if (count < MOST) set.add(id);
  }
  type Kind = 'pattern' | 'principle';
  const LISTS: Record<Kind, { title: string; empty: string; chosen: SvelteSet<string> }> = {
    pattern: { title: 'register-patterns', empty: 'register-copy-no-patterns', chosen: patterns },
    principle: { title: 'register-principles', empty: 'register-copy-no-principles', chosen: principles },
  };
  async function read(kind: Kind): Promise<void> {
    const asked = theirs;
    if (asked === null) return;
    const got = await planningOf(asked, 'local', kind);
    if (asked !== theirs) return;
    unread = { ...unread, [kind]: got.error };
    found = { ...found, [kind]: got.error === null ? got.items.sort((a, b) => nameOf(a).localeCompare(nameOf(b))) : null };
  }
  $effect(() => {
    void theirs;
    void stamp;
    untrack(() => {
      found = { pattern: null, principle: null };
      unread = { pattern: null, principle: null };
      void read('pattern');
      void read('principle');
    });
  });
  const nameOf = (p: PlanningOut): string => (p.record as Pattern | Principle).name;
  /** What else a row says: that a pattern is archived, or a principle's area and state. */
  function alsoOf({ record }: PlanningOut): string {
    if (record.kind === 'principle') return [t(`register-principle-area-${record.area ?? 'general'}`), t(`register-principle-state-${record.state ?? 'draft'}`)].join(' · ');
    return record.kind === 'pattern' && record.status === 'archived' ? t('register-status-archived') : '';
  }

  /** Unticks what the other register no longer holds. */
  async function keepWhatExists(): Promise<void> {
    const register = theirs;
    if (register === null) return;
    const gone = async (set: SvelteSet<string>, name: 'register.get' | 'register.get_planning'): Promise<void> => {
      await Promise.all([...set].map(async (id) => {
        if (outcome(await register.call(name, { tier: 'local', id })).error?.code === 'RGS_NOT_FOUND') set.delete(id);
      }));
    };
    await Promise.all([gone(elements, 'register.get'), gone(patterns, 'register.get_planning'), gone(principles, 'register.get_planning')]);
    stamp += 1;
  }
  async function copy(): Promise<void> {
    if (busy || count === 0) return;
    busy = true;
    const what = [...[...elements].map((element) => ({ element })), ...[...patterns].map((pattern) => ({ pattern })), ...[...principles].map((principle) => ({ principle }))];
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
{#snippet recordRows(kind: Kind)}
  {@const { title, empty, chosen } = LISTS[kind]}
  <section class="records" data-kind={kind} aria-labelledby="register-copy-{kind}">
    <h3 id="register-copy-{kind}">{t(title)}</h3>
    <ErrorLine error={unread[kind]} onretry={() => void read(kind)} />
    {#each found[kind] ?? [] as p (p.record.id)}
      {@const also = alsoOf(p)}
      <label data-id={p.record.id}><input type="checkbox" name={kind} aria-label={nameOf(p)} aria-describedby={also === '' ? undefined : `register-copy-also-${p.record.id}`} checked={chosen.has(p.record.id)} disabled={room <= 0 && !chosen.has(p.record.id)} onchange={(e) => tick(chosen, p.record.id, e.currentTarget.checked)} />
        <span>{nameOf(p)}{#if also !== ''}{' '}<small id="register-copy-also-{p.record.id}">{also}</small>{/if}</span></label>
    {:else}{#if found[kind] !== null}<EmptyView message={empty} how={null} />{/if}{/each}
  </section>
{/snippet}

<section class="copy-page" aria-labelledby="register-copy-heading" data-testid="copy-page">
  <div class="bar">
    <SaveButtons verb={t('register-copy-verb')} doing="" blocked={count === 0 || busy} onsave={copy} oncancel={onclose} />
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
    {@render elementRows()}
    {#each ['pattern', 'principle'] as const as kind (kind)}{@render recordRows(kind)}{/each}
  {/if}
</section>

<style>
  .copy-page,
  .records {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
  }
  .records {
    gap: var(--space-06);
  }
  .copy-page p,
  .records h3 {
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
  .records label {
    display: flex;
    gap: var(--space-sm);
    align-items: baseline;
  }
  small {
    color: var(--color-text-muted);
  }
</style>
