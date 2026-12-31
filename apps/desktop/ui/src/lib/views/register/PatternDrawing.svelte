<script lang="ts">
  // The picture of one pattern (SM-RG-21) and drawing on it (SM-RG-22). A block is moved by dragging it, or
  // with the arrow keys after **Move**; Enter keeps it and Escape puts it back. Each move is saved at once,
  // and a refused one is undone here.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-21
  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  import { type Snippet, tick } from 'svelte';

  import { t } from '../../i18n/fluent';
  import type { Pattern, PatternLink, PatternRole, Place2 as Place } from '../../service-api/register.gen';
  import { APPLICATION, BLOCKS, cellAt, cornerOf, FORMS, LINKS, nextFree, patternPicture, STYLES } from './pattern-picture';
  import type { FileKind, SavedWords, Shot } from './picture-files';
  import type { Entry, RoleRow } from './planning-model';
  import PictureLegend from './PictureLegend.svelte';
  import PictureView from './PictureView.svelte';
  import PlanningMenu from './PlanningMenu.svelte';
  import { kebab } from './register-model';

  interface Props {
    pattern: Pattern;
    roles: PatternRole[];
    links: PatternLink[];
    shown: { name: string; results: ReadonlyMap<string, RoleRow> } | null;
    editable: boolean;
    /** The ⋯ menu of a block, without **Move**, and that of a connection. */
    blockEntries: (key: string) => Entry[];
    lineEntries: (id: string) => Entry[];
    /** Whether a block may be moved: one whose record needs a choice may not. */
    movable: (key: string) => boolean;
    /** Saves a block's cell; `false` when the register refused it. */
    onplace: (key: string, place: Place) => Promise<boolean>;
    onconnect: (from: string, to: string) => void;
    /** Shows what is behind a block, when an application is chosen. */
    onblock: (key: string) => void;
    /** **Show for**, which stands above the picture. */
    choices?: Snippet;
    onsave?: (kind: FileKind) => Promise<SavedWords>;
    /** Something on the pattern's page has to be read. */
    attention?: boolean;
  }
  let { pattern, roles, links, shown, editable, blockEntries, lineEntries, movable, onplace, onconnect, onblock, choices, onsave, attention = false }: Props = $props();

  let moved = $state.raw<ReadonlyMap<string, Place>>(new Map());
  let moving = $state.raw<{ key: string; from: Place; at: Place } | null>(null);
  let view = $state<ReturnType<typeof PictureView> | null>(null);
  const menus = $state<Record<string, { openMenu: () => Promise<void> } | null>>({});

  const places = $derived(moving === null ? moved : new Map([...moved, [moving.key, moving.at]]));
  const picture = $derived(patternPicture({ pattern, roles, links, shown, moved: places }));
  const drawing = $derived(editable && shown === null);
  const nameOf = (key: string): string => picture.blocks.find((b) => b.key === key)?.title ?? '';

  const kinds = $derived(BLOCKS.filter((b) => roles.some((r) => (r.block ?? 'service') === b)));
  const shapes = $derived([
    { form: 'square' as const, double: true, word: t('register-block-application') },
    ...kinds.map((b) => ({ form: FORMS[b], word: t(`register-block-${kebab(b)}`) })),
    ...(roles.some((r) => !r.required) ? [{ form: 'square' as const, dashed: true, word: t('register-role-optional') }] : []),
  ]);
  const styles = $derived(LINKS.filter((k) => links.some((l) => l.link === k)).map((k) => ({ style: STYLES[k], word: t(`register-link-${kebab(k)}`) })));

  /** The block stays where it was put while the register saves it, and goes back when it is refused. */
  async function put(key: string, place: Place): Promise<void> {
    moved = new Map([...moved, [key, place]]);
    await onplace(key, place);
    moved = new Map([...moved].filter(([k]) => k !== key));
  }
  export async function move(key: string): Promise<void> {
    await tick();
    const at = picture.cells.get(key);
    if (at === undefined) return;
    moving = { key, from: at, at };
    await tick();
    view?.focusOn(key);
  }
  const STEPS: Readonly<Record<string, Place>> = { ArrowLeft: { column: -1, row: 0 }, ArrowRight: { column: 1, row: 0 }, ArrowUp: { column: 0, row: -1 }, ArrowDown: { column: 0, row: 1 } };
  function onkey(e: KeyboardEvent | MouseEvent, key: string): void {
    const pressed = e instanceof KeyboardEvent ? e.key : 'ContextMenu';
    if (moving !== null && e instanceof KeyboardEvent) {
      const step = STEPS[pressed];
      if (step === undefined && pressed !== 'Enter' && pressed !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      const now = moving;
      if (step !== undefined) moving = { ...now, at: nextFree(picture.cells, now.key, now.at, step) ?? now.at };
      else {
        moving = null;
        if (pressed === 'Enter' && (now.at.column !== now.from.column || now.at.row !== now.from.row)) void put(now.key, now.at);
      }
      // The blocks are drawn in the order of their cells, so the one that moved is drawn again.
      void tick().then(() => view?.focusOn(now.key));
      return;
    }
    if (pressed !== 'ContextMenu' && !(pressed === 'F10' && e.shiftKey)) return;
    if (!drawing) return;
    e.preventDefault();
    void menus[key]?.openMenu();
  }
  const free = (key: string, [x, y]: [number, number]): Place | null => {
    const at = cellAt(x, y);
    const other = at !== null && [...picture.cells].some(([k, p]) => k !== key && p.column === at.column && p.row === at.row);
    return other || !movable(key) ? null : at;
  };
  const drag = {
    cell: (key: string, middle: [number, number]) => {
      const at = free(key, middle);
      return at === null ? null : cornerOf(at);
    },
    move: (key: string, middle: [number, number]) => {
      const at = free(key, middle);
      const was = picture.cells.get(key);
      if (at !== null && (at.column !== was?.column || at.row !== was.row)) void put(key, at);
    },
    connect: (from: string, to: string) => onconnect(from, to),
  };
  const entriesOf = (key: string): Entry[] => {
    const all = blockEntries(key);
    if (!movable(key)) return all;
    const last = all.findIndex((e) => e.danger);
    const entry = { label: 'register-block-move', run: () => void move(key) };
    return last < 0 ? [...all, entry] : [...all.slice(0, last), entry, ...all.slice(last)];
  };

  /** The picture as it is shown, for **Save as PDF…**. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-29
  export const asShown = () => picture;
  /** The picture with the explanation of its shapes, for a file; `null` while there is nothing to save. */
  // spec: ordin-desktop/components/ScreensModule#SM-RG-55
  export const shot = (): Shot | null => (picture.blocks.length === 0 ? null : { name: pattern.name, picture, keys: { shapes, lines: styles } });
</script>

{#snippet blockMenu(b: { key: string; title: string })}<PlanningMenu bind:this={menus[b.key]} name={b.title} entries={entriesOf(b.key)} />{/snippet}
{#snippet lineMenu(l: { key: string; words: string })}<PlanningMenu bind:this={menus[l.key]} name={l.words} entries={lineEntries(l.key)} />{/snippet}

<PictureView
  bind:this={view} name={pattern.name} {choices} {onsave} {attention} label={t('register-pattern-picture', { name: pattern.name })} {picture} {onkey} drag={drawing ? drag : null}
  blockMenu={drawing ? blockMenu : undefined} lineMenu={drawing ? lineMenu : undefined}
  onblock={drawing ? (key) => void menus[key]?.openMenu() : shown !== null ? (key) => { view?.shrink(); onblock(key); } : null}
>
  {#if roles.length === 0}<p class="note" data-testid="picture-empty">{t('register-roles-empty')}</p>{/if}
  <p class="note" role="status" data-testid="moving">{#if moving !== null}{t('register-block-moving', { name: nameOf(moving.key), column: moving.at.column + 1, row: moving.at.row + 1 })}{/if}</p>
  {#if drawing && roles.length > 0 && moving === null}<p class="note">{t('register-picture-drag')}</p>{/if}
  <PictureLegend {shapes} lines={styles} />
  {#if picture.lines.length > 0}
    <details>
      <summary>{t('register-links-in-words')}</summary>
      <ul class="in-words">{#each picture.lines as l (l.key)}<li>{l.words}</li>{/each}</ul>
    </details>
  {/if}
</PictureView>

<style>
  .note {
    margin: 0;
    color: var(--color-text-muted);
    font-size: 13px;
  }
  .note:empty {
    display: none;
  }
  .in-words {
    font-size: 14px;
  }
</style>
