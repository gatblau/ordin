<script lang="ts">
  // Element card (SM-RG-2): core fields, extra fields, lifecycle, relations, external links and where
  // each value came from; opens in a pane. "Show dependencies" is an action of the element, so it sits
  // in the card's ⋯ menu (UX-A14, SM-RG-7).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-2
  // spec: ordin-desktop/components/ScreensModule#SM-RG-7
  import { tick } from 'svelte';
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import type { ElementDetail, Provenance, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import { fieldWords, kebab, kindWords, outcome } from './register-model';
  import WidgetHeader from './WidgetHeader.svelte';

  interface Props {
    handle: BackendHandle;
    tier: Tier;
    id: string;
    /** The element whose relations to this one the card opens at (SM-RG-9). */
    relatedTo?: { id: string; name: string } | null;
    ondependencies?: (id: string, name: string) => void;
    /** Called once the card of `id` is drawn, at its full height. */
    ondrawn?: (id: string) => void;
  }
  let { handle, tier, id, relatedTo = null, ondependencies, ondrawn }: Props = $props();

  let detail = $state<ElementDetail | null>(null);
  /** The names of the elements one step away, by id. */
  let names = $state<Map<string, string>>(new Map());
  let error = $state<ServiceError | null>(null);
  let menuOpen = $state(false);

  async function load(): Promise<void> {
    const asked = id;
    // A relation holds only the ids of its ends, so the names come with the elements one step away.
    const [card, near] = await Promise.all([
      handle.call('register.get', { tier, id }),
      handle.call('register.neighbours', { tier, id, kinds: [], direction: 'both', depth: 1 }),
    ]);
    const got = outcome(card);
    names = new Map((outcome(near).value?.elements ?? []).map((n) => [n.element.id, n.element.name]));
    detail = got.value;
    error = got.error;
    await tick();
    ondrawn?.(asked);
  }
  $effect(() => {
    void id;
    void tier;
    void load();
  });

  const source = (p: Provenance): string =>
    p.source === 'connector' ? t('register-source-connector', { name: p.name }) : t(`register-source-${kebab(p.source)}`);
  const CORE = ['description', 'subtype', 'owner_note', 'criticality', 'radar_ring', 'radar_quadrant', 'radar_note',
    'maturity_current', 'maturity_target', 'maturity_assessed_on', 'maturity_note',
    'business_fit', 'technical_fit', 'fit_assessed_on', 'fit_note', 'start', 'end'] as const;
  const shown = (value: unknown): string => (typeof value === 'string' ? value : JSON.stringify(value));

  let related = $state<HTMLUListElement | null>(null);
  $effect(() => {
    if (relatedTo !== null && detail?.element.element.id === id) related?.querySelector<HTMLElement>('.related')?.focus();
  });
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
        {@const value = fieldWords(field, e[field])}
        {#if value !== null}
          <dt>{t(`register-field-${kebab(field)}`)}</dt>
          <dd>{value}</dd>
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
      <ul bind:this={related}>
        {#each detail.relations as r (r.relation.id)}
          {@const other = r.relation.from === e.id ? r.relation.to : r.relation.from}
          {@const chosen = other === relatedTo?.id}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex (only -1: a matrix cell moves the focus here) -->
          <li class:related={chosen} tabindex={chosen ? -1 : undefined}>{kindWords([r.relation.kind])} · {chosen ? relatedTo?.name : (names.get(other) ?? other)}</li>
        {/each}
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
    gap: var(--space-04) var(--space-md);
  }
  dt {
    color: var(--color-text-muted);
  }
  dd {
    margin: 0;
  }
  .related {
    background: var(--color-accent-soft);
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
    border: 1px solid var(--color-line);
    z-index: 2;
  }
</style>
