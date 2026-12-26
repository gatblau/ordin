<script lang="ts">
  // The initiatives that carry out a line (SM-RG-17). Those that already change its item come first as
  // suggestions and none of them is ticked: a line is planned only by an initiative the person chose.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-17
  import { onMount } from 'svelte';

  import type { BackendHandle } from '../../backend/backend';
  import { t } from '../../i18n/fluent';
  import type { PlanningOut, TargetLine } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import PickList from './PickList.svelte';
  import { type Ref, savePlanning } from './planning-model';
  import PlanningForm from './PlanningForm.svelte';
  import { elementsOf } from './register-model';

  let { handle, was, name, suggestions, onclose, onsaved }: { handle: BackendHandle; was: PlanningOut; name: string; suggestions: Ref[]; onclose: () => void; onsaved: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let chosen = $state<string[]>([...((was.record as TargetLine).initiatives ?? [])]);
  let options = $state<{ id: string; name: string; hint?: string }[]>([]);

  onMount(async () => {
    const found = (await elementsOf(handle, 'local', ['initiative'])).items;
    const first = suggestions.flatMap((s) => (s.id === null ? [] : [{ id: s.id, name: s.name, hint: t('register-line-suggested') }]));
    const listed = new Set(first.map((s) => s.id));
    const rest = found.filter((e) => !listed.has(e.id)).map((e) => ({ id: e.id, name: e.name }));
    const gone = chosen.filter((c) => !listed.has(c) && !found.some((e) => e.id === c)).map((id) => ({ id, name: t('register-reason-gone') }));
    options = [...first, ...gone, ...rest];
  });
  const save = async (): Promise<ServiceError | null> => (await savePlanning(handle, { initiatives: [...chosen] }, was)).error;
</script>

<PlanningForm title={t('register-line-initiatives-title', { name })} ready={true} {save} {onclose} {onsaved}>
  <p class="hint wide">{t('register-line-initiatives-hint')}</p>
  <PickList label={t('register-line-initiatives')} {options} bind:value={chosen} max={20} field="initiatives" />
</PlanningForm>
