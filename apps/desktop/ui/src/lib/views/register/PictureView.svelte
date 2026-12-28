<script lang="ts">
  // A picture of the architecture register (SM-RG-21, SM-RG-23, SM-RG-30): a named region that scrolls in its
  // own box, with Zoom in, Zoom out and Fit at its corner. Its blocks are reached with Tab, its connections
  // with one more Tab, and the arrow keys go through all of them in the order of the words under it.
  //
  // It can be drawn on: a block is dragged to another cell, and from its edge to another block to join them.
  // What a drag means is for the owner to say, through `drag`.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-22
  // spec: ordin-desktop/components/ScreensModule#SM-RG-30
  // **Enlarge** shows the same picture over the whole window: the `dialog` it stands in is opened again as a
  // modal one, so nothing in it is drawn afresh.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-54
  import { onMount, tick, type Snippet, untrack } from 'svelte';

  import { t } from '../../i18n/fluent';
  import Icon from '../../icons/Icon.svelte';
  import IconButton from '../IconButton.svelte';
  import ErrorLine from '../ErrorLine.svelte';
  import type { FileKind, SavedWords } from './picture-files';
  import PlanningMenu from './PlanningMenu.svelte';
  import { outline, pathOf, type Picture, type PictureBlock, type PictureLine, type Point } from './picture';

  interface Drag {
    /** Where the block would land, from the middle of the block at the pointer; `null` when it cannot. */
    cell: (key: string, middle: Point) => { x: number; y: number } | null;
    move: (key: string, middle: Point) => void;
    connect: (from: string, to: string) => void;
  }
  interface Props {
    label: string;
    /** What the picture is of: the title of the enlarged view. */
    name: string;
    picture: Picture;
    /** The switch and choices of the picture, above it. */
    choices?: Snippet;
    /** Saves the picture as a file, from the enlarged view's ⋯ menu. */
    onsave?: (kind: FileKind) => Promise<SavedWords>;
    /** Something outside the picture has to be read, so the enlarged view gives way to it. */
    attention?: boolean;
    /** The block or connection that is chosen. */
    chosen?: string | null;
    drag?: Drag | null;
    /** Whether the connections keep their words in view, or show them on focus and hover only. */
    worded?: boolean;
    onblock?: ((key: string) => void) | null;
    /** A key pressed on a block or connection, or a right click on it. */
    onkey?: (e: KeyboardEvent | MouseEvent, key: string) => void;
    blockMenu?: Snippet<[PictureBlock]>;
    lineMenu?: Snippet<[PictureLine]>;
    children?: Snippet;
  }
  let { label, name, picture, choices, onsave, attention = false, chosen = $bindable(null), drag = null, worded = true, onblock = null, onkey, blockMenu, lineMenu, children }: Props = $props();

  const [LARGEST, STEP] = [2, 1.25];
  /** Below this the words cannot be read, so a large picture starts here and scrolls. */
  const READABLE = 0.7;
  const EDGE = 12;
  const marker = $props.id();
  let box = $state<HTMLElement | null>(null);
  let scale = $state(1);
  let lit = $state<string | null>(null);

  // ---- enlarged ----
  let host = $state<HTMLDialogElement | null>(null);
  let big = $state(false);
  let saved = $state.raw<SavedWords | null>(null);
  /** The scale the picture had on its screen. */
  let before = 1;
  const SMALLEST = $derived(big ? 0.1 : 0.3);
  async function enlarge(): Promise<void> {
    if (host === null) return;
    before = scale;
    saved = null;
    big = true;
    host.close();
    host.showModal();
    await tick();
    scale = bounded(fitting());
    host.querySelector<HTMLElement>('[data-close]')?.focus();
  }
  export function shrink(): void {
    if (!big || host === null) return;
    big = false;
    host.close();
    host.setAttribute('open', '');
    scale = before;
    void tick().then(() => host?.querySelector<HTMLElement>('[data-enlarge]')?.focus());
  }
  $effect(() => {
    if (attention) untrack(shrink);
  });
  function onescape(e: KeyboardEvent): void {
    if (!big || e.key !== 'Escape' || e.defaultPrevented) return;
    e.preventDefault();
    e.stopPropagation();
    shrink();
  }
  const save = (kind: FileKind) => async (): Promise<void> => {
    saved = null;
    saved = (await onsave?.(kind)) ?? null;
  };

  const bounded = (n: number): number => Math.min(LARGEST, Math.max(SMALLEST, n));
  const fitting = (): number => (box === null || box.clientWidth === 0 ? 1 : Math.min(1, (box.clientWidth - 2) / picture.width, (box.clientHeight - 2) / picture.height));
  onMount(() => {
    if (box !== null && box.clientWidth > 0) scale = bounded(Math.max(READABLE, Math.min(1, (box.clientWidth - 2) / picture.width)));
  });

  const stops = (): HTMLElement[] => Array.from(box?.querySelectorAll<HTMLElement>('[data-stop]') ?? []);
  export function focusOn(key: string): void {
    stops().find((s) => s.dataset.stop === key)?.focus();
  }
  function onkeydown(e: KeyboardEvent, key: string): void {
    onkey?.(e, key);
    if (e.defaultPrevented || e.target !== e.currentTarget) return;
    const all = stops();
    const at = all.findIndex((s) => s.dataset.stop === key);
    const to = { ArrowRight: at + 1, ArrowDown: at + 1, ArrowLeft: at - 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    all[Math.min(all.length - 1, Math.max(0, to))]?.focus();
  }
  /** The one connection that Tab stops at; the arrow keys go on from there. */
  const entry = $derived(picture.lines.find((l) => l.key === lit)?.key ?? picture.lines[0]?.key);

  // ---- drawing with the pointer ----
  let pull = $state.raw<{ key: string; joining: boolean; start: Point; now: Point; moved: boolean } | null>(null);
  /** A click that ends a drag chooses nothing. */
  let dragged = false;
  const point = (e: PointerEvent | MouseEvent): Point => {
    const at = box?.querySelector('.drawing')?.getBoundingClientRect();
    return [(e.clientX - (at?.left ?? 0)) / scale, (e.clientY - (at?.top ?? 0)) / scale];
  };
  const onEdge = (b: PictureBlock, [x, y]: Point): boolean => Math.min(x - b.x, b.x + b.width - x, y - b.y, b.y + b.height - y) <= EDGE;
  const under = ([x, y]: Point): PictureBlock | undefined => picture.blocks.find((b) => x >= b.x && x <= b.x + b.width && y >= b.y && y <= b.y + b.height);
  const held = $derived(pull === null ? undefined : picture.blocks.find((b) => b.key === pull?.key));
  const middle = $derived<Point | null>(pull === null || held === undefined ? null : [held.x + held.width / 2 + pull.now[0] - pull.start[0], held.y + held.height / 2 + pull.now[1] - pull.start[1]]);
  const landing = $derived(pull !== null && pull.moved && !pull.joining && middle !== null ? (drag?.cell(pull.key, middle) ?? null) : null);
  const reached = $derived(pull !== null && pull.moved && pull.joining ? under(pull.now) : undefined);
  function onpointerdown(e: PointerEvent, b: PictureBlock): void {
    dragged = false;
    if (drag === null || e.button !== 0) return;
    const at = point(e);
    pull = { key: b.key, joining: onEdge(b, at), start: at, now: at, moved: false };
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
  }
  function onpointermove(e: PointerEvent, b: PictureBlock): void {
    const at = point(e);
    if (pull === null) {
      if (drag !== null) (e.currentTarget as HTMLElement).classList.toggle('edge', onEdge(b, at));
      return;
    }
    pull = { ...pull, now: at, moved: pull.moved || Math.hypot(at[0] - pull.start[0], at[1] - pull.start[1]) > 4 };
  }
  function onpointerup(): void {
    const [done, where, on] = [pull, middle, reached];
    pull = null;
    if (done === null || !done.moved) return;
    dragged = true;
    if (!done.joining && where !== null) drag?.move(done.key, where);
    else if (done.joining && on !== undefined && on.key !== done.key) drag?.connect(done.key, on.key);
  }
  function choose(key: string): void {
    if (dragged) {
      dragged = false;
      return;
    }
    onblock?.(key);
  }
  function chooseLine(key: string): void {
    chosen = chosen === key ? null : key;
    lit = key;
  }
  function onfocusout(e: FocusEvent): void {
    if (e.relatedTarget instanceof Node && (e.currentTarget as HTMLElement).contains(e.relatedTarget)) return;
    lit = null;
  }
</script>

{#snippet zoom()}
    <button type="button" class="icon-button" aria-label={t('register-zoom-in')} title={t('register-zoom-in')} disabled={scale >= LARGEST} onclick={() => (scale = bounded(scale * STEP))}><Icon name="zoom-in" /></button>
    <button type="button" class="icon-button" aria-label={t('register-zoom-out')} title={t('register-zoom-out')} disabled={scale <= SMALLEST} onclick={() => (scale = bounded(scale / STEP))}><Icon name="zoom-out" /></button>
    <button type="button" class="icon-button" aria-label={t('register-zoom-fit')} title={t('register-zoom-fit')} onclick={() => (scale = bounded(fitting()))}><Icon name="expand" /></button>
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (Escape closes the enlarged view, as it does every dialog) -->
<dialog open class="picture" class:big role={big ? 'dialog' : 'group'} aria-label={big ? label : undefined} bind:this={host} onkeydown={onescape} oncancel={(e) => { e.preventDefault(); shrink(); }}>
  {#if big}
    <div class="bar">
      <h3>{name}</h3>
      {@render choices?.()}
      <span class="acts">
        {@render zoom()}
        {#if onsave}<PlanningMenu {name} entries={[{ label: 'register-save-pdf', run: () => void save('pdf')() }, { label: 'register-save-png', run: () => void save('png')() }, { label: 'register-save-drawio', run: () => void save('drawio')() }]} />{/if}
        <IconButton icon="remove" close label={t('register-enlarge-close')} onclick={shrink} />
      </span>
    </div>
    {#if saved !== null}<ErrorLine error={saved.error} />{/if}
    <p class="saved" role="status">{saved?.said ?? ''}</p>
  {:else}{@render choices?.()}{/if}
  <div class="frame">
  {#if !big}<div class="tools">{@render zoom()}{#if picture.blocks.length > 0}<button type="button" class="icon-button" data-enlarge aria-label={t('register-enlarge')} title={t('register-enlarge')} onclick={() => void enlarge()}><Icon name="enlarge" /></button>{/if}</div>{/if}
  <div class="scroll" class:open={drag !== null} role="region" aria-label={label} bind:this={box}>
    <div class="drawing" class:joining={pull?.joining} style:width="{picture.width * scale}px" style:height="{picture.height * scale}px" style:--scale={scale}>
      <svg width={picture.width * scale} height={picture.height * scale} viewBox="0 0 {picture.width} {picture.height}" aria-hidden="true">
        <defs><marker id="head-{marker}" viewBox="0 0 8 8" refX="7.5" refY="4" markerWidth="9" markerHeight="9" markerUnits="userSpaceOnUse" orient="auto"><path d="M0,0 L8,4 L0,8 z" /></marker></defs>
        {#if landing !== null && held !== undefined}<rect class="landing" x={landing.x} y={landing.y} width={held.width} height={held.height} rx="4" />{/if}
        {#each picture.lines as l (l.key)}
          {@const d = pathOf(l.points)}
          <!-- svelte-ignore a11y_no_static_element_interactions (the connection itself is in the list below) -->
          <g class="line {l.style}" class:lit={lit === l.key || chosen === l.key} data-line={l.key} onpointerenter={() => (lit = l.key)} onpointerleave={() => (lit = null)}>
            <path class="hit" {d} />
            <path class="stroke" {d} />
            {#if l.style === 'double'}<path class="between" {d} />{/if}
            <path class="tip" {d} marker-end="url(#head-{marker})" />
          </g>
        {/each}
        {#each picture.blocks as b (b.key)}
          {@const o = outline(b.form, b.width, b.height)}
          <g class="block tone-{b.tone}" class:dashed={b.dashed} class:reached={reached?.key === b.key} data-form={b.form} transform="translate({b.x} {b.y})">
            <path class="body" d={o.body} />
            {#if o.detail !== ''}<path class="detail" d={o.detail} />{/if}
            {#if b.double}<path class="detail" d={outline(b.form, b.width, b.height, 4).body} />{/if}
          </g>
        {/each}
        {#if pull !== null && pull.moved && pull.joining}<path class="pulled" d="M{pull.start[0]},{pull.start[1]} L{pull.now[0]},{pull.now[1]}" />{/if}
        {#if landing !== null && held !== undefined && middle !== null}<rect class="ghost" x={middle[0] - held.width / 2} y={middle[1] - held.height / 2} width={held.width} height={held.height} rx="4" />{/if}
      </svg>
      {#each picture.headings as h (h.text)}<span class="heading" style:left="{h.x * scale}px" style:top="{h.y * scale}px" style:width="{h.width * scale}px">{h.text}</span>{/each}
      <ul class="blocks">
        {#each picture.blocks as b (b.key)}
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions (dragging has its keyboard form in the block's ⋯ menu) -->
          <li data-key={b.key} data-form={b.form} oncontextmenu={(e) => onkey?.(e, b.key)} style:left="{b.x * scale}px" style:top="{b.y * scale}px" style:width="{b.width * scale}px" style:height="{b.height * scale}px">
            {#snippet words()}<strong>{b.title}</strong>{#each b.lines as line, n (n)}<span class:tone={n > 0} class="words tone-{n > 0 ? b.tone : 'plain'}">{line}</span>{/each}{/snippet}
            {#if onblock !== null}
              <button type="button" class="node" class:chosen={chosen === b.key} data-stop={b.key} title={b.title} onclick={() => choose(b.key)} onkeydown={(e) => onkeydown(e, b.key)} onpointerdown={(e) => onpointerdown(e, b)} onpointermove={(e) => onpointermove(e, b)} {onpointerup} onpointercancel={() => (pull = null)}>{@render words()}</button>
            {:else}
              <!-- svelte-ignore a11y_no_noninteractive_tabindex (every block is reached with the keyboard) -->
              <div class="node" role="group" aria-label={[b.title, ...b.lines].join(', ')} data-stop={b.key} title={b.title} tabindex="0" onkeydown={(e) => onkeydown(e, b.key)}>{@render words()}</div>
            {/if}
            {#if blockMenu}<span class="menu">{@render blockMenu(b)}</span>{/if}
          </li>
        {/each}
      </ul>
      <ul class="lines">
        {#each picture.lines as l (l.key)}
          <li data-key={l.key} oncontextmenu={(e) => onkey?.(e, l.key)} style:left="{l.at[0] * scale}px" style:top="{l.at[1] * scale}px" class:quiet={!worded && lit !== l.key && chosen !== l.key} onfocusin={() => (lit = l.key)} {onfocusout} onpointerenter={() => (lit = l.key)} onpointerleave={(e) => { if (!e.currentTarget.contains(document.activeElement)) lit = null; }}>
            <div class="said" role="button" aria-pressed={chosen === l.key} aria-label={l.words} title={l.words} data-stop={l.key} tabindex={entry === l.key ? 0 : -1} onclick={() => chooseLine(l.key)} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); chooseLine(l.key); } else onkeydown(e, l.key); }}>{#if worded || lit === l.key || chosen === l.key}{l.label}{/if}</div>
            {#if lineMenu && (lit === l.key || chosen === l.key)}{@render lineMenu(l)}{/if}
          </li>
        {/each}
      </ul>
    </div>
  </div>
  </div>
  <div class="under">{@render children?.()}</div>
</dialog>

<style>
  .picture {
    position: static;
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    inline-size: auto;
    max-inline-size: none;
    max-block-size: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: transparent;
    color: inherit;
  }
  .picture.big {
    position: fixed;
    inset: 0;
    box-sizing: border-box;
    inline-size: 100vw;
    block-size: 100dvh;
    padding: var(--space-md);
    background: var(--color-surface);
  }
  .frame {
    position: relative;
    min-block-size: 0;
  }
  .big .frame {
    flex: 1;
    display: flex;
  }
  .bar,
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-sm) var(--space-md);
  }
  .acts {
    gap: var(--space-06);
    margin-inline-start: auto;
  }
  .bar h3,
  .saved {
    margin: 0;
  }
  .saved:empty {
    display: none;
  }
  .under {
    display: contents;
  }
  .big .under {
    display: flex;
    flex-direction: column;
    gap: var(--space-sm);
    max-block-size: 25dvh;
    overflow: auto;
  }
  .tools {
    position: absolute;
    inset-block-start: var(--space-06);
    inset-inline-end: var(--space-14);
    z-index: 2;
    display: flex;
    background: var(--color-surface);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
  }
  .scroll {
    overflow: auto;
    max-block-size: max(24rem, calc(100dvh - 22rem));
    border: 1px solid var(--color-line);
    border-radius: var(--radius-md);
    background: var(--color-background);
  }
  .big .scroll {
    flex: 1;
    max-block-size: none;
  }
  .big .drawing {
    margin-inline: auto;
  }
  /* Room to drag a block past the last one. */
  .scroll.open {
    padding: 0 6rem 5rem 0;
  }
  .drawing {
    position: relative;
    font-size: calc(13px * var(--scale));
    line-height: 1.25;
  }
  svg {
    position: absolute;
    inset: 0;
    overflow: visible;
  }
  .stroke,
  .between,
  .tip,
  .pulled {
    fill: none;
    stroke-width: 1.6px;
    stroke: var(--color-border-control);
  }
  .tip {
    stroke: none;
  }
  .hit {
    fill: none;
    stroke: transparent;
    stroke-width: 12px;
    pointer-events: stroke;
  }
  marker path {
    fill: var(--color-text-secondary);
  }
  .dashed .stroke,
  .pulled {
    stroke-dasharray: 8 5;
  }
  .dotted .stroke {
    stroke-dasharray: 1 5;
    stroke-width: 2.4px;
    stroke-linecap: round;
  }
  .double .stroke {
    stroke-width: 5px;
  }
  .double .between {
    stroke: var(--color-background);
    stroke-width: 2px;
  }
  .lit .stroke,
  .pulled {
    stroke: var(--color-accent);
  }
  .body,
  .detail {
    fill: var(--color-surface);
    stroke: var(--color-text-secondary);
    stroke-width: 1.4px;
  }
  .detail {
    fill: none;
  }
  .block.dashed .body {
    stroke-dasharray: 6 4;
  }
  .tone-main .body { fill: var(--color-accent-soft); stroke: var(--color-accent); }
  .tone-good .body { fill: var(--color-done-soft); stroke: var(--color-done); }
  .tone-waiting .body { fill: var(--color-waiting-soft); stroke: var(--color-waiting); }
  .tone-danger .body { fill: var(--color-danger-soft); stroke: var(--color-danger); }
  .tone-quiet .body { fill: var(--color-background); stroke: var(--color-line-strong); }
  .reached .body {
    stroke: var(--color-accent);
    stroke-width: 3px;
  }
  .landing,
  .ghost {
    fill: var(--color-accent-soft);
    stroke: var(--color-accent);
    stroke-dasharray: 5 4;
  }
  .ghost {
    fill-opacity: 0.6;
    stroke-dasharray: none;
  }
  .heading {
    position: absolute;
    font-weight: 600;
    color: var(--color-text-secondary);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    position: absolute;
  }
  .node {
    inline-size: 100%;
    block-size: 100%;
    min-block-size: 0;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    align-items: stretch;
    justify-content: center;
    gap: 0;
    padding: calc(4px * var(--scale)) calc(22px * var(--scale));
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--color-text);
    font-size: inherit;
    line-height: inherit;
    text-align: center;
    overflow: hidden;
    touch-action: none;
  }
  li:is([data-form='screen'], [data-form='drum']) .node {
    padding-block-start: calc(12px * var(--scale));
  }
  .node.chosen {
    outline: 3px solid var(--color-accent);
    outline-offset: 1px;
  }
  .node:global(.edge) {
    cursor: crosshair;
  }
  .node > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .node strong {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .words {
    font-size: 0.86em;
  }
  .words.tone {
    font-weight: 600;
  }
  .words.tone-good { color: var(--color-done-text); }
  .words.tone-waiting { color: var(--color-waiting-text); }
  .words.tone-danger { color: var(--color-danger); }
  .words.tone-quiet { color: var(--color-text-muted); font-weight: 400; }
  .menu {
    position: absolute;
    inset-block-start: 0;
    inset-inline-end: 0;
  }
  .menu :global(.icon-button) {
    inline-size: calc(26px * max(0.7, var(--scale)));
    block-size: calc(26px * max(0.7, var(--scale)));
    min-block-size: 0;
    padding: 0;
  }
  .lines li {
    display: flex;
    align-items: center;
    justify-content: center;
    /* Without a size of its own it is centred on its place, and a menu in it is not cut off by a transform. */
    inline-size: 0;
    block-size: 0;
  }
  .lines li:is(:hover, :focus-within) {
    z-index: 1;
  }
  .said {
    padding-inline: 3px;
    border-radius: var(--radius-sm);
    background: var(--color-background);
    font-size: 0.86em;
    white-space: nowrap;
    color: var(--color-text-secondary);
    cursor: pointer;
  }
  /* A connection whose words are not in view keeps a small mark to point at. */
  .quiet .said {
    flex: none;
    inline-size: 12px;
    block-size: 12px;
    padding: 0;
    border-radius: 50%;
    background: transparent;
  }
</style>
