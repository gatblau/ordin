<script lang="ts">
  // Element card (SM-RG-2): core fields, extra fields, lifecycle, relations, external links and where
  // each value came from; opens in a pane. "Show dependencies" is an action of the element, so it sits
  // in the card's ⋯ menu (UX-A14, SM-RG-7).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-7
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { ElementDetail, Provenance, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { kebab, outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    id: string;
    ondependencies?: (id: string, name: string) => void;
  }
  let { handle, tier, id, ondependencies }: Props = $props();

  let detail = $state<ElementDetail | null>(null);
  let error = $state<ServiceError | null>(null);
  let menuOpen = $state(false);

  async function load(): Promise<void> {
    const got = outcome(await handle.call('register.get', { tier, id }));
    detail = got.value;
    error = got.error;
  }
  $effect(() => {
    void id;
    void tier;
    void load();
  });

  const source = (p: Provenance): string =>
    p.source === 'connector' ? t('register-source-connector', { name: p.name }) : t(`register-source-${kebab(p.source)}`);
  const CORE = ['description', 'subtype', 'owner_note', 'criticality', 'radar_ring', 'radar_quadrant', 'radar_note',
    'maturity_current', 'maturity_target', 'maturity_assessed_on', 'maturity_note', 'start', 'end'] as const;
  const shown = (value: unknown): string => (typeof value === 'string' ? value : JSON.stringify(value));
</script>

<section class="element-card" aria-labelledby="register-card-heading" data-widget="element-card">
  {#if detail}
    {@const e = detail.element.element}
    <WidgetHeader id="register-card-heading" title={e.name} {tier} revision={detail.element.revision ?? null}>
      {#snippet controls()}
        <div class="menu-host">
          <button type="button" class="icon-button" aria-label={t('register-card-menu')} title={t('register-card-menu')} aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}><Icon name="more" /></button>
          {#if menuOpen}
            <div role="menu">
              <button type="button" role="menuitem" onclick={() => { menuOpen = false; ondependencies?.(e.id, e.name); }}>{t('register-show-dependencies')}</button>
            </div>
          {/if}
        </div>
      {/snippet}
    </WidgetHeader>
    <p class="hint">{t(`register-type-${kebab(e.core_type)}`)} · {t(`register-status-${kebab(e.status)}`)} · {t('register-card-provenance', { source: source(e.provenance ?? { source: 'local' }) })}</p>
    <h4>{t('register-card-fields')}</h4>
    <dl>
      {#each CORE as field (field)}
        {#if e[field] !== undefined && e[field] !== null && e[field] !== ''}
          <dt>{field}</dt>
          <dd>{shown(e[field])}</dd>
        {/if}
      {/each}
    </dl>
    {#if Object.keys(e.extra ?? {}).length > 0}
      <h4>{t('register-card-extra')}</h4>
      <dl>
        {#each Object.entries(e.extra ?? {}) as [key, value] (key)}
          <dt>{key}</dt>
          <dd>{shown(value.value)}</dd>
        {/each}
      </dl>
    {/if}
    {#if (e.lifecycle ?? []).length > 0}
      <h4>{t('register-card-lifecycle')}</h4>
      <ol class="phases">
        {#each e.lifecycle ?? [] as p (p.phase)}<li>{t(`register-phase-${kebab(p.phase)}`)} {p.start}</li>{/each}
      </ol>
    {/if}
    {#if detail.relations.length > 0}
      <h4>{t('register-card-relations')}</h4>
      <ul>
        {#each detail.relations as r (r.relation.id)}<li>{r.relation.kind} · {r.relation.from === e.id ? r.relation.to : r.relation.from}</li>{/each}
      </ul>
    {/if}
    {#if (e.external_links ?? []).length > 0}
      <h4>{t('register-card-links')}</h4>
      <ul>
        {#each e.external_links ?? [] as l (l.connector + l.scope)}<li>{l.connector} · {l.external_id}</li>{/each}
      </ul>
    {/if}
  {/if}
  <ErrorLine {error} onretry={() => void load()} />
</section>

<style>
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-xs) var(--space-md);
  }
  dt {
    color: var(--color-text-muted);
  }
  dd {
    margin: 0;
  }
  .hint {
    color: var(--color-text-muted);
  }
  .menu-host {
    position: relative;
  }
  [role='menu'] {
    position: absolute;
    right: 0;
    background: var(--color-surface);
    border: 1px solid var(--color-border);
    z-index: 2;
  }
</style>
