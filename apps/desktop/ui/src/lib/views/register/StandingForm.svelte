<script lang="ts">
  // The form that an entry of a row's ⋯ menu opened: the assessment, the exception, or the line of a target.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-41
  import AssessmentForm from './AssessmentForm.svelte';
  import type { StandingFormOf } from './principle-acts';
  import PrincipleExceptionForm from './PrincipleExceptionForm.svelte';
  import type { RegisterHandle } from './register-model';
  import TargetLineForm from './TargetLineForm.svelte';

  let { handle, form, onclose, onsaved }: { handle: RegisterHandle; form: StandingFormOf; onclose: () => void; onsaved: () => void } = $props();
</script>

{#if form.kind === 'line'}
  <TargetLineForm {handle} start={form.start} target={null} itemType={form.type} {onclose} {onsaved} />
{:else}
  {@const props = { handle, principle: form.row.principle, element: form.row.element, was: form.was, onclose, onsaved }}
  {#if form.kind === 'assessment'}<AssessmentForm {...props} />{:else}<PrincipleExceptionForm {...props} />{/if}
{/if}
