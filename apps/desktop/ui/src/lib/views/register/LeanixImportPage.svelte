<script lang="ts">
  // **Import from LeanIX…** (SM-CI-1 to SM-CI-5, SM-CI-7): which kinds of items to bring in, how far the read
  // is, and what importing would do, before anything is written. What both sides changed keeps the person's
  // value, and what is gone from LeanIX or was deleted here stays as it is, unless the person chooses otherwise.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-CI-1
  // spec: ordin-desktop/components/ScreensModule#SM-CI-2
  // spec: ordin-desktop/components/ScreensModule#SM-CI-3
  // spec: ordin-desktop/components/ScreensModule#SM-CI-4
  // spec: ordin-desktop/components/ScreensModule#SM-CI-5
  // spec: ordin-desktop/components/ScreensModule#SM-CI-7
  import { onMount, tick } from 'svelte';

  import { i18n, t } from '../../i18n/fluent';
  import type { ConnectorRefusal, LinkedItem, NotBrought } from '../../service-api/register.gen';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import SaveButtons from '../SaveButtons.svelte';
  import { conflictKey, type LeanixImportModel, type Ticks } from './leanix-import.svelte';
  import type { Entry } from './planning-model';
  import PlanningMenu from './PlanningMenu.svelte';
  import { codeWords, kebab, sourceFieldLabel, sourceValue } from './register-model';

  interface Props {
    model: LeanixImportModel;
    /** The name of the register it goes into. */
    register: string;
    /** Whether the register is shared with a team. */
    connected: boolean;
    /** Whether Ordin sends the changes to the team by itself. */
    inStep: boolean;
    onsettings: () => void;
    onclose: () => void;
    onimported: (words: string) => void;
  }
  let { model, register, connected, inStep, onsettings, onclose, onimported }: Props = $props();
  let heading = $state<HTMLElement | null>(null);
  let asking = $state(false);

  onMount(() => {
    heading?.focus();
    if (model.phase === 'choosing') void model.load();
  });
  // The button that was pressed is gone with its step, so the focus goes to the heading of the next one.
  // svelte-ignore state_referenced_locally
  let drawn = model.phase;
  $effect(() => {
    if (model.phase === drawn) return;
    drawn = model.phase;
    void tick().then(() => heading?.focus());
  });

  // What is deleted is counted again with each tick, so the number is known before the person is asked.
  $effect(() => void model.countLinks());

  const preview = $derived(model.phase === 'preview' ? (model.read?.preview ?? null) : null);
  /** The page's own button does what the refusal asks for, so the line has none. */
  const refusal = $derived(model.error === null || model.barred !== null ? null : { code: model.error.code, message: model.error.message });
  const typesWords = $derived(model.progress === null ? null : t(`register-leanix-types-${kebab(model.progress.core_type)}`));
  const leaving = $derived(model.leaving);
  const leavingWords = $derived(
    t('register-leanix-deletes', {
      items: new Intl.ListFormat(i18n.locale, { type: 'conjunction' }).format([
        ...(leaving.items > 0 ? [t('register-leanix-count-items', { count: leaving.items })] : []),
        ...(leaving.links > 0 ? [t('register-leanix-count-links', { count: leaving.links })] : []),
      ]),
    }),
  );
  const forAll = $derived<Entry[]>([
    { label: 'register-leanix-theirs-all', run: () => model.takeAll(true) },
    { label: 'register-leanix-mine-all', run: () => model.takeAll(false) },
  ]);

  /** What did not come in: a line for each, and one for all the kinds of links. */
  const notBrought = $derived.by((): string[] => {
    const all = model.read?.not_brought ?? [];
    const isLinks = (n: NotBrought): boolean => n.why === 'relation_has_no_place';
    const links = all.filter(isLinks).length;
    return [
      ...all.filter((n) => !isLinks(n)).map((n) => t(`register-leanix-not-${kebab(n.why)}`, { name: n.name, count: n.count })),
      ...(links > 0 ? [t('register-leanix-not-relations', { count: links })] : []),
    ];
  });
  const refusedBy = $derived.by((): { reason: string; count: number }[] => {
    const by = new Map<string, number>();
    for (const r of (preview?.refused ?? []) satisfies ConnectorRefusal[]) by.set(r.reason, (by.get(r.reason) ?? 0) + 1);
    return [...by].map(([reason, count]) => ({ reason, count }));
  });
  const leftOut = $derived(notBrought.length + refusedBy.length + (preview?.same_name ?? 0));

  function press(): void {
    if (model.count === 0) onclose();
    else if (leaving.items + leaving.links > 0) asking = true;
    else void run();
  }
  async function run(): Promise<void> {
    asking = false;
    const words = await model.apply();
    if (words !== null) onimported(words);
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && !asking && !e.defaultPrevented) onclose(); }} />

{#snippet first(shown: number, total: number)}
  {#if total > shown}<p class="hint">{t('register-leanix-first', { shown, total })}</p>{/if}
{/snippet}
{#snippet ticked(items: LinkedItem[], ticks: Ticks, name: string)}
  <ul class="ticks">
    {#each items as item (item.id)}<li><label><input type="checkbox" {name} value={item.id} checked={ticks.has(item.id)} disabled={ticks.all} onchange={(e) => ticks.tick(item.id, e.currentTarget.checked)} /> {item.item_kind === 'relation' ? t('register-leanix-link', { name: item.name }) : item.name}</label></li>{/each}
  </ul>
{/snippet}

<section class="leanix-import" aria-labelledby="register-leanix-heading" data-testid="leanix-import" data-phase={model.phase}>
  <div class="bar">
    {#if model.phase === 'reading'}
      <button type="button" data-default="true" onclick={() => void model.stop()}>{t('register-leanix-stop')}</button>
    {:else if preview !== null && model.count === 0}
      <!-- Nothing would change, so there is nothing to cancel. -->
      <SaveButtons verb={t('register-leanix-done')} onsave={press} blocked={model.applying} />
    {:else if preview !== null}
      <button type="button" data-default="true" disabled={model.applying || model.along === null} onclick={press}>{t('register-import-verb', { count: model.count })}</button>
    {:else if model.barred !== null}
      <button type="button" data-default="true" onclick={onsettings}>{t('register-leanix-settings')}</button>
    {:else}
      <button type="button" data-default="true" disabled={model.choices === null || model.types.size === 0} onclick={() => void model.start()}>{t('register-leanix-read')}</button>
    {/if}
    {#if preview === null || model.count > 0 || model.phase === 'reading'}<button type="button" disabled={model.applying} onclick={onclose}>{t('register-form-cancel')}</button>{/if}
    <div>
      <h3 id="register-leanix-heading" bind:this={heading} tabindex="-1">{t('register-leanix-title')}</h3>
      <p class="hint">{t('register-import-into', { register })}</p>
    </div>
  </div>
  <ErrorLine error={refusal} />
  <!-- Said once for each kind; the numbers beside it change every second. -->
  <p class="visually-hidden" role="status">{model.phase === 'reading' && typesWords !== null ? t('register-leanix-reading-types', { types: typesWords }) : ''}</p>

  {#if model.phase === 'reading'}
    <p data-testid="leanix-progress">{model.progress === null || typesWords === null ? t('register-leanix-starting') : model.progress.total === 0 ? t('register-leanix-reading-types', { types: typesWords }) : t('register-leanix-reading', { types: typesWords, read: model.progress.read, total: model.progress.total })}</p>
  {:else if preview !== null}
    <p class="counts">{t('register-import-counts', { added: preview.added, changed: preview.changed, same: preview.same })}</p>
    {#if connected && model.count > 0}<p class="hint" data-testid="leanix-team">{t(inStep ? 'register-leanix-in-step' : 'register-delete-team')}</p>{/if}

    {#if preview.conflicts_total > 0}
      <section aria-labelledby="leanix-both" data-part="both">
        <div class="part"><h4 id="leanix-both">{t('register-leanix-both')}</h4><PlanningMenu name={t('register-leanix-both')} entries={forAll} /></div>
        <p class="hint">{t('register-leanix-both-hint')}</p>
        {@render first(preview.conflicts.length, preview.conflicts_total)}
        {#each preview.conflicts as c (conflictKey(c))}
          {@const theirs = model.theirs.has(conflictKey(c))}
          <fieldset>
            <legend>{c.name} · {sourceFieldLabel(c.field)}</legend>
            <label><input type="radio" name={conflictKey(c)} value="mine" checked={!theirs} onchange={() => model.take(c, false)} /> <span class="value">{t('register-conflict-mine', { value: sourceValue(c.field, c.mine) })}</span></label>
            <label><input type="radio" name={conflictKey(c)} value="theirs" checked={theirs} onchange={() => model.take(c, true)} /> <span class="value">{t('register-leanix-theirs', { value: sourceValue(c.field, c.theirs) })}</span></label>
          </fieldset>
        {/each}
      </section>
    {/if}

    {#if preview.gone_elements + preview.gone_relations > 0}
      <section aria-labelledby="leanix-gone" data-part="gone">
        <h4 id="leanix-gone">{t('register-leanix-gone')}</h4>
        <p class="hint">{t('register-leanix-gone-hint')} {t('register-leanix-gone-access')}</p>
        {@render first(preview.gone.length, preview.gone_elements + preview.gone_relations)}
        <label><input type="checkbox" name="gone-all" bind:checked={model.gone.all} /> {t('register-leanix-gone-all')}</label>
        {@render ticked(preview.gone, model.gone, 'gone')}
      </section>
    {/if}

    {#if preview.deleted_here_total > 0}
      <section aria-labelledby="leanix-deleted" data-part="deleted">
        <h4 id="leanix-deleted">{t('register-leanix-deleted')}</h4>
        <p class="hint">{t('register-leanix-deleted-hint')}</p>
        {@render first(preview.deleted_here.length, preview.deleted_here_total)}
        <label><input type="checkbox" name="deleted-all" bind:checked={model.back.all} /> {t('register-leanix-deleted-all')}</label>
        {@render ticked(preview.deleted_here, model.back, 'deleted')}
      </section>
    {/if}

    {#if preview.added + preview.changed > 0}
      <details data-part="rows">
        <summary>{t('register-leanix-rows')}</summary>
        {@render first(preview.rows.length, preview.added + preview.changed)}
        <ul>{#each preview.rows as r (r.id)}<li>{r.name} · {t(r.change === 'added' ? 'register-import-new' : 'register-import-changed')}</li>{/each}</ul>
      </details>
    {/if}

    {#if leftOut > 0}
      <details data-part="not">
        <summary>{t('register-leanix-not')}</summary>
        {#if preview.same_name > 0}<p>{t('register-leanix-same-name', { count: preview.same_name })}</p>{/if}
        <ul>
          {#each notBrought as line, n (n)}<li>{line}</li>{/each}
          {#each refusedBy as r (r.reason)}<li>{t('register-leanix-count-items', { count: r.count })}: {codeWords(r.reason)}</li>{/each}
        </ul>
        {@render first(preview.refused.length, preview.refused_total)}
      </details>
    {/if}
  {:else if model.barred !== null}
    <p role="alert" data-testid="leanix-barred">{model.barred}</p>
  {:else if model.choices !== null}
    <p>{t('register-leanix-what', { workspace: model.choices.workspace ?? '', register })}</p>
    <fieldset class="types">
      <legend>{t('register-leanix-which')}</legend>
      {#each model.choices.types as c (c.core_type)}<label><input type="checkbox" name="type" value={c.core_type} checked={model.types.has(c.core_type)} onchange={(e) => model.choose(c.core_type, e.currentTarget.checked)} /> {t(`register-type-${kebab(c.core_type)}`)}</label>{/each}
    </fieldset>
  {/if}
</section>

{#if asking}
  <ConfirmDialog title={t('register-leanix-ask', { count: model.count })} body={leavingWords} verb={t('register-import-verb', { count: model.count })} initialFocus="cancel" onconfirm={() => void run()} oncancel={() => (asking = false)} />
{/if}

<style>
  .leanix-import,
  .leanix-import section {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  .leanix-import {
    gap: var(--space-md);
  }
  .leanix-import :is(p, h3, h4, ul) {
    margin: 0;
  }
  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm);
    align-items: center;
  }
  .bar h3:focus {
    outline: none;
  }
  .part {
    display: flex;
    align-items: center;
    gap: var(--space-sm);
  }
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
    margin: 0;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
    min-inline-size: 0;
  }
  .types {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 14rem), 1fr));
  }
  .value {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  .ticks {
    list-style: none;
    padding: 0;
  }
  .leanix-import ul {
    max-block-size: 16rem;
    overflow: auto;
  }
  .hint {
    color: var(--color-text-muted);
  }
  .counts {
    font-weight: 600;
  }
</style>
