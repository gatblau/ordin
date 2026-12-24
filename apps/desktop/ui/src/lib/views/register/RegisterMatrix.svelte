<script lang="ts">
  // Matrix (SM-RG-2): two core types, one row per element of the first and one column per element of
  // the second; a cell says whether a relation joins them, in words as well as a mark.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { CoreType, ElementOut, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { CORE_TYPES, everything, kebab, outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  let { handle, tier, rows = 'application', columns = 'business_capability' }: { handle: BackendHandle; tier: Tier; rows?: CoreType; columns?: CoreType } = $props();
  // svelte-ignore state_referenced_locally
  let rowType = $state<CoreType>(rows);
  // svelte-ignore state_referenced_locally
  let columnType = $state<CoreType>(columns);
  let rowItems = $state<ElementOut[]>([]);
  let columnItems = $state<ElementOut[]>([]);
  let linked = $state(new Set<string>());
  let error = $state<ServiceError | null>(null);
  let revision = $state<number | null>(null);

  async function load(): Promise<void> {
    const r = outcome(await handle.call('register.search', { ...everything(tier), types: [rowType] }));
    const c = outcome(await handle.call('register.search', { ...everything(tier), types: [columnType] }));
    error = r.error ?? c.error;
    rowItems = r.value?.items ?? [];
    columnItems = c.value?.items ?? [];
    revision = rowItems[0]?.revision ?? null;
    const pairs = new Set<string>();
    for (const row of rowItems) {
      const n = outcome(await handle.call('register.neighbours', { tier, id: row.element.id, kinds: [], direction: 'both', depth: 1 }));
      for (const rel of n.value?.relations ?? []) pairs.add(`${row.element.id}|${rel.relation.from === row.element.id ? rel.relation.to : rel.relation.from}`);
    }
    linked = pairs;
  }
  $effect(() => {
    void rowType;
    void columnType;
    void load();
  });
</script>

<section class="matrix" aria-labelledby="register-matrix-heading" data-widget="matrix">
  <WidgetHeader id="register-matrix-heading" title={t('register-matrix', { rows: t(`register-type-${kebab(rowType)}`), columns: t(`register-type-${kebab(columnType)}`) })} {tier} {revision}>
    {#snippet controls()}
      <label>{t('register-matrix-rows')} <select bind:value={rowType}>{#each CORE_TYPES as c (c)}<option value={c}>{t(`register-type-${kebab(c)}`)}</option>{/each}</select></label>
      <label>{t('register-matrix-columns')} <select bind:value={columnType}>{#each CORE_TYPES as c (c)}<option value={c}>{t(`register-type-${kebab(c)}`)}</option>{/each}</select></label>
    {/snippet}
  </WidgetHeader>
  <ErrorLine {error} />
  <table>
    <thead><tr><th></th>{#each columnItems as c (c.element.id)}<th scope="col">{c.element.name}</th>{/each}</tr></thead>
    <tbody>
      {#each rowItems as r (r.element.id)}
        <tr>
          <th scope="row">{r.element.name}</th>
          {#each columnItems as c (c.element.id)}
            {@const on = linked.has(`${r.element.id}|${c.element.id}`)}
            <td class:on aria-label={on ? t('register-matrix-linked') : t('register-matrix-not-linked')}>{on ? '●' : ''}</td>
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
</section>
