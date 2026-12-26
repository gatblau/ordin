<script lang="ts">
  // Adds or changes one line of a target (SM-RG-17): what should become of one item. Only the fields its
  // outcome allows are shown (RGS-TP-4). Opened from a pattern's gap it also asks for the target, and lists
  // drafts only (SM-RG-18). On an agreed target only the note can be changed.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  // spec: ordin-desktop/components/ScreensModule#SM-RG-18
  import { onMount } from 'svelte';

  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { CoreType, Element, Outcome } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { isTarget, type LineStart, OUTCOMES, planningOf, RELATION_OUTCOMES, savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import { CORE_TYPES, elementsOf, kebab, kindWords, LEVELS, outcome as answered } from './register-model';

  interface Props {
    handle: BackendHandle;
    start: LineStart;
    /** The target the line is under; `null` asks for a draft one. */
    target: string | null;
    /** The type of the item the line starts from. */
    itemType?: CoreType | null;
    fixed?: boolean;
    onclose: () => void;
    onsaved: () => void;
  }
  let { handle, start, target, itemType = null, fixed = false, onclose, onsaved }: Props = $props();
  // svelte-ignore state_referenced_locally
  const f = start.fields;
  type About = 'element' | 'relation' | 'proposed';
  // svelte-ignore state_referenced_locally
  let about = $state<About>(f.proposed ? 'proposed' : f.item && itemType === null ? 'relation' : 'element');
  let result = $state<Outcome>(f.outcome ?? 'keep');
  // svelte-ignore state_referenced_locally
  let type = $state<CoreType>(f.proposed?.core_type ?? itemType ?? 'application');
  // svelte-ignore state_referenced_locally
  let item = $state(about === 'relation' ? '' : (f.item ?? ''));
  // svelte-ignore state_referenced_locally
  let relation = $state(about === 'relation' ? (f.item ?? '') : '');
  let name = $state(f.proposed?.name ?? '');
  let replacedBy = $state<'existing' | 'new'>(f.proposed_replacement ? 'new' : 'existing');
  let replacement = $state(f.replacement ?? '');
  let newName = $state(f.proposed_replacement?.name ?? '');
  let wanted = $state<string>(f.wanted_maturity ?? '');
  let note = $state(f.note ?? '');
  // svelte-ignore state_referenced_locally
  let into = $state(target ?? '');
  let drafts = $state<{ id: string; name: string }[] | null>(null);
  let elements = $state<Element[]>([]);
  let relations = $state<{ id: string; name: string }[]>([]);

  const kinds = $derived<About[]>(result === 'introduce' ? ['element', 'relation', 'proposed'] : RELATION_OUTCOMES.includes(result) ? ['element', 'relation'] : ['element']);
  const types = $derived(result === 'replace' ? CORE_TYPES.filter((c) => c === 'application' || c === 'it_component') : CORE_TYPES);
  const scored = $derived(result === 'change' && about === 'element' && type === 'business_capability');
  const ready = $derived(
    into !== '' &&
      (about === 'proposed' ? name.trim() !== '' : about === 'relation' ? relation !== '' : item !== '') &&
      (result !== 'replace' || (replacedBy === 'new' ? newName.trim() !== '' : replacement !== '')),
  );
  /** The item a line already has stays a choice when it is no longer in the register. */
  const kept = (id: string, listed: { id: string }[]): boolean => id !== '' && !listed.some((e) => e.id === id);

  onMount(async () => {
    if (target !== null) return;
    const all = (await planningOf(handle, 'local', 'target')).items.map((x) => x.record).filter(isTarget);
    drafts = all.filter((x) => (x.state ?? 'draft') === 'draft' && x.status === 'active').sort((a, b) => a.name.localeCompare(b.name));
  });
  $effect(() => {
    const asked = type;
    void elementsOf(handle, 'local', [asked]).then((got) => {
      if (asked === type) elements = got.items;
    });
  });
  $effect(() => {
    const end = item;
    if (about !== 'relation' || end === '') return;
    void Promise.all([
      handle.call('register.get', { tier: 'local', id: end }),
      handle.call('register.neighbours', { tier: 'local', id: end, kinds: [], direction: 'both', depth: 1 }),
    ]).then(([card, near]) => {
      if (end !== item) return;
      const known = new Map((answered(near).value?.elements ?? []).map((n) => [n.element.id, n.element.name]));
      relations = (answered(card).value?.relations ?? []).map(({ relation: r }) => ({
        id: r.id, name: `${known.get(r.from) ?? elements.find((e) => e.id === r.from)?.name ?? ''} – ${kindWords([r.kind])} – ${known.get(r.to) ?? elements.find((e) => e.id === r.to)?.name ?? ''}`,
      }));
    });
  });
  function choose(next: Outcome): void {
    result = next;
    if (!kinds.includes(about)) about = 'element';
    if (!types.includes(type)) chooseType('application');
  }
  function chooseType(next: CoreType): void {
    type = next;
    item = relation = replacement = '';
  }
  async function save(): Promise<ServiceError | null> {
    if (fixed) return (await savePlanning(handle, { note: note.trim() === '' ? null : note.trim() }, start.was)).error;
    const replacing = result === 'replace';
    const level = scored && wanted !== '' ? wanted : null;
    const got = await savePlanning(handle, {
      kind: 'target_line', target: into, outcome: result, initiatives: f.initiatives ?? [],
      item: about === 'proposed' ? null : about === 'relation' ? relation : item,
      proposed: about === 'proposed' ? { core_type: type, name: name.trim() } : null,
      replacement: replacing && replacedBy === 'existing' ? replacement : null,
      proposed_replacement: replacing && replacedBy === 'new' ? { core_type: type, name: newName.trim() } : null,
      wanted_maturity: level, done: result === 'change' && level === null ? (f.done ?? null) : null,
      note: note.trim() === '' ? null : note.trim(),
    }, start.was);
    return got.error;
  }
</script>

{#snippet pick(field: string, label: string, value: string, set: (id: string) => void, without: string)}
  <label class="field">{t(label)}
    <select data-field={field} disabled={fixed} {value} onchange={(e) => set(e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#if kept(value, elements) && value === (field === 'item' ? f.item : f.replacement)}<option {value}>{(field === 'item' ? f.item_name : '') || t('register-reason-gone')}</option>{/if}{#each elements.filter((e) => e.id !== without) as e (e.id)}<option value={e.id}>{e.name}</option>{/each}</select>
  </label>
{/snippet}

<PlanningForm title={start.was === null ? t('register-line-add-title') : t('register-edit-title', { name: f.item_name || f.proposed?.name || '' })} {ready} {save} {onclose} {onsaved}>
  {#if fixed}<p class="hint wide">{t('register-target-fixed')}</p>{/if}
  {#if target === null}
    {#if drafts !== null && drafts.length === 0}<p class="hint wide">{t('register-line-no-draft')}</p>{/if}
    <label class="field wide">{t('register-target-one')}
      <select data-field="target" value={into} onchange={(e) => (into = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#each drafts ?? [] as d (d.id)}<option value={d.id}>{d.name}</option>{/each}</select>
    </label>
  {/if}
  <label class="field">{t('register-line-outcome')}
    <select data-field="outcome" disabled={fixed} value={result} onchange={(e) => choose(e.currentTarget.value as Outcome)}>{#each OUTCOMES as o (o)}<option value={o}>{t(`register-outcome-${o}`)}</option>{/each}</select>
  </label>
  {#if kinds.length > 1}
    <label class="field">{t('register-line-about')}
      <select data-field="about" disabled={fixed} value={about} onchange={(e) => (about = e.currentTarget.value as About)}>{#each kinds as k (k)}<option value={k}>{t(`register-line-about-${k}`)}</option>{/each}</select>
    </label>
  {/if}
  <label class="field">{t('register-col-type')}
    <select data-field="core_type" disabled={fixed} value={type} onchange={(e) => chooseType(e.currentTarget.value as CoreType)}>{#each types as c (c)}<option value={c}>{t(`register-type-${kebab(c)}`)}</option>{/each}</select>
  </label>
  {#if about === 'proposed'}
    <label class="field">{t('register-col-name')} <input type="text" maxlength="200" disabled={fixed} data-field="proposed" bind:value={name} /></label>
  {:else}
    {@render pick('item', 'register-line-item', item, (id) => { item = id; relation = ''; }, '')}
  {/if}
  {#if about === 'relation'}
    <label class="field">{t('register-relation-kind')}
      <select data-field="relation" disabled={fixed || (item === '' && relation === '')} value={relation} onchange={(e) => (relation = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#if kept(relation, relations)}<option value={relation}>{f.item_name || t('register-reason-gone')}</option>{/if}{#each relations as r (r.id)}<option value={r.id}>{r.name}</option>{/each}</select>
    </label>
  {/if}
  {#if result === 'replace'}
    <label class="field">{t('register-line-replaced-by')}
      <select data-field="replaced_by" disabled={fixed} value={replacedBy} onchange={(e) => (replacedBy = e.currentTarget.value as 'existing' | 'new')}><option value="existing">{t('register-line-about-element')}</option><option value="new">{t('register-line-about-proposed')}</option></select>
    </label>
    {#if replacedBy === 'existing'}{@render pick('replacement', 'register-line-replacement', replacement, (id) => (replacement = id), item)}
    {:else}<label class="field">{t('register-line-replacement')} <input type="text" maxlength="200" disabled={fixed} data-field="proposed_replacement" bind:value={newName} /></label>{/if}
  {/if}
  {#if scored}
    <label class="field">{t('register-line-wanted')}
      <select data-field="wanted_maturity" disabled={fixed} value={wanted} onchange={(e) => (wanted = e.currentTarget.value)}><option value="">{t('register-form-none')}</option>{#each LEVELS as l (l)}<option value={l}>{t(`register-maturity-${kebab(l)}`)}</option>{/each}</select>
    </label>
  {/if}
  <label class="field wide">{t('register-line-note')} <textarea rows="2" maxlength="2000" data-field="note" bind:value={note}></textarea></label>
</PlanningForm>
