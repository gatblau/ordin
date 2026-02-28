<script lang="ts">
  // A workflow drawn as a read-only flowchart, with its key (SM-WF-8, SM-WF-9). It has no handlers: it is
  // for reading only (UX-A38, UX-A39); the numbered list stays the way to change the workflow.
  //
  // spec: ordin-desktop/components/ScreensModule#SM-WF-8
  // spec: ordin-desktop/components/ScreensModule#SM-WF-9
  import { t } from '../../i18n/fluent';
  import type { WorkflowFileStep } from '../../service-api/types.gen';
  import { DIAGRAM_KINDS, type DiagramKind, type DiagramShape, type DiagramWords, layoutDiagram } from './workflow-diagram';

  let { name, steps, words }: { name: string; steps: WorkflowFileStep[]; words: DiagramWords } = $props();

  const MARGIN = 8;
  const layout = $derived(layoutDiagram(steps, words));
  const arrowId = `wf-arrow-${Math.random().toString(36).slice(2, 10)}`;
  const framed = (kind: DiagramKind): boolean => kind === 'each' || kind === 'until';

  /** The outline of a shape of each kind: diamond and hexagon as polygons, the rest as boxes. */
  function points(s: DiagramShape): string {
    const { x, y, width: w, height: h } = s;
    if (s.kind === 'if') return `${x + w / 2},${y} ${x + w},${y + h / 2} ${x + w / 2},${y + h} ${x},${y + h / 2}`;
    const n = 14;
    return `${x + n},${y} ${x + w - n},${y} ${x + w},${y + h / 2} ${x + w - n},${y + h} ${x + n},${y + h} ${x},${y + h / 2}`;
  }
  const keyWords: Record<DiagramKind, string> = {
    agent: 'workflow-key-agent',
    ask: 'workflow-key-ask',
    if: 'workflow-key-if',
    me: 'workflow-key-me',
    each: 'workflow-key-each',
    until: 'workflow-key-until',
    call: 'workflow-key-call',
  };
</script>

<div class="diagram" data-testid="workflow-diagram">
  <svg
    role="img"
    aria-label={t('workflow-diagram-name', { name })}
    width={layout.width + 2 * MARGIN}
    height={layout.height + 2 * MARGIN}
    viewBox={`${-MARGIN} ${-MARGIN} ${layout.width + 2 * MARGIN} ${layout.height + 2 * MARGIN}`}
  >
    <defs>
      <marker id={arrowId} viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
        <path class="arrow-head" d="M 0 0 L 10 5 L 0 10 z" />
      </marker>
    </defs>
    {#each layout.shapes as s, i (i)}
      <g class={`shape kind-${s.kind}`} data-kind={s.kind}>
        <title>{s.full}</title>
        {#if s.kind === 'if' || s.kind === 'me'}
          <polygon points={points(s)} />
        {:else}
          <rect x={s.x} y={s.y} width={s.width} height={s.height} rx={s.kind === 'until' ? 20 : s.kind === 'each' ? 4 : 8} />
          {#if s.kind === 'call'}<rect class="inner" x={s.x + 4} y={s.y + 4} width={s.width - 8} height={s.height - 8} rx="5" />{/if}
          {#if s.kind === 'ask'}<path class="flag" d={`M ${s.x + s.width - 18} ${s.y} L ${s.x + s.width - 8} ${s.y} Q ${s.x + s.width} ${s.y} ${s.x + s.width} ${s.y + 8} L ${s.x + s.width} ${s.y + 18} Z`} />{/if}
        {/if}
        <text x={s.x + s.width / 2} y={s.y + (framed(s.kind) ? 25 : s.height / 2 + 5)} text-anchor="middle">{s.text}</text>
      </g>
    {/each}
    {#each layout.lines as l, i (i)}
      <line class="link" x1={l.x1} y1={l.y1} x2={l.x2} y2={l.y2} marker-end={l.arrow ? `url(#${arrowId})` : undefined} />
    {/each}
    {#each layout.pills as p, i (i)}
      <g class="pill">
        <rect x={p.x} y={p.y} width={p.width} height="22" rx="11" />
        <text x={p.x + p.width / 2} y={p.y + 15} text-anchor="middle">{p.text}</text>
      </g>
    {/each}
    {#each layout.notes as n, i (i)}
      <text class="carry-on" x={n.x} y={n.y} text-anchor="middle">{t('workflow-diagram-carry-on')}</text>
    {/each}
  </svg>
</div>
<ul class="key" aria-label={t('workflow-diagram-key')}>
  {#each DIAGRAM_KINDS as kind (kind)}
    <li><span class={`swatch kind-${kind}`} aria-hidden="true"></span>{t(keyWords[kind])}</li>
  {/each}
</ul>

<style>
  /* The diagram scrolls inside its own box when its paths are wider than the screen. */
  .diagram {
    overflow-x: auto;
    max-inline-size: 100%;
  }
  svg {
    display: block;
    font-size: 12px;
    font-family: var(--font-body);
  }
  .shape rect,
  .shape polygon,
  .shape path {
    stroke-width: 1.5;
  }
  .shape text,
  .pill text {
    fill: var(--color-diagram-ink);
  }
  .kind-agent rect { fill: var(--color-diagram-agent-fill); stroke: var(--wf-agent); }
  .kind-ask rect { fill: var(--color-diagram-ask-fill); stroke: var(--wf-ask); }
  .kind-ask .flag { fill: var(--wf-ask); stroke: var(--wf-ask); }
  .kind-if polygon { fill: var(--color-diagram-if-fill); stroke: var(--wf-if); }
  .kind-me polygon { fill: var(--color-diagram-me-fill); stroke: var(--wf-me); }
  .kind-each rect { fill: var(--color-diagram-each-fill); stroke: var(--wf-each); stroke-dasharray: 6 4; }
  .kind-until rect { fill: var(--color-diagram-until-fill); stroke: var(--wf-until); }
  .kind-call rect { fill: var(--color-diagram-call-fill); stroke: var(--wf-call); }
  .kind-call .inner { fill: none; }
  .pill rect { fill: var(--color-diagram-path-fill); stroke: var(--wf-path); }
  .link {
    stroke: var(--color-line-strong);
    stroke-width: 1.5;
  }
  .arrow-head {
    fill: var(--color-line-strong);
  }
  .carry-on {
    fill: var(--color-text-muted);
    font-style: italic;
  }
  .key {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-06) var(--space-14);
    font-size: 13px;
  }
  .key li {
    display: inline-flex;
    align-items: center;
    gap: var(--space-06);
  }
  .swatch {
    inline-size: 18px;
    block-size: 12px;
    border: 1.5px solid;
    border-radius: var(--radius-sm);
  }
  .swatch.kind-agent { background: var(--color-diagram-agent-fill); border-color: var(--wf-agent); }
  .swatch.kind-ask { background: var(--color-diagram-ask-fill); border-color: var(--wf-ask); border-top-right-radius: 0; }
  .swatch.kind-if { background: var(--color-diagram-if-fill); border-color: var(--wf-if); transform: rotate(45deg) scale(0.7); }
  .swatch.kind-me { background: var(--color-diagram-me-fill); border-color: var(--wf-me); clip-path: polygon(25% 0, 75% 0, 100% 50%, 75% 100%, 25% 100%, 0 50%); }
  .swatch.kind-each { background: var(--color-diagram-each-fill); border-color: var(--wf-each); border-style: dashed; }
  .swatch.kind-until { background: var(--color-diagram-until-fill); border-color: var(--wf-until); border-radius: var(--radius-pill); }
  .swatch.kind-call { background: var(--color-diagram-call-fill); border-color: var(--wf-call); border-style: double; border-width: 3px; }
</style>
