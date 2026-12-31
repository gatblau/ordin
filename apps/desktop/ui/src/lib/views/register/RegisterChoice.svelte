<script lang="ts">
  // The person's registers to choose one from, each with its number of elements and the workspaces that use
  // it, and last a new one with its name (SM-RG-32, SM-RG-51).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-32
  // spec: ordin-desktop/components/ScreensModule#SM-RG-51
  // spec: ordin-desktop/components/ScreensModule#SM-RG-68
  import { t } from '../../i18n/fluent';
  import type { RegisterSummary } from '../../service-api/register.gen';
  import { NEW_REGISTER, REGISTER_NAME_MAX, TEAM_REGISTER, workspaceWords } from './registers.svelte';

  interface Props {
    registers: RegisterSummary[];
    workspaces: readonly { id: string; name: string }[];
    /** The register's id, or `NEW_REGISTER`. */
    chosen: string;
    /** The new register's name. */
    name: string;
    labelledby: string;
    /** The register the team of the workspace uses, when it is not here yet. */
    shared?: string | null;
  }
  let { registers, workspaces, chosen = $bindable(), name = $bindable(), labelledby, shared = null }: Props = $props();
</script>

<fieldset class="wide" aria-labelledby={labelledby}>
  {#each registers as r (r.id)}
    <label><input type="radio" name="register" value={r.id} bind:group={chosen} />
      <span>{r.name}<small>{t('register-elements', { count: r.elements })}{#if r.main_of.length > 0}{' · '}{t('register-used-in', { workspaces: workspaceWords(r.main_of, workspaces) })}{/if}</small></span></label>
  {/each}
  {#if shared !== null}<label><input type="radio" name="register" value={TEAM_REGISTER} bind:group={chosen} /> <span>{shared}<small>{t('register-shared-here')}</small></span></label>{/if}
  <label><input type="radio" name="register" value={NEW_REGISTER} bind:group={chosen} /> <span>{t('register-first-new')}</span></label>
  {#if chosen === NEW_REGISTER}<label class="name">{t('register-col-name')} <input type="text" maxlength={REGISTER_NAME_MAX} required data-field="name" bind:value={name} /></label>{/if}
</fieldset>

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    margin: 0;
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
  }
  label {
    display: flex;
    gap: var(--space-sm);
    align-items: baseline;
  }
  .name {
    margin-inline-start: var(--space-24);
  }
  small {
    display: block;
    color: var(--color-text-muted);
  }
</style>
