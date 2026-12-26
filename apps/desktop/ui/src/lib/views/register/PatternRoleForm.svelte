<script lang="ts">
  // Adds or changes one role of a pattern (SM-RG-18): what kind of element fills it, which are approved, and
  // the family whose other members count as "Not approved" rather than "Missing".
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-18
  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { Block2 as Block, PatternRole, PlanningOut, RoleExpects } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { BLOCKS } from './pattern-picture';
  import PickList from './PickList.svelte';
  import { savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import { elementsOf, kebab } from './register-model';

  let { handle, pattern, was = null, names, onclose, onsaved }: { handle: BackendHandle; pattern: string; was?: PlanningOut | null; names: ReadonlyMap<string, { name: string }>; onclose: () => void; onsaved: () => void } = $props();
  // svelte-ignore state_referenced_locally
  const start = (was?.record ?? {}) as Partial<PatternRole>;
  const text = $state({ name: start.name ?? '', description: start.description ?? '', family: start.family ?? '' });
  let required = $state(start.required ?? true);
  let block = $state<Block>(start.block ?? 'service');
  let expects = $state<RoleExpects>(start.expects ?? 'it_component');
  let approved = $state<string[]>([...(start.approved ?? [])]);
  let choices = $state<{ id: string; name: string }[]>([]);
  let families = $state<{ id: string; name: string }[]>([]);

  $effect(() => {
    const asked = expects;
    void Promise.all([elementsOf(handle, 'local', [asked]), elementsOf(handle, 'local', [asked === 'it_component' ? 'technical_stack' : 'platform'])]).then(([of, groups]) => {
      if (asked !== expects) return;
      const missing = (ids: string[], found: { id: string }[]) => ids.filter((id) => !found.some((e) => e.id === id)).map((id) => ({ id, name: names.get(id)?.name || t('register-reason-gone') }));
      choices = [...missing(approved, of.items), ...of.items.map((e) => ({ id: e.id, name: e.name }))];
      families = [...missing(text.family === '' ? [] : [text.family], groups.items), ...groups.items.map((e) => ({ id: e.id, name: e.name }))];
    });
  });
  function expect(next: RoleExpects): void {
    expects = next;
    approved = [];
    text.family = '';
  }
  const save = async (): Promise<ServiceError | null> =>
    (await savePlanning(handle, { kind: 'pattern_role', pattern, name: text.name.trim(), description: text.description.trim(), block, required, expects, approved: [...approved], family: text.family === '' ? null : text.family }, was)).error;
</script>

<PlanningForm title={was === null ? t('register-role-add-title') : t('register-edit-title', { name: start.name ?? '' })} ready={text.name.trim() !== ''} {save} {onclose} {onsaved}>
  <label class="field">{t('register-col-name')} <input type="text" maxlength="120" required data-field="name" bind:value={text.name} /></label>
  <label class="field">{t('register-block-kind')}
    <select data-field="block" value={block} onchange={(e) => (block = e.currentTarget.value as Block)}>{#each BLOCKS as b (b)}<option value={b}>{t(`register-block-${kebab(b)}`)}</option>{/each}</select>
  </label>
  <label class="field">{t('register-role-need')}
    <select data-field="required" value={required ? 'yes' : 'no'} onchange={(e) => (required = e.currentTarget.value === 'yes')}><option value="yes">{t('register-role-required')}</option><option value="no">{t('register-role-optional')}</option></select>
  </label>
  <label class="field">{t('register-role-expects')}
    <select data-field="expects" value={expects} onchange={(e) => expect(e.currentTarget.value as RoleExpects)}>{#each ['it_component', 'application'] as c (c)}<option value={c}>{t(`register-type-${kebab(c)}`)}</option>{/each}</select>
  </label>
  <label class="field">{t(expects === 'it_component' ? 'register-type-technical-stack' : 'register-type-platform')}
    <select data-field="family" value={text.family} onchange={(e) => (text.family = e.currentTarget.value)}><option value="">{t('register-form-none')}</option>{#each families as f (f.id)}<option value={f.id}>{f.name}</option>{/each}</select>
  </label>
  <p class="hint wide">{t('register-role-family-hint')}</p>
  <PickList label={t('register-role-approved')} options={choices} bind:value={approved} max={50} field="approved" />
  <label class="field wide">{t('register-field-description')} <textarea rows="2" maxlength="2000" data-field="description" bind:value={text.description}></textarea></label>
</PlanningForm>
