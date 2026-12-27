<script lang="ts">
  // Element list (SM-RG-2): a sortable, filterable table with draft-state badges. A report figure's
  // drill-down opens it with the figure's request.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  import { t } from '../../i18n/fluent';
  import type { ElementOut, SearchRequest, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import EmptyView from './EmptyView.svelte';
  import { everything, kebab, outcome, type RegisterHandle } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: RegisterHandle;
    tier: Tier;
    request?: SearchRequest;
    onopen?: (item: ElementOut) => void;
    /** The chosen elements: given, each row has a tick box. */
    ticked?: ReadonlySet<string>;
    ontick?: (id: string, on: boolean) => void;
    /** How many more may be chosen. */
    room?: number;
    /** The message for a register without an element, where none can be added. */
    empty?: string;
  }
  let { handle, tier, request, onopen, ticked, ontick, room = Infinity, empty }: Props = $props();

  type Column = 'name' | 'core_type' | 'status' | 'state';
  let items = $state<ElementOut[]>([]);
  let next = $state<string | null>(null);
  let error = $state<ServiceError | null>(null);
  let filter = $state('');
  let sortBy = $state<Column>('name');

  const base = $derived<SearchRequest>({ ...(request ?? everything(tier)), tier });

  async function load(cursor: string | null): Promise<void> {
    const ask: SearchRequest = { ...base, ...(filter.trim() !== '' ? { text: filter.trim() } : {}), ...(cursor !== null ? { cursor } : {}) };
    const { value, error: e } = outcome(await handle.call('register.search', ask));
    error = e;
    if (value === null) return;
    items = cursor === null ? value.items : [...items, ...value.items];
    next = value.next_cursor ?? null;
  }

  $effect(() => {
    void base;
    void load(null);
  });

  const key = (i: ElementOut, c: Column): string =>
    c === 'state' ? (i.meta?.state ?? '') : c === 'name' ? i.element.name.toLowerCase() : String(i.element[c]);
  const sorted = $derived([...items].sort((a, b) => key(a, sortBy).localeCompare(key(b, sortBy))));
  const unticked = $derived(sorted.filter((i) => ticked?.has(i.element.id) !== true).length);
  const COLUMNS: readonly { id: Column; label: string }[] = [
    { id: 'name', label: 'register-col-name' },
    { id: 'core_type', label: 'register-col-type' },
    { id: 'status', label: 'register-col-status' },
    { id: 'state', label: 'register-col-state' },
  ];
</script>

<section class="element-list" aria-labelledby="register-list-heading" data-widget="element-list">
  <WidgetHeader id="register-list-heading" title={t('register-list')} {tier} revision={items[0]?.revision ?? null}>
    {#snippet controls()}
      <input type="search" aria-label={t('register-filter')} placeholder={t('register-filter')} bind:value={filter} onchange={() => void load(null)} />
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} onretry={() => void load(null)} />
  {#if sorted.length === 0 && error === null}
    <EmptyView message={filter.trim() === '' ? (empty ?? 'register-empty') : 'register-empty'} how={empty === undefined ? undefined : null} />
  {:else}
    <table>
      <thead>
        <tr>
          {#if ticked !== undefined}<th><input type="checkbox" aria-label={t('register-delete-all-shown')} checked={unticked === 0} disabled={unticked > room} onchange={(e) => { for (const i of sorted) ontick?.(i.element.id, e.currentTarget.checked); }} /></th>{/if}
          {#each COLUMNS as c (c.id)}
            <th aria-sort={sortBy === c.id ? 'ascending' : 'none'}>
              <button type="button" class="link" aria-label={t('register-sort', { column: t(c.label) })} onclick={() => (sortBy = c.id)}>{t(c.label)}</button>
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each sorted as item (item.element.id)}
          <tr data-id={item.element.id}>
            {#if ticked !== undefined}
              <td><input type="checkbox" name="chosen" aria-label={item.element.name} checked={ticked.has(item.element.id)} disabled={room <= 0 && !ticked.has(item.element.id)} onchange={(e) => ontick?.(item.element.id, e.currentTarget.checked)} /></td>
              <td>{item.element.name}</td>
            {:else}<td><button type="button" class="link" onclick={() => onopen?.(item)}>{item.element.name}</button></td>{/if}
            <td>{t(`register-type-${kebab(item.element.core_type)}`)}</td>
            <td>{t(`register-status-${kebab(item.element.status)}`)}</td>
            <td>{#if item.meta}<span class="badge state-{item.meta.state}">{t(`register-state-${kebab(item.meta.state)}`)}</span>{/if}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if next !== null}<button type="button" onclick={() => void load(next)}>{t('register-more')}</button>{/if}
  {/if}
</section>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
  }
  tbody tr:hover {
    background: var(--color-background);
  }
  th,
  td {
    border-block-end: 1px solid var(--color-line);
    text-align: start;
    padding: var(--space-04) var(--space-sm);
  }
  .badge {
    border: 1px solid var(--color-line);
    border-radius: var(--radius-sm);
    padding: 0 var(--space-04);
  }
</style>
