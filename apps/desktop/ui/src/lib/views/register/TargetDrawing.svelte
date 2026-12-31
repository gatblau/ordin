<script lang="ts">
  // The picture of one target (SM-RG-23): its items today, at its date, or both, from `target_view`. An item
  // stays where it is when the switch changes, so what appears and what goes can be seen.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-23
  import { t } from '../../i18n/fluent';
  import type { ReportAnswer, Tier } from '../../service-api/register.gen';
  import type { ServiceError } from '../../service-api/types.gen';
  import ErrorLine from '../ErrorLine.svelte';
  import PictureLegend from './PictureLegend.svelte';
  import PictureView from './PictureView.svelte';
  import type { Entry, LineRow, ViewLink, ViewNode } from './planning-model';
  import PlanningMenu from './PlanningMenu.svelte';
  import type { FileKind, SavedWords, Shot } from './picture-files';
  import { outcome, type RegisterHandle } from './register-model';
  import { type Shown, SHOWN, targetPicture } from './target-picture';

  interface Props {
    handle: RegisterHandle;
    tier: Tier;
    target: string;
    name: string;
    rows: LineRow[];
    /** The ⋯ menu of a line, empty where nothing can be changed. */
    lineEntries: (row: LineRow) => Entry[];
    onopen?: (id: string) => void;
    onsave?: (kind: FileKind) => Promise<SavedWords>;
    /** Something on the target's page has to be read. */
    attention?: boolean;
  }
  let { handle, tier, target, name, rows, lineEntries, onopen, onsave, attention = false }: Props = $props();

  let view = $state<ReturnType<typeof PictureView> | null>(null);
  let shown = $state<Shown>('target');
  let context = $state(true);
  let answer = $state.raw<ReportAnswer | null>(null);
  let error = $state<ServiceError | null>(null);
  $effect(() => {
    let current = true;
    void handle.call('register.report', { tier, key: 'target_view', params: { target, context } }).then((out) => {
      if (!current) return;
      const got = outcome(out);
      answer = got.value ?? answer;
      error = got.error;
    });
    return () => {
      current = false;
    };
  });
  const figure = <T,>(key: string): T[] => (answer?.figures.find((f) => f.key === key)?.value ?? []) as T[];
  const nodes = $derived(figure<ViewNode>('nodes'));
  const picture = $derived(targetPicture(nodes, figure<ViewLink>('links'), rows, shown));
  const nodeOf = $derived(new Map(nodes.map((n) => [n.key, n])));
  const rowOf = $derived(new Map(rows.map((r) => [r.line, r])));
  const entriesOf = (key: string): Entry[] => {
    const row = rowOf.get(nodeOf.get(key)?.line ?? '');
    return row === undefined ? [] : lineEntries(row);
  };
  const menus = $state<Record<string, { openMenu: () => Promise<void> } | null>>({});
  function onkey(e: KeyboardEvent | MouseEvent, key: string): void {
    if (e instanceof KeyboardEvent && e.key !== 'ContextMenu' && !(e.key === 'F10' && e.shiftKey)) return;
    if (entriesOf(key).length === 0) return;
    e.preventDefault();
    void menus[key]?.openMenu();
  }
  function choose(key: string): void {
    const id = nodeOf.get(key)?.id;
    if (id) {
      view?.shrink();
      onopen?.(id);
    }
    else void menus[key]?.openMenu();
  }
  const shapes = $derived(shown === 'both' ? [
    { form: 'square' as const, dashed: true, word: t('register-target-only-today') },
    { form: 'square' as const, double: true, word: t('register-target-only-target') },
  ] : []);
  const styles = $derived(picture.lines.some((l) => l.style === 'dashed') ? [{ style: 'dashed' as const, word: t('register-target-taken') }] : []);

  /** The picture as it is shown, for **Save as PDF…**. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  export const asShown = () => ({ picture, shown });
  /** The picture with the explanation of its shapes, for a file; `null` while there is nothing to save. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  export const shot = (): Shot | null => (picture.blocks.length === 0 ? null : { name, picture, keys: { shapes, lines: styles } });
</script>

{#snippet blockMenu(b: { key: string; title: string })}<PlanningMenu bind:this={menus[b.key]} name={b.title} entries={entriesOf(b.key)} />{/snippet}

{#snippet choices()}
  <div class="fields">
    <fieldset class="switch">
      <legend>{t('register-target-show')}</legend>
      {#each SHOWN as s (s)}<label class:on={shown === s}><input type="radio" name="shown-{target}" value={s} checked={shown === s} onchange={() => (shown = s)} />{t(`register-target-show-${s}`)}</label>{/each}
    </fieldset>
    <label class="tick"><input type="checkbox" name="context" bind:checked={context} /> {t('register-target-show-context')}</label>
    {#if answer?.truncated}<span class="note">{t('register-target-first')}</span>{/if}
  </div>
{/snippet}

<ErrorLine {error} />
{#if nodes.length > 0}
  <PictureView bind:this={view} {name} {choices} {onsave} attention={attention || error !== null} label={t('register-target-picture', { name })} {picture} worded={false} {onkey} onblock={choose} blockMenu={tier === 'local' ? blockMenu : undefined}>
    {#if shapes.length + styles.length > 0}<PictureLegend {shapes} lines={styles} />{/if}
    {#if picture.lines.length > 0}
      <details>
        <summary>{t('register-in-words')}</summary>
        <ul class="in-words">{#each picture.lines as l (l.key)}<li>{l.words}</li>{/each}</ul>
      </details>
    {/if}
  </PictureView>
{/if}

<style>
  .fields {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-sm) var(--space-md);
    align-items: center;
    font-size: 14px;
  }
  .switch {
    display: flex;
    align-items: center;
    border: 0;
    margin: 0;
    padding: 0;
  }
  .switch legend {
    float: left;
    padding: 0;
    margin-inline-end: var(--space-sm);
    font-size: 13px;
    color: var(--color-text-muted);
  }
  .switch label {
    padding: var(--space-06) var(--space-sm);
    border: 1px solid var(--color-border-control);
    border-inline-start-width: 0;
    cursor: pointer;
  }
  .switch label:first-of-type {
    border-inline-start-width: 1px;
    border-start-start-radius: var(--radius-md);
    border-end-start-radius: var(--radius-md);
  }
  .switch label:last-of-type {
    border-start-end-radius: var(--radius-md);
    border-end-end-radius: var(--radius-md);
  }
  .switch label.on {
    background: var(--color-accent-soft);
    font-weight: 600;
  }
  .switch label:focus-within {
    outline: 3px solid var(--color-accent);
    outline-offset: 1px;
  }
  .switch input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  .tick {
    display: flex;
    gap: var(--space-06);
    align-items: center;
  }
  .note {
    color: var(--color-text-muted);
    font-size: 13px;
  }
  .in-words {
    font-size: 14px;
  }
</style>
