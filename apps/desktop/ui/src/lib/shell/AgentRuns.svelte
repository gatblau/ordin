<script lang="ts">
  // Agent runs at the top of the conversation (SM-WL-3): while the agent layout is on and the side panel is a
  // strip, one line per row of the open workspace's Running now (SM-RN-1, `home.view` with the workspace
  // filter), each with its state and **Open**. Nothing is drawn when there are no rows. It reads Home's rows and
  // never marks Home opened. HomeRow carries no count of changes waiting yet (G-WL-3), so the line shows the
  // state only.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-WL-3
  import { onMount } from 'svelte';

  import { t } from '../i18n/fluent';
  import type { HomeRow } from '../service-api/types.gen';
  import type { BackendState } from '../store/backend-state.svelte';
  import { HOME_REFRESH_EVENTS, HomeModel, rowKey, runStateLabelId } from '../views/home-model.svelte';
  import type { AppContext } from './context';
  import { openTarget } from './open-item';

  let { app, backend, workspaceId }: { app: AppContext; backend: BackendState; workspaceId: string } = $props();
  // svelte-ignore state_referenced_locally
  const model = new HomeModel(backend.handle, {
    openRow: (row: HomeRow) => openTarget(app, backend.id, row.workspace_id ?? null, row.opens),
    openHandover: () => undefined,
  });
  // svelte-ignore state_referenced_locally
  model.filter = workspaceId;
  const rows = $derived(model.view?.running ?? []);

  onMount(() => {
    void model.load();
    return backend.subscribe((env) => {
      if (HOME_REFRESH_EVENTS.has(env.kind)) void model.load();
    });
  });
</script>

{#if rows.length > 0}
  <ul class="agent-runs" aria-label={t('agent-runs-heading')}>
    {#each rows as row (rowKey(row))}
      {@const label = runStateLabelId(backend, row)}
      <li class="agent-run">
        <span class="line">{row.line}</span>
        {#if label !== null}<span class="state state-label">{t(label)}</span>{/if}
        <button type="button" class="small" onclick={() => void model.open(row)}>{t('agent-runs-open')}</button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .agent-runs {
    list-style: none;
    margin: 0;
    padding: var(--space-04) var(--space-06);
    display: flex;
    flex-direction: column;
    gap: var(--space-04);
    border-bottom: 1px solid var(--color-line);
  }
  .agent-run {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  .line {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
