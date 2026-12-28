<script lang="ts">
  // Principles — {workspace}: the workspace's switch, its Principles and Boundaries in order, and Save, the
  // screen's one main action (11 §4). The switch is never disabled; with no principles Ordin uses its
  // built-in guidelines (SM-AU-12). Closing with unsaved changes asks first (SM-AU-4).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-AU-3
  // spec: ordin-desktop/components/ScreensModule#SM-AU-4
  // spec: ordin-desktop/components/ScreensModule#SM-AU-9
  // spec: ordin-desktop/components/ScreensModule#SM-AU-12
  // spec: ordin-desktop/components/ScreensModule#SM-AU-18
  import { onMount } from 'svelte';

  import { answersAll } from '../../backend/groups';
  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import { getApp } from '../../shell/context';
  import { ScreenAreaState } from '../../shell/screen-area.svelte';
  import { makeKey, type ScreenProps } from '../../shell/screens';
  import { REGISTER_READS } from '../register/register-model';
  import { functionsOf, showsFunction } from '../../shell/workspace-functions.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  // spec: ordin-desktop/components/ScreensModule#SM-IB-1
  import SaveButtons from '../SaveButtons.svelte';
  import { COUNTER_FROM, forgetPrinciplesModel, MAX_CHARS, PRINCIPLES_SCREEN, principlesModelOf, type ListName } from './principles-model.svelte';

  let { backend, workspaceId, instance }: ScreenProps = $props();
  const app = getApp();
  // svelte-ignore state_referenced_locally
  const wsId = instance ?? workspaceId ?? '';
  // svelte-ignore state_referenced_locally
  const model = principlesModelOf(backend.handle, wsId);
  const key = makeKey(PRINCIPLES_SCREEN, wsId);
  // svelte-ignore state_referenced_locally
  const scope = ScreenAreaState.scope(backend.id, workspaceId);

  onMount(() => {
    app.screens.guardClose(key, () => model.mayClose());
    if (!model.dirty) void model.load();
    if (backend.kind === 'local') void model.loadTeam();
  });

  /** The register's principles are named only where there is a register to find them in. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-44
  const registerAnswered = $derived(answersAll(backend, REGISTER_READS));
  $effect(() => {
    if (registerAnswered) functionsOf(backend, wsId)?.follow(backend.workspaceRevision(wsId));
  });
  const registerShown = $derived(registerAnswered && showsFunction(backend, wsId, 'architecture'));

  function close(): void {
    forgetPrinciplesModel(backend.handle, wsId);
    app.screens.forceClose(scope, key);
  }

  async function saveAndClose(): Promise<void> {
    if (await model.save()) close();
    else model.askingLeave = false;
  }

  const LISTS: ReadonlyArray<{ name: ListName; title: string; hint: string; add: string }> = [
    { name: 'principles', title: 'principles-list', hint: 'principles-list-hint', add: 'principles-add' },
    { name: 'boundaries', title: 'boundaries-list', hint: 'boundaries-list-hint', add: 'boundaries-add' },
  ];
  const length = (text: string): number => [...text].length;
</script>

<section class="principles screen-section" aria-labelledby="principles-heading">
  <h2 id="principles-heading" class="visually-hidden">{t('tree-principles')}</h2>
  <p class="hint about">{t('principles-about')}{#if registerShown}{' '}{t('principles-about-register')}{/if}</p>
  <ErrorLine error={model.loadError} onretry={() => void model.load()} />
  {#if model.stored !== null}
    <div class="switch">
      <label>
        <input type="checkbox" role="switch" checked={model.on} aria-checked={model.on} aria-describedby={model.principles.length === 0 ? 'principles-switch-hint' : undefined} onchange={(e) => void model.setOn(e.currentTarget.checked)} />
        {t('principles-switch')}
      </label>
      {#if model.principles.length === 0}<p id="principles-switch-hint" class="hint">{t('principles-switch-guidelines')}</p>{/if}
      {#if model.teamShared}<p class="hint team-shared">{t('principles-team-shared')}</p>{/if}
      <ErrorLine error={model.switchError} />
    </div>

    {#each LISTS as l (l.name)}
      <div class="list" role="group" aria-labelledby={`principles-${l.name}-heading`}>
        <h3 id={`principles-${l.name}-heading`}>{t(l.title)}</h3>
        <p class="hint">{t(l.hint)}</p>
        <ol>
          {#each model.list(l.name) as row, i (row.id)}
            <li>
              <input type="text" aria-label={`${t(l.title)} ${i + 1}`} maxlength={MAX_CHARS} value={row.text} oninput={(e) => model.edit(l.name, row.id, e.currentTarget.value)} />
              {#if length(row.text) >= COUNTER_FROM}<span class="counter" aria-live="polite">{length(row.text)}/{MAX_CHARS}</span>{/if}
              <button type="button" class="icon-button up" aria-label={t('principles-move-up')} title={t('principles-move-up')} disabled={i === 0} onclick={() => model.move(l.name, row.id, -1)}><Icon name="chev" /></button>
              <button type="button" class="icon-button down" aria-label={t('principles-move-down')} title={t('principles-move-down')} disabled={i === model.list(l.name).length - 1} onclick={() => model.move(l.name, row.id, 1)}><Icon name="chev" /></button>
              <button type="button" class="icon-button" aria-label={t('principles-remove')} title={t('principles-remove')} onclick={() => model.remove(l.name, row.id)}><Icon name="remove" /></button>
            </li>
          {/each}
        </ol>
        {#if model.canAdd(l.name)}<button type="button" class="add" onclick={() => model.add(l.name)}><Icon name="plus" />{t(l.add)}</button>{/if}
        {#if model.saveError !== null && model.saveError.list === l.name}<ErrorLine error={model.saveError.error} />{/if}
      </div>
    {/each}

    {#if model.saveError !== null && model.saveError.list === null}<ErrorLine error={model.saveError.error} />{/if}
    <div class="actions">
      <SaveButtons verb={t('principles-save')} blocked={!model.dirty} saving={model.saving} onsave={() => model.save()} />
    </div>

    {#if model.askingLeave}
      <div class="question" role="alertdialog" aria-label={t('principles-leave')}>
        <p>{t('principles-leave')}</p>
        <button type="button" data-default="true" onclick={() => void saveAndClose()}>{t('principles-save')}</button>
        <button type="button" onclick={() => { model.discard(); close(); }}>{t('principles-discard')}</button>
        <button type="button" onclick={() => (model.askingLeave = false)}>{t('principles-cancel')}</button>
      </div>
    {/if}
  {/if}
</section>

<style>
  .principles {
    display: flex;
    flex-direction: column;
    gap: var(--space-md);
    max-width: 860px;
  }
  .switch label {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
  }
  .hint {
    color: var(--color-text-muted);
    margin: var(--space-sm) 0 0;
  }
  .about {
    margin: 0;
  }
  ol {
    list-style: none;
    padding: 0;
    margin: var(--space-sm) 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
  }
  li {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
  }
  li input[type='text'] {
    flex: 1;
  }
  .counter {
    color: var(--color-text-muted);
    font-size: 0.85em;
  }
  .up :global(svg) {
    transform: rotate(-90deg);
  }
  .down :global(svg) {
    transform: rotate(90deg);
  }
  .add {
    display: inline-flex;
    gap: var(--space-sm);
    align-items: center;
  }
  .question {
    display: flex;
    gap: var(--space-sm);
    align-items: center;
    flex-wrap: wrap;
  }
  .question p {
    margin: 0;
  }
</style>
