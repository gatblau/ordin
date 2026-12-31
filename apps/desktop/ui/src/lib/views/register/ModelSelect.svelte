<script lang="ts">
  // The field that narrows a view to one capability model: a top-level capability and everything under it
  // (SM-RG-14). It is drawn only when there is a model to choose.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-14
  import { t } from '../../i18n/fluent';

  let { options, value = $bindable('') }: { options: { id: string; name: string }[]; value: string } = $props();
</script>

{#if options.length > 0}
  <label class="field">{t('register-model')} <select name="model" {value} onchange={(e) => (value = e.currentTarget.value)}><option value="">{t('register-model-all')}</option>{#each options as o (o.id)}<option value={o.id}>{o.name}</option>{/each}</select></label>
{/if}
