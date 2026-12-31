<script lang="ts">
  // Adds or changes one element of the person's draft (SM-RG-13). It fills the centre with **Save** and
  // **Cancel** at the top left (UX-A59) and holds the fields of the element's own kind. A save sends the
  // whole element with the version it was read at, so fields the form does not show are kept and a change
  // made meanwhile is refused, never overwritten.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-13
  // spec: ordin-desktop/components/ScreensModule#SM-RG-27
  // spec: ordin-desktop/components/ScreensModule#SM-RG-50
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { CoreType, Element, ExtraFieldDecl, ExtraValue } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  // spec: ordin-desktop/components/ScreensModule#SM-IB-1
  import SaveButtons from '../SaveButtons.svelte';
  import { CORE_TYPES, CRITICALITIES, elementsOf, FITS, kebab, LEVELS, outcome, PHASES, QUADRANTS, RINGS, within, type RegisterHandle } from './register-model';

  interface Props {
    handle: RegisterHandle;
    /** The element to change; absent to add one. */
    id?: string | null;
    type?: CoreType;
    /** What a new element is called to begin with, and whether its type is settled: one a target proposes. */
    name?: string;
    typeFixed?: boolean;
    /** The register's name, which the title of a new one says. */
    register: string;
    onclose: () => void;
    onsaved: (id: string) => void;
  }
  let { handle, id = null, type = 'application', name: called = '', typeFixed = false, register, onclose, onsaved }: Props = $props();

  // svelte-ignore state_referenced_locally
  let core_type = $state<CoreType>(type);
  /** The text of every plain field, by its name in the register; empty is no value. */
  // svelte-ignore state_referenced_locally
  let text = $state<Record<string, string>>({ status: 'active', criticality: 'none', name: called });
  let phases = $state<Record<string, string>>({});
  let tags = $state('');
  let extra = $state<Record<string, string>>({});
  let original = $state<Element | null>(null);
  let version = $state<number | null>(null);
  let declarations = $state<ExtraFieldDecl[]>([]);
  let siblings = $state<Element[]>([]);
  // svelte-ignore state_referenced_locally
  let ready = $state(id === null);
  let saving = $state(false);
  let error = $state<ServiceError | null>(null);
  let nameBox = $state<HTMLInputElement | null>(null);

  const TEXT = ['name', 'description', 'status', 'subtype', 'owner_note', 'criticality', 'parent'];
  const OWN: Partial<Record<CoreType, string[]>> = {
    application: ['business_fit', 'technical_fit', 'fit_assessed_on', 'fit_note'],
    it_component: ['radar_ring', 'radar_quadrant', 'radar_note'],
    business_capability: ['maturity_current', 'maturity_target', 'maturity_assessed_on', 'maturity_note'],
    initiative: ['start', 'end'],
    objective: ['start', 'end'],
  };
  const GROUP: Partial<Record<CoreType, string>> = {
    application: 'register-portfolio', it_component: 'register-radar', business_capability: 'register-maturity', initiative: 'register-roadmap', objective: 'register-roadmap',
  };
  /** The choices of a field that has fixed ones: each value with the message that words it. */
  const choicesOf = (field: string): [string, string][] => {
    if (field.startsWith('maturity_') && !field.endsWith('_on') && !field.endsWith('_note')) return LEVELS.map((l) => [l, `register-maturity-${kebab(l)}`]);
    if (field === 'business_fit' || field === 'technical_fit') return FITS.map((f) => [f, `register-fit-${f}`]);
    if (field === 'radar_ring') return RINGS.map((r) => [r, `register-ring-${r}`]);
    if (field === 'radar_quadrant') return QUADRANTS.map((q) => [q, `register-quadrant-${kebab(q)}`]);
    return [];
  };
  const isDate = (field: string): boolean => field.endsWith('_on') || field === 'start' || field === 'end';
  const hasParent = $derived(core_type === 'business_capability' || core_type === 'organisation');
  /** An element is never offered itself or anything under it as its parent. */
  const parents = $derived.by(() => {
    if (id === null) return siblings;
    const under = new Set(within(siblings.map((s) => ({ id: s.id, parent: s.parent ?? null })), id).map((s) => s.id));
    return siblings.filter((s) => !under.has(s.id));
  });
  const declared = $derived(declarations.filter((d) => d.core_type === core_type));

  onMount(async () => {
    declarations = outcome(await handle.call('register.declarations', {})).value ?? [];
    if (id !== null) {
      const got = outcome(await handle.call('register.get', { tier: 'local', id }));
      error = got.error;
      if (got.value === null) return;
      const e = got.value.element.element;
      const fields = e as unknown as Record<string, unknown>;
      original = e;
      version = got.value.element.meta?.version ?? null;
      core_type = e.core_type;
      text = Object.fromEntries([...TEXT, ...(OWN[e.core_type] ?? [])].map((f) => [f, typeof fields[f] === 'string' && !(f.startsWith('radar_') && fields[f] === 'none') ? (fields[f] as string) : '']));
      phases = Object.fromEntries((e.lifecycle ?? []).map((p) => [p.phase, p.start]));
      tags = (e.tags ?? []).join(', ');
      extra = Object.fromEntries(Object.entries(e.extra ?? {}).map(([k, v]) => [k, String(v.value)]));
      ready = true;
    }
    queueMicrotask(() => nameBox?.focus());
  });
  $effect(() => {
    if (!hasParent) return;
    const asked = core_type;
    void elementsOf(handle, 'local', [asked]).then((got) => {
      if (asked === core_type) siblings = got.items;
    });
  });

  function extraValue(d: ExtraFieldDecl, raw: string): ExtraValue {
    if (d.kind === 'number') return { kind: 'number', value: Number(raw) };
    if (d.kind === 'boolean') return { kind: 'boolean', value: raw === 'true' };
    return { kind: d.kind, value: raw } as ExtraValue;
  }
  async function save(): Promise<void> {
    if (saving) return;
    saving = true;
    const own = new Set(OWN[core_type] ?? []);
    const element: Record<string, unknown> = { ...(original ?? {}), core_type };
    // The service keeps these itself.
    delete element.external_links;
    delete element.provenance;
    for (const field of [...TEXT, ...own]) {
      const value = (text[field] ?? '').trim();
      element[field] = value === '' ? (field === 'description' ? '' : null) : value;
    }
    if (!hasParent) delete element.parent;
    element.lifecycle = PHASES.filter((p) => (phases[p] ?? '') !== '').map((phase) => ({ phase, start: phases[phase] }));
    element.tags = [...new Set(tags.split(',').map((x) => x.trim()).filter((x) => x !== ''))];
    element.extra = {
      ...(original?.extra ?? {}),
      ...Object.fromEntries(declared.filter((d) => (extra[d.key] ?? '') !== '').map((d) => [d.key, extraValue(d, extra[d.key] ?? '')])),
    };
    for (const d of declared) if ((extra[d.key] ?? '') === '') delete (element.extra as Record<string, unknown>)[d.key];
    const got = outcome(await handle.call('register.upsert_element', { element, ...(version !== null ? { base: version } : {}) }));
    saving = false;
    error = got.error;
    if (got.value !== null) onsaved(got.value.element.id);
  }
</script>

{#snippet field(name: string, words: string)}
  <label class="field" class:wide={name.endsWith('_note') && name !== 'owner_note'}>{t(words)}
    {#if choicesOf(name).length > 0}
      <select data-field={name} value={text[name] ?? ''} onchange={(e) => (text[name] = e.currentTarget.value)}><option value="">{t(name.startsWith('radar_') ? 'register-form-none' : 'register-not-assessed')}</option>{#each choicesOf(name) as [value, message] (value)}<option {value}>{t(message)}</option>{/each}</select>
    {:else if isDate(name)}
      <input type="date" data-field={name} bind:value={text[name]} />
    {:else}
      <textarea rows="2" maxlength="2000" data-field={name} bind:value={text[name]}></textarea>
    {/if}
  </label>
{/snippet}

<form class="element-form" aria-labelledby="register-form-title" data-testid="element-form">
  <div class="bar">
    <SaveButtons verb={t('register-form-save')} blocked={!ready || (text.name ?? '').trim() === ''} {saving} onsave={save} oncancel={onclose} />
    <h3 id="register-form-title">{id === null ? t('register-add-title', { register }) : t('register-edit-title', { name: original?.name ?? '' })}</h3>
  </div>
  <ErrorLine {error} />
  {#if ready}
    <fieldset>
      <legend>{t('register-form-basics')}</legend>
      <div class="grid">
      <label class="field">{t('register-col-type')}
        <select data-field="core_type" disabled={id !== null || typeFixed} value={core_type} onchange={(e) => (core_type = e.currentTarget.value as CoreType)}>{#each CORE_TYPES as c (c)}<option value={c}>{t(`register-type-${kebab(c)}`)}</option>{/each}</select>
      </label>
      <label class="field double">{t('register-col-name')} <input type="text" maxlength="200" required data-field="name" bind:this={nameBox} bind:value={text.name} /></label>
      <label class="field wide">{t('register-field-description')} <textarea rows="3" maxlength="20000" data-field="description" bind:value={text.description}></textarea></label>
      {#if hasParent}
        <label class="field">{t('register-form-parent')}
          <select data-field="parent" value={text.parent ?? ''} onchange={(e) => (text.parent = e.currentTarget.value)}><option value="">{t('register-form-top-level')}</option>{#each parents as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
        </label>
      {/if}
      <label class="field">{t('register-field-criticality')}
        <select data-field="criticality" value={text.criticality ?? ''} onchange={(e) => (text.criticality = e.currentTarget.value)}>{#each CRITICALITIES as c (c)}<option value={c}>{t(`register-criticality-${kebab(c)}`)}</option>{/each}</select>
      </label>
      <label class="field">{t('register-field-status')}
        <select data-field="status" value={text.status ?? ''} onchange={(e) => (text.status = e.currentTarget.value)}><option value="active">{t('register-status-active')}</option><option value="archived">{t('register-status-archived')}</option></select>
      </label>
      <label class="field">{t('register-field-owner-note')} <input type="text" maxlength="500" data-field="owner_note" bind:value={text.owner_note} /></label>
      <label class="field">{t('register-field-subtype')} <input type="text" maxlength="80" data-field="subtype" bind:value={text.subtype} /></label>
      <label class="field">{t('register-form-tags')} <input type="text" data-field="tags" bind:value={tags} /></label>
      </div>
    </fieldset>
    {#if core_type === 'business_capability'}<p class="hint">{t('register-form-model-hint')}</p>{/if}
    {#if OWN[core_type] !== undefined}
      <fieldset data-testid="own-fields">
        <legend>{t(GROUP[core_type] ?? '')}</legend>
        <div class="grid">
        {#each OWN[core_type] ?? [] as name (name)}{@render field(name, `register-field-${kebab(name)}`)}{/each}
        </div>
      </fieldset>
    {/if}
    <fieldset>
      <legend>{t('register-form-lifecycle')}</legend>
      <div class="grid">
      {#each PHASES as p (p)}<label class="field">{t(`register-phase-${kebab(p)}`)} <input type="date" data-field="phase-{p}" bind:value={phases[p]} /></label>{/each}
      </div>
    </fieldset>
    {#if declared.length > 0}
      <fieldset>
        <legend>{t('register-card-extra')}</legend>
        <div class="grid">
        {#each declared as d (d.key)}
          <label class="field">{d.label}
            {#if d.kind === 'enum' || d.kind === 'boolean'}
              <select data-field="extra.{d.key}" value={extra[d.key] ?? ''} onchange={(e) => (extra[d.key] = e.currentTarget.value)}>
                <option value="">{t('register-form-none')}</option>
                {#if d.kind === 'boolean'}<option value="true">{t('register-form-yes')}</option><option value="false">{t('register-form-no')}</option>{:else}{#each d.enum_values ?? [] as v (v)}<option value={v}>{v}</option>{/each}{/if}
              </select>
            {:else if d.kind === 'date'}
              <input type="date" data-field="extra.{d.key}" bind:value={extra[d.key]} />
            {:else}
              <input type="text" inputmode={d.kind === 'number' ? 'decimal' : undefined} pattern={d.kind === 'number' ? '-?[0-9]+([.][0-9]+)?' : undefined} maxlength="2000" data-field="extra.{d.key}" bind:value={extra[d.key]} />
            {/if}
          </label>
        {/each}
        </div>
      </fieldset>
    {:else}
      <p class="hint" data-testid="extra-hint">{t('register-form-extra-hint')}</p>
    {/if}
  {/if}
</form>

<style>
  .element-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
    background: var(--color-surface);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-lg);
    padding: var(--space-md);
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
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
    min-inline-size: 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 14rem), 1fr));
    gap: var(--space-14) var(--space-md);
    align-items: start;
  }
  legend {
    display: block;
    inline-size: 100%;
    font-weight: 600;
    padding: var(--space-sm) 0 var(--space-04);
    margin-block-end: var(--space-sm);
    border-block-end: 1px solid var(--color-line);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 13px;
    color: var(--color-text-muted);
    min-inline-size: 0;
  }
  .field > :global(*) {
    font-size: 14px;
    color: var(--color-text);
    inline-size: 100%;
    box-sizing: border-box;
  }
  .field > select,
  .field > input {
    block-size: 36px;
  }
  .field > select {
    appearance: none;
    padding-inline: var(--space-sm) 1.75rem;
    background:
      linear-gradient(45deg, transparent 50%, currentColor 50%) right 0.85rem center / 5px 5px no-repeat,
      linear-gradient(-45deg, transparent 50%, currentColor 50%) right 0.55rem center / 5px 5px no-repeat,
      var(--color-background);
  }
  .double {
    grid-column: span 2;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .hint {
    margin: 0;
    color: var(--color-text-muted);
    font-size: 14px;
  }
</style>
