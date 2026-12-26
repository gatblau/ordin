<script lang="ts">
  // Matrix (SM-RG-2, SM-RG-9): the elements of one core type against those of another, from one `matrix`
  // report. A cell joined by a relation prints its kinds in words, or the chosen field of the column's
  // element; a pair with no relation is blank and its name says so.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-9
  // spec: ordin-desktop/components/ScreensModule#SM-RG-10
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { CoreType, ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { matrixSections } from './register-document';
  import { CORE_TYPES, fieldWords, fieldsOf, kebab, kindWords, outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Named { id: string; name: string }
  interface Cell { row: string; column: string; kinds: string[]; value?: unknown }
  interface Props {
    handle: BackendHandle;
    tier: Tier;
    rows?: CoreType;
    columns?: CoreType;
    onopen?: (id: string, relatedTo: Named) => void;
  }
  let { handle, tier, rows = 'application', columns = 'business_capability', onopen }: Props = $props();
  // svelte-ignore state_referenced_locally
  let rowType = $state<CoreType>(rows);
  // svelte-ignore state_referenced_locally
  let columnType = $state<CoreType>(columns);
  /** None chosen is every kind the catalogue allows between the two types. */
  let kinds = $state<string[]>([]);
  let shows = $state('relation');
  let answer = $state<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);

  $effect(() => {
    let current = true;
    const params: Record<string, unknown> = { rows: rowType, columns: columnType, cell: shows };
    if (kinds.length > 0) params.kinds = [...kinds];
    void handle.call('register.report', { tier, key: 'matrix', params }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });

  // The kinds and the fields belong to the two types, so a new type starts from the defaults again.
  function chooseRows(type: CoreType): void {
    rowType = type;
    kinds = [];
  }
  function chooseColumns(type: CoreType): void {
    columnType = type;
    kinds = [];
    shows = 'relation';
  }

  /** With every kind ticked, or none, the matrix shows them all. */
  function chooseKind(kind: string, on: boolean): void {
    const next = on ? [...kinds, kind] : kinds.filter((k) => k !== kind);
    kinds = next.length === (cellFigure.kinds ?? []).length ? [] : next;
  }

  const valueOf = <T,>(key: string): Partial<T> => (answer?.figures.find((f) => f.key === key)?.value ?? {}) as Partial<T>;
  const rowItems = $derived(valueOf<{ elements: Named[] }>('rows').elements ?? []);
  const columnFigure = $derived(valueOf<{ elements: Named[]; extra_fields: { key: string; label: string }[] }>('columns'));
  const columnItems = $derived(columnFigure.elements ?? []);
  const cellFigure = $derived(valueOf<{ cells: Cell[]; kinds: string[]; truncated: boolean }>('cells'));
  const cells = $derived(new Map((cellFigure.cells ?? []).map((c) => [`${c.row}|${c.column}`, c])));
  const typeWords = (type: CoreType): string => t(`register-type-${kebab(type)}`);
  const words = (c: Cell): string => (shows === 'relation' ? kindWords(c.kinds) : (fieldWords(shows.replace('field:', ''), c.value) ?? t('register-matrix-no-value')));

  /** What **Save as PDF…** writes of this view. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  export const sections = () => matrixSections({
    title: t('register-matrix', { rows: typeWords(rowType), columns: typeWords(columnType) }), corner: typeWords(rowType), rows: rowItems, columns: columnItems,
    cell: (row, column) => {
      const c = cells.get(`${row}|${column}`);
      return c === undefined ? '' : words(c);
    },
  });
</script>

<section class="matrix" aria-labelledby="register-matrix-heading" data-widget="matrix">
  <WidgetHeader id="register-matrix-heading" title={t('register-matrix', { rows: typeWords(rowType), columns: typeWords(columnType) })} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label class="field">{t('register-matrix-rows')} <select name="rows" value={rowType} onchange={(e) => chooseRows(e.currentTarget.value as CoreType)}>{#each CORE_TYPES as c (c)}<option value={c}>{typeWords(c)}</option>{/each}</select></label>
      <label class="field">{t('register-matrix-columns')} <select name="columns" value={columnType} onchange={(e) => chooseColumns(e.currentTarget.value as CoreType)}>{#each CORE_TYPES as c (c)}<option value={c}>{typeWords(c)}</option>{/each}</select></label>
      <div class="field-like">
        <span class="field-name">{t('register-matrix-relations')}</span>
        <details class="choices" data-testid="relation-choices">
          <summary>{kinds.length === 0 ? t('register-matrix-all') : kindWords(kinds)}</summary>
          <div class="list">
            {#each cellFigure.kinds ?? [] as k (k)}<label><input type="checkbox" name="relations" value={k} checked={kinds.includes(k)} onchange={(e) => chooseKind(k, e.currentTarget.checked)} /> {kindWords([k])}</label>{/each}
          </div>
        </details>
      </div>
      <label class="field">{t('register-matrix-cell-shows')}
        <select name="cell" value={shows} onchange={(e) => (shows = e.currentTarget.value)}>
          <option value="relation">{t('register-matrix-relation')}</option>
          {#each fieldsOf(columnType) as f (f)}<option value="field:{f}">{t(`register-field-${kebab(f)}`)}</option>{/each}
          {#each columnFigure.extra_fields ?? [] as f (f.key)}<option value="field:extra.{f.key}">{f.label}</option>{/each}
        </select>
      </label>
      {#if answer?.truncated}<span class="truncated">{cellFigure.truncated ? t('register-matrix-first-cells') : t('register-matrix-first-rows')}</span>{/if}
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  {#if answer !== null && (rowItems.length === 0 || columnItems.length === 0)}
    <EmptyView message="register-matrix-empty" />
  {:else}
  <div class="scroll">
    <table>
      <thead><tr><td class="corner"></td>{#each columnItems as c (c.id)}<th scope="col">{c.name}</th>{/each}</tr></thead>
      <tbody>
        {#each rowItems as r (r.id)}
          <tr>
            <th scope="row">{r.name}</th>
            {#each columnItems as c (c.id)}
              {@const cell = cells.get(`${r.id}|${c.id}`)}
              {#if cell}
                <td class="on" data-row={r.id} data-column={c.id}><button type="button" class="cell" onclick={() => onopen?.(r.id, { id: c.id, name: c.name })}>{words(cell)}</button></td>
              {:else}
                <td data-row={r.id} data-column={c.id} aria-label={t('register-matrix-not-related')}></td>
              {/if}
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  {/if}
</section>

<style>
  .field-like {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .field-name {
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .choices {
    position: relative;
  }
  .choices summary {
    display: block;
    list-style: none;
    line-height: 34px;
    block-size: 36px;
    min-inline-size: 8rem;
    max-inline-size: 16rem;
    box-sizing: border-box;
    padding: 0 1.75rem 0 var(--space-sm);
    border: 1px solid var(--color-border-control);
    border-radius: var(--radius-md);
    background:
      linear-gradient(45deg, transparent 50%, currentColor 50%) right 0.85rem center / 5px 5px no-repeat,
      linear-gradient(-45deg, transparent 50%, currentColor 50%) right 0.55rem center / 5px 5px no-repeat,
      var(--color-background);
    font-size: 14px;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .choices summary::-webkit-details-marker {
    display: none;
  }
  .choices .list {
    position: absolute;
    z-index: 3;
    inset-block-start: calc(100% + 4px);
    display: flex;
    flex-direction: column;
    gap: var(--space-06);
    min-inline-size: 100%;
    padding: var(--space-sm);
    white-space: nowrap;
    font-size: 14px;
    background: var(--color-surface);
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-md);
  }
  /* The matrix has its own scroll, so its first row and first column stay in view. */
  .scroll {
    overflow: auto;
    max-block-size: max(24rem, calc(100dvh - 20rem));
    border: 1px solid var(--color-line-strong);
    border-radius: var(--radius-md);
  }
  table {
    inline-size: 100%;
    border-collapse: separate;
    border-spacing: 0;
    font-size: 14px;
  }
  th,
  td {
    border-block-end: 1px solid var(--color-line);
    border-inline-end: 1px solid var(--color-line);
    padding: var(--space-06) var(--space-sm);
    text-align: center;
    min-inline-size: 8rem;
  }
  tr > :last-child {
    border-inline-end: 0;
  }
  tbody tr:last-child > * {
    border-block-end: 0;
  }
  thead > tr > * {
    position: sticky;
    inset-block-start: 0;
    z-index: 1;
    background: var(--color-chip);
    vertical-align: bottom;
  }
  th[scope='row'],
  .corner {
    position: sticky;
    inset-inline-start: 0;
    text-align: start;
    background: var(--color-surface);
    min-inline-size: 12rem;
    font-weight: 500;
  }
  thead > tr > .corner {
    z-index: 2;
    background: var(--color-chip);
  }
  tbody tr:hover > th,
  tbody tr:hover > td:not(.on) {
    background: var(--color-background);
  }
  td.on {
    padding: 3px;
  }
  .cell {
    inline-size: 100%;
    min-height: 30px;
    padding: 2px var(--space-sm);
    border: 0;
    background: var(--color-accent-soft);
    color: var(--color-accent-ink);
    font-size: 13px;
    font-weight: 600;
  }
  .cell:hover {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }
</style>
