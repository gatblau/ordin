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

  const valueOf = <T,>(key: string): Partial<T> => (answer?.figures.find((f) => f.key === key)?.value ?? {}) as Partial<T>;
  const rowItems = $derived(valueOf<{ elements: Named[] }>('rows').elements ?? []);
  const columnFigure = $derived(valueOf<{ elements: Named[]; extra_fields: { key: string; label: string }[] }>('columns'));
  const columnItems = $derived(columnFigure.elements ?? []);
  const cellFigure = $derived(valueOf<{ cells: Cell[]; kinds: string[]; truncated: boolean }>('cells'));
  const cells = $derived(new Map((cellFigure.cells ?? []).map((c) => [`${c.row}|${c.column}`, c])));
  const typeWords = (type: CoreType): string => t(`register-type-${kebab(type)}`);
  const words = (c: Cell): string => (shows === 'relation' ? kindWords(c.kinds) : (fieldWords(shows.replace('field:', ''), c.value) ?? t('register-matrix-no-value')));
</script>

<section class="matrix" aria-labelledby="register-matrix-heading" data-widget="matrix">
  <WidgetHeader id="register-matrix-heading" title={t('register-matrix', { rows: typeWords(rowType), columns: typeWords(columnType) })} {tier} revision={answer?.revision ?? null}>
    {#snippet controls()}
      <label>{t('register-matrix-rows')} <select name="rows" value={rowType} onchange={(e) => chooseRows(e.currentTarget.value as CoreType)}>{#each CORE_TYPES as c (c)}<option value={c}>{typeWords(c)}</option>{/each}</select></label>
      <label>{t('register-matrix-columns')} <select name="columns" value={columnType} onchange={(e) => chooseColumns(e.currentTarget.value as CoreType)}>{#each CORE_TYPES as c (c)}<option value={c}>{typeWords(c)}</option>{/each}</select></label>
      <label>{t('register-matrix-relations')} <select name="relations" multiple onchange={(e) => (kinds = Array.from(e.currentTarget.selectedOptions, (o) => o.value))}>{#each cellFigure.kinds ?? [] as k (k)}<option value={k} selected={kinds.includes(k)}>{kindWords([k])}</option>{/each}</select></label>
      <label>{t('register-matrix-cell-shows')}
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
  <div class="scroll">
    <table>
      <thead><tr><td></td>{#each columnItems as c (c.id)}<th scope="col">{c.name}</th>{/each}</tr></thead>
      <tbody>
        {#each rowItems as r (r.id)}
          <tr>
            <th scope="row">{r.name}</th>
            {#each columnItems as c (c.id)}
              {@const cell = cells.get(`${r.id}|${c.id}`)}
              {#if cell}
                <td class="on" data-row={r.id} data-column={c.id}><button type="button" class="link" onclick={() => onopen?.(r.id, { id: c.id, name: c.name })}>{words(cell)}</button></td>
              {:else}
                <td data-row={r.id} data-column={c.id} aria-label={t('register-matrix-not-related')}></td>
              {/if}
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>

<style>
  .scroll {
    overflow: auto;
    max-height: 32rem;
  }
  th,
  td {
    border: 1px solid var(--color-line);
    padding: var(--space-04);
    text-align: left;
  }
  .on {
    background: var(--color-accent-soft);
  }
  .on button {
    display: block;
    max-width: 16rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
