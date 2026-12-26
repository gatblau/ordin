<script lang="ts">
  // Joins two blocks of a pattern, or changes how they are joined (SM-RG-22).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { LinkKind, PatternLink, PatternRole, PlanningOut } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import { APPLICATION, endOf, LINKS } from './pattern-picture';
  import { savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import { kebab } from './register-model';

  let { handle, pattern, roles, was = null, from = '', to = '', onclose, onsaved }: { handle: BackendHandle; pattern: string; roles: PatternRole[]; was?: PlanningOut | null; from?: string; to?: string; onclose: () => void; onsaved: () => void } = $props();
  // svelte-ignore state_referenced_locally
  const start = was === null ? null : (was.record as PatternLink);
  // svelte-ignore state_referenced_locally
  const text = $state({ from: start === null ? from : endOf(start.from), to: start === null ? to : endOf(start.to), link: start?.link ?? ('calls' as LinkKind), label: start?.label ?? '' });
  const ends = $derived([{ key: APPLICATION, name: t('register-block-application') }, ...roles.map((r) => ({ key: r.id, name: r.name }))]);
  const roleOf = (key: string): string | null => (key === APPLICATION ? null : key);
  const save = async (): Promise<ServiceError | null> =>
    (await savePlanning(handle, { kind: 'pattern_link', pattern, from: roleOf(text.from), to: roleOf(text.to), link: text.link, label: text.label.trim() === '' ? null : text.label.trim() }, was)).error;
</script>

{#snippet end(field: 'from' | 'to', other: string)}
  <label class="field">{t(`register-link-${field}`)}
    <select data-field={field} value={text[field]} onchange={(e) => (text[field] = e.currentTarget.value)}><option value="">{t('register-form-choose')}</option>{#each ends.filter((x) => x.key !== other) as x (x.key)}<option value={x.key}>{x.name}</option>{/each}</select>
  </label>
{/snippet}

<PlanningForm title={t(was === null ? 'register-link-add-title' : 'register-link-edit-title')} ready={text.from !== '' && text.to !== '' && text.from !== text.to} {save} {onclose} {onsaved}>
  {@render end('from', text.to)}
  <label class="field">{t('register-link-how')}
    <select data-field="link" value={text.link} onchange={(e) => (text.link = e.currentTarget.value as LinkKind)}>{#each LINKS as k (k)}<option value={k}>{t(`register-link-${kebab(k)}`)}</option>{/each}</select>
  </label>
  {@render end('to', text.from)}
  <label class="field">{t('register-link-label')} <input type="text" maxlength="80" data-field="label" bind:value={text.label} /></label>
</PlanningForm>
