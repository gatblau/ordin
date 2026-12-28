<script lang="ts">
  // Overlap heat map (SM-RG-14): where the landscape does the same thing more than once. **Technologies**
  // sets the capabilities against the technology families; a cell counts the different components of that
  // family used by the applications supporting the capability. **Applications**
  // counts the applications supporting each capability and names them. Both are drawn alike: the same field,
  // words, colours and order, and every capability with something behind it. Two or more is an overlap.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-62
  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  import { t } from '../../i18n/fluent';
  import type { ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import ModelSelect from './ModelSelect.svelte';
  import { overlapSections } from './register-document';
  import { models, outcome, treeOrder, within, type RegisterHandle } from './register-model';
  import { landscapeBoxes, overlapCapabilities, overlapCells, overlapColumns } from './view-layouts';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, onopen }: { handle: RegisterHandle; tier: Tier; onopen?: (id: string) => void } = $props();
  let shows = $state<'technology' | 'application'>('technology');
  let model = $state('');
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);
  let chosen = $state<{ row: string; column: string | null } | null>(null);

  $effect(() => {
    let current = true;
    answer = null;
    chosen = null;
    void handle.call('register.report', shows === 'technology' ? { tier, key: 'technology_overlap', params: {} } : { tier, key: 'landscape', params: { colour_by: 'application_count' } }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });

  const boxes = $derived(shows === 'application' ? landscapeBoxes(answer) : []);
  const every = $derived(shows === 'technology' ? overlapCapabilities(answer) : boxes);
  const cells = $derived(overlapCells(answer));
  const at = $derived(new Map(cells.map((c) => [`${c.row}|${c.column ?? ''}`, c])));
  /** Only the capabilities with a component behind them; an empty row says nothing about overlap. */
  const rows = $derived(treeOrder(within(every, model)).map((r) => r.item).filter((c) => cells.some((x) => x.row === c.id)));
  const columns = $derived(overlapColumns(answer));
  /** 1 is one technology; 2, 3 and 4 or more are drawn hotter. */
  const heat = (count: number): number => Math.min(count, 4);
  const open = $derived(chosen === null ? null : (at.get(`${chosen.row}|${chosen.column ?? ''}`) ?? null));
  const supported = $derived(treeOrder(within(boxes, model)).map((r) => r.item).filter((b) => b.applications.length > 0));

  /** What **Save as PDF…** writes of this view. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  export const sections = () => overlapSections(shows === 'technology' ? { rows, columns, count: (row, column) => at.get(`${row}|${column ?? ''}`)?.count ?? 0 } : { supported });
</script>

<section class="overlap" aria-labelledby="register-overlap-heading" data-widget="overlap-map">
  <WidgetHeader id="register-overlap-heading" title={t('register-overlap')} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <ModelSelect options={models(every)} bind:value={model} />
      <label class="field">{t('register-overlap-of')} <select name="shows" value={shows} onchange={(e) => (shows = e.currentTarget.value as typeof shows)}><option value="technology">{t('register-overlap-technologies')}</option><option value="application">{t('register-overlap-applications')}</option></select></label>
      {#if answer?.truncated}<span class="truncated">{t('register-overlap-truncated')}</span>{/if}
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#snippet reading(words: string)}
    <p class="hint">{t(words)}</p>
    <ul class="keys" aria-label={t('register-overlap-of')}>
      {#each [1, 2, 3, 4] as n (n)}<li><span class="swatch heat-{n}"></span>{t('register-overlap-key', { count: n })}</li>{/each}
    </ul>
  {/snippet}
  {#if answer !== null && shows === 'technology'}
    {#if rows.length === 0}
      <EmptyView message="register-overlap-empty" how="register-overlap-how" />
    {:else}
      {@render reading('register-overlap-read')}
      <div class="scroll">
        <table>
          <thead><tr><td class="corner"></td>{#each columns as c (c.id ?? '')}<th scope="col">{c.name}</th>{/each}</tr></thead>
          <tbody>
            {#each rows as r (r.id)}
              <tr>
                <th scope="row"><button type="button" class="link" onclick={() => onopen?.(r.id)}>{r.name}</button></th>
                {#each columns as c (c.id ?? '')}
                  {@const cell = at.get(`${r.id}|${c.id ?? ''}`)}
                  {#if cell}
                    <td><button type="button" class="cell heat-{heat(cell.count)}" data-row={r.id} data-column={c.id ?? ''} aria-pressed={chosen?.row === r.id && chosen.column === c.id} aria-label={t('register-overlap-cell', { count: cell.count, capability: r.name, family: c.name })} onclick={() => (chosen = { row: r.id, column: c.id })}>{cell.count}</button></td>
                  {:else}<td aria-label={t('register-overlap-nothing')}></td>{/if}
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <div class="detail" aria-live="polite">
        {#if open !== null}
          <h4>{rows.find((r) => r.id === open.row)?.name} · {columns.find((c) => c.id === open.column)?.name}</h4>
          <ul class="chips">{#each open.components as c (c.id)}<li><button type="button" class="chip" data-id={c.id} onclick={() => onopen?.(c.id)}>{c.name}</button></li>{/each}</ul>
        {/if}
      </div>
    {/if}
  {:else if answer !== null}
    {#if supported.length === 0}
      <EmptyView message="register-overlap-applications-empty" how="register-overlap-how" />
    {:else}
      {@render reading('register-overlap-read-applications')}
      <div class="scroll">
        <table>
          <thead><tr><td class="corner"></td><th scope="col">{t('register-doc-number')}</th><th scope="col" class="names">{t('register-overlap-applications')}</th></tr></thead>
          <tbody>
            {#each supported as r (r.id)}
              <tr data-id={r.id}>
                <th scope="row"><button type="button" class="link" onclick={() => onopen?.(r.id)}>{r.name}</button></th>
                <td><span class="cell heat-{heat(r.applications.length)}">{r.applications.length}</span></td>
                <td class="names"><ul class="chips">{#each r.applications as a (a.id)}<li><button type="button" class="chip" data-id={a.id} onclick={() => onopen?.(a.id)}>{a.name}</button></li>{/each}</ul></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  {/if}
</section>

<style>
  .hint {
    margin: 0;
    font-size: 14px;
    color: var(--color-text-muted);
  }
  .keys,
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: 13px;
  }
  .keys li {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  .swatch {
    inline-size: 22px;
    block-size: 14px;
    border-radius: 3px;
    border: 1px solid var(--color-border-control);
  }
  .scroll {
    overflow: auto;
    max-block-size: max(24rem, calc(100dvh - 22rem));
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-md);
  }
  table {
    inline-size: 100%;
    border-collapse: separate;
    border-spacing: 3px;
    font-size: 14px;
  }
  th,
  td {
    min-inline-size: 7rem;
    text-align: center;
    padding: 0;
  }
  thead > tr > * {
    position: sticky;
    inset-block-start: 0;
    z-index: 1;
    padding: var(--space-sm);
    background: var(--color-surface);
    vertical-align: bottom;
  }
  th[scope='row'],
  .corner {
    position: sticky;
    inset-inline-start: 0;
    min-inline-size: 13rem;
    text-align: start;
    padding: var(--space-04) var(--space-sm);
    background: var(--color-surface);
    font-weight: 500;
  }
  thead > tr > .corner {
    z-index: 2;
  }
  td {
    background: var(--color-background);
    border-radius: 4px;
  }
  .cell {
    inline-size: 100%;
    min-height: 40px;
    border: 0;
    border-radius: 4px;
    font-weight: 700;
    font-size: 16px;
  }
  .cell[aria-pressed='true'],
  .cell:hover {
    outline: 3px solid var(--color-accent);
    outline-offset: -1px;
  }
  .heat-1,
  .cell.heat-1 { background: color-mix(in srgb, var(--chart-3) 18%, var(--color-surface)); color: var(--color-text); }
  .heat-2,
  .cell.heat-2 { background: color-mix(in srgb, var(--chart-2) 28%, var(--color-surface)); color: var(--color-text); }
  .heat-3,
  .cell.heat-3 { background: color-mix(in srgb, var(--chart-2) 52%, var(--color-surface)); color: var(--color-text); }
  .heat-4,
  .cell.heat-4 { background: var(--color-danger); color: var(--color-on-status); }
  .detail h4 {
    margin: 0 0 var(--space-06);
  }
  .chip {
    min-height: 28px;
    padding: 1px var(--space-14);
    font-size: 13px;
    border-radius: 999px;
    background: var(--color-chip);
    border-color: var(--color-line-strong);
  }
  span.cell {
    display: flex;
    align-items: center;
    justify-content: center;
  }
  span.cell:hover {
    outline: none;
  }
  .names {
    inline-size: 60%;
    text-align: start;
  }
  td.names {
    padding: var(--space-04) var(--space-sm);
  }
</style>
