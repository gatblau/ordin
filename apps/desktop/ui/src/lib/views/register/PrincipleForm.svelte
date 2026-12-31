<script lang="ts">
  // Adds or changes one architecture principle (SM-RG-39). In a new one the area ticks its usual types until
  // the person changes a tick. The wording of an agreed one is shown as text, because it is fixed (RGS-AP-3).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-39
  // spec: ordin-desktop/components/ScreensModule#SM-RG-50
  // spec: ordin-desktop/components/ScreensModule#SM-RG-61
  import { onMount } from 'svelte';

  import { t } from '../../i18n/fluent';
  import { type Clash, type CoreType, type PlanningOut, PRINCIPLE_DEFAULT_TYPES, type Principle, type PrincipleArea, type Strength } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import IconButton from '../IconButton.svelte';
  import PickList from './PickList.svelte';
  import { appliesWords, AREAS, planningOf, savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import { CORE_TYPES, elementsOf, kebab, type RegisterHandle } from './register-model';

  interface Props {
    handle: RegisterHandle;
    register: string;
    was?: PlanningOut | null;
    /** What the items the principle names are called, for those no longer offered. */
    names?: ReadonlyMap<string, { name: string }>;
    onclose: () => void;
    onsaved: (id: string) => void;
  }
  let { handle, register, was = null, names = new Map(), onclose, onsaved }: Props = $props();
  interface Option { id: string; name: string }
  /** The most lines of a list, and of clashes. */
  const LINES_MAX = 20;
  // svelte-ignore state_referenced_locally
  const start = (was?.record ?? {}) as Partial<Principle>;
  const fixed = start.state === 'agreed';
  const area0: PrincipleArea = start.area ?? 'general';
  const lines = (list: string[] | undefined): string => (list ?? []).map((l) => l.replaceAll('\n', ' ')).join('\n');
  const text = $state({
    name: start.name ?? '', statement: start.statement ?? '', rationale: start.rationale ?? '', implications: lines(start.implications), test: start.test ?? '',
    tags: (start.applies_to?.tags ?? []).join(', '), code: start.code ?? '', sources: lines(start.sources), owner_note: start.owner_note ?? '', review_on: start.review_on ?? '',
  });
  let area = $state<PrincipleArea>(area0);
  let strength = $state<Strength>(start.strength ?? 'must');
  // svelte-ignore state_referenced_locally
  let types = $state<CoreType[]>(was === null ? [...PRINCIPLE_DEFAULT_TYPES[area0]] : [...(start.applies_to?.types ?? [])]);
  // svelte-ignore state_referenced_locally
  let ticked = was !== null;
  let objectives = $state<string[]>([...(start.objectives ?? [])]);
  let patterns = $state<string[]>([...(start.patterns ?? [])]);
  let initiatives = $state<string[]>([...(start.initiatives ?? [])]);
  let clashes = $state<Clash[]>((start.clashes ?? []).map((c) => ({ ...c })));
  const more = [text.code, text.sources, text.owner_note, text.review_on].some((x) => x !== '') || [start.patterns, start.initiatives, start.clashes].some((x) => (x?.length ?? 0) > 0);
  let found = $state.raw<{ initiative: Option[]; pattern: Option[]; principle: Option[] }>({ initiative: [], pattern: [], principle: [] });
  /** The objectives of the register; `null` until they are read. */
  let goals = $state.raw<Option[] | null>(null);
  let goalsError = $state.raw<ServiceError | null>(null);
  async function readGoals(): Promise<void> {
    const got = await elementsOf(handle, 'local', ['objective']);
    goalsError = got.error === null ? null : { ...got.error, action: 'try_again' };
    if (got.error === null) goals = got.items.map(({ id, name }) => ({ id, name }));
  }
  let refused = $state<{ field: string; error: ServiceError } | null>(null);
  let saved = '';

  /** What can be chosen, with what is chosen already and is no longer offered. */
  const offered = (options: Option[], chosen: readonly string[]): Option[] => [
    ...options, ...chosen.filter((id) => id !== '' && !options.some((o) => o.id === id)).map((id) => ({ id, name: names.get(id)?.name || t('register-reason-gone') })),
  ];
  onMount(async () => {
    void readGoals();
    const elements = async (type: CoreType): Promise<Option[]> => (await elementsOf(handle, 'local', [type])).items.map(({ id, name }) => ({ id, name }));
    const records = async (kind: 'pattern' | 'principle'): Promise<Option[]> =>
      (await planningOf(handle, 'local', kind)).items.map((x) => x.record as { id: string; name: string }).filter((r) => r.id !== start.id).map(({ id, name }) => ({ id, name })).sort((a, b) => a.name.localeCompare(b.name));
    const [initiative, pattern, principle] = await Promise.all([elements('initiative'), records('pattern'), records('principle')]);
    found = { initiative, pattern, principle };
  });
  function chooseArea(next: PrincipleArea): void {
    area = next;
    if (!ticked) types = [...PRINCIPLE_DEFAULT_TYPES[next]];
  }
  function tickType(type: CoreType, on: boolean): void {
    ticked = true;
    types = on ? CORE_TYPES.filter((c) => c === type || types.includes(c)) : types.filter((c) => c !== type);
  }
  const split = (value: string, at: string): string[] => value.split(at).map((x) => x.trim()).filter((x) => x !== '');
  const ready = $derived(text.name.trim() !== '' && (fixed || text.statement.trim() !== '') && clashes.every((c) => c.principle !== '' && c.note.trim() !== ''));

  /** The field a refusal is about, where the form can tell. */
  function fieldOf(error: ServiceError): string | null {
    if (error.code === 'RGS_PRINCIPLE_INCOMPLETE') return text.rationale.trim() === '' ? 'rationale' : 'test';
    if (error.code !== 'RGS_CORE_FIELD_VALUE') return null;
    const over = (list: string[], most: number, letters: number): boolean => list.length > most || list.some((x) => Array.from(x).length > letters);
    if (over(split(text.implications, '\n'), LINES_MAX, 500)) return 'implications';
    if (over(split(text.sources, '\n'), LINES_MAX, 500)) return 'sources';
    return !fixed && over(split(text.tags, ','), 30, 40) ? 'tags' : null;
  }
  async function save(): Promise<ServiceError | null> {
    const or = (value: string): string | null => (value.trim() === '' ? null : value.trim());
    const wording = { statement: text.statement.trim(), strength, test: or(text.test), applies_to: { types: [...types], tags: types.length === 0 ? [] : [...new Set(split(text.tags, ','))] } };
    const got = await savePlanning(handle, {
      kind: 'principle', name: text.name.trim(), area, code: or(text.code), rationale: or(text.rationale), implications: split(text.implications, '\n'), sources: split(text.sources, '\n'),
      owner_note: or(text.owner_note), review_on: or(text.review_on), objectives: [...objectives], patterns: [...patterns], initiatives: [...initiatives],
      clashes: clashes.map((c) => ({ principle: c.principle, note: c.note.trim() })), ...(fixed ? {} : wording),
    }, was);
    saved = got.value?.record.id ?? '';
    const field = got.error === null ? null : fieldOf(got.error);
    refused = field === null || got.error === null ? null : { field, error: got.error };
    return got.error;
  }
  const wrong = (field: string): 'true' | undefined => (refused?.field === field ? 'true' : undefined);
</script>

{#snippet says(field: string)}{#if refused?.field === field}<div class="wide"><ErrorLine error={refused.error} /></div>{/if}{/snippet}

<PlanningForm title={was === null ? t('register-principle-add-title', { register }) : t('register-edit-title', { name: start.name ?? '' })} {ready} {save} shown={refused !== null} {onclose} onsaved={() => onsaved(saved)}>
  <label class="field wide">{t('register-col-name')} <input type="text" maxlength="200" required data-field="name" bind:value={text.name} /></label>
  {#if fixed}
    <dl class="wide" data-testid="fixed-wording">
      <p class="hint">{t('register-principle-fixed')}</p>
      <dt>{t('register-principle-statement')}</dt><dd>{start.statement}</dd>
      <dt>{t('register-principle-strength')}</dt><dd>{t(`register-principle-strength-${strength}`)}</dd>
      {#if start.test}<dt>{t('register-principle-test')}</dt><dd>{start.test}</dd>{/if}
      <dt>{t('register-principle-applies')}</dt><dd>{appliesWords(start.applies_to)}</dd>
    </dl>
  {:else}
    <label class="field wide">{t('register-principle-statement')} <textarea rows="2" maxlength="500" required data-field="statement" bind:value={text.statement}></textarea></label>
  {/if}
  <label class="field">{t('register-principle-area')}
    <select data-field="area" value={area} onchange={(e) => chooseArea(e.currentTarget.value as PrincipleArea)}>{#each AREAS as a (a)}<option value={a}>{t(`register-principle-area-${a}`)}</option>{/each}</select>
  </label>
  {#if !fixed}
    <label class="field double">{t('register-principle-strength')}
      <select data-field="strength" value={strength} onchange={(e) => (strength = e.currentTarget.value as Strength)}>{#each ['must', 'should'] as s (s)}<option value={s}>{t(`register-principle-strength-${s}-says`)}</option>{/each}</select>
    </label>
  {/if}
  <label class="field wide">{t('register-principle-why')} <textarea rows="3" maxlength="5000" data-field="rationale" aria-invalid={wrong('rationale')} bind:value={text.rationale}></textarea></label>
  {@render says('rationale')}
  <label class="field wide">{t('register-principle-practice')} · {t('register-principle-lines')} <textarea rows="3" data-field="implications" aria-invalid={wrong('implications')} bind:value={text.implications}></textarea></label>
  {@render says('implications')}
  {#if !fixed}
    <label class="field wide">{t('register-principle-test')} <textarea rows="2" maxlength="2000" data-field="test" aria-invalid={wrong('test')} bind:value={text.test}></textarea></label>
    {@render says('test')}
    <fieldset class="types wide" data-field="types">
      <legend>{t('register-principle-applies')}</legend>
      <div class="options">
        {#each CORE_TYPES as c (c)}<label><input type="checkbox" value={c} checked={types.includes(c)} onchange={(e) => tickType(c, e.currentTarget.checked)} /> {t(`register-type-${kebab(c)}`)}</label>{/each}
      </div>
    </fieldset>
    {#if types.length === 0}<p class="hint wide" role="status" data-testid="guidance">{t('register-principle-guidance-says')}</p>
    {:else}
      <label class="field wide">{t('register-principle-tags')} · {t('register-principle-tags-hint')} <input type="text" data-field="tags" aria-invalid={wrong('tags')} bind:value={text.tags} /></label>
      {@render says('tags')}
    {/if}
  {/if}
  {#if goalsError !== null}
    <fieldset class="wide" data-field="objectives"><legend>{t('register-principle-objectives')}</legend><ErrorLine error={goalsError} onretry={() => void readGoals()} /></fieldset>
  {:else if goals !== null}
    <PickList label={t('register-principle-objectives')} options={offered(goals, start.objectives ?? [])} bind:value={objectives} max={20} field="objectives" none={t('register-principle-objectives-none')} note={t('register-principle-objectives-how')} />
  {/if}
  <details class="wide" open={more}>
    <summary>{t('register-principle-more')}</summary>
    <div class="more">
      <label class="field">{t('register-principle-code')} <input type="text" maxlength="20" data-field="code" bind:value={text.code} /></label>
      <label class="field">{t('register-field-owner-note')} <input type="text" maxlength="500" data-field="owner_note" bind:value={text.owner_note} /></label>
      <label class="field">{t('register-planning-review-on')} <input type="date" data-field="review_on" bind:value={text.review_on} /></label>
      <label class="field wide">{t('register-principle-sources')} · {t('register-principle-lines')} <textarea rows="2" data-field="sources" aria-invalid={wrong('sources')} bind:value={text.sources}></textarea></label>
      {@render says('sources')}
      <PickList label={t('register-principle-patterns')} options={offered(found.pattern, start.patterns ?? [])} bind:value={patterns} max={20} field="patterns" />
      <PickList label={t('register-principle-initiatives')} options={offered(found.initiative, start.initiatives ?? [])} bind:value={initiatives} max={20} field="initiatives" />
      <fieldset class="clashes wide" data-field="clashes">
        <legend>{t('register-principle-clashes')}</legend>
        {#each clashes as c, n (n)}
          <div class="clash">
            <label class="field">{t('register-principle-one')}
              <select data-field="clash.{n}" value={c.principle} onchange={(e) => (c.principle = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#each offered(found.principle, [c.principle]).filter((o) => o.id === c.principle || !clashes.some((x) => x.principle === o.id)) as o (o.id)}<option value={o.id}>{o.name}</option>{/each}</select>
            </label>
            <label class="field">{t('register-principle-clash-note')} <textarea rows="2" maxlength="2000" data-field="clash-note.{n}" bind:value={c.note}></textarea></label>
            <IconButton icon="bin" label={t('register-principle-clash-remove')} onclick={() => (clashes = clashes.filter((x) => x !== c))} />
          </div>
        {/each}
        {#if clashes.length < LINES_MAX}<button type="button" class="small" onclick={() => (clashes = [...clashes, { principle: '', note: '' }])}>{t('register-principle-clash-add')}</button>{/if}
      </fieldset>
    </div>
  </details>
</PlanningForm>

<style>
  dl,
  dd {
    margin: 0;
  }
  dt {
    margin-block-start: var(--space-sm);
    font-size: 13px;
    color: var(--color-text-muted);
  }
  dd {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
  fieldset {
    border: 0;
    padding: 0;
    margin: 0;
    min-inline-size: 0;
  }
  legend {
    padding: 0;
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .options,
  .more {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 14rem), 1fr));
    gap: var(--space-06) var(--space-md);
  }
  .options label {
    display: flex;
    gap: var(--space-06);
    align-items: baseline;
    font-size: 14px;
  }
  .double {
    grid-column: span 2;
  }
  summary {
    cursor: pointer;
    font-weight: 600;
  }
  .more {
    gap: var(--space-14) var(--space-md);
    align-items: start;
    margin-block-start: var(--space-sm);
  }
  .clash {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr));
    gap: var(--space-sm) var(--space-md);
    align-items: end;
    margin-block-end: var(--space-sm);
  }
  .clash button {
    justify-self: start;
  }
</style>
