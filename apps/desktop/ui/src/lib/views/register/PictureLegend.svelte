<script lang="ts">
  // The shapes and lines a picture uses, each with its word (SM-RG-21, SM-RG-30).
  //
  // spec: ordin-desktop/components/ScreensModule#SM-RG-21
  import type { LineStyle } from '../../service-api/register.gen';
  import { t } from '../../i18n/fluent';
  import { type Form, outline } from './picture';

  export interface ShapeKey { form: Form; double?: boolean; dashed?: boolean; word: string }
  let { shapes, lines }: { shapes: ShapeKey[]; lines: { style: LineStyle; word: string }[] } = $props();
  const DASHES: Readonly<Record<LineStyle, string | undefined>> = { solid: undefined, dashed: '8 5', dotted: '1 5', double: undefined };
</script>

<ul class="legend" aria-label={t('register-picture-legend')}>
  {#each shapes as s (s.word)}
    <li><svg viewBox="-2 -2 94 46" width="36" height="18" aria-hidden="true"><path d={outline(s.form, 90, 42).body} stroke-dasharray={s.dashed ? '12 8' : undefined} />{#if outline(s.form, 90, 42).detail !== ''}<path d={outline(s.form, 90, 42).detail} />{/if}{#if s.double}<path d={outline(s.form, 90, 42, 8).body} />{/if}</svg>{s.word}</li>
  {/each}
  {#each lines as l (l.style)}
    <li><svg viewBox="0 0 36 10" width="36" height="10" aria-hidden="true">{#if l.style === 'double'}<path d="M0,3 H34 M0,7 H34" />{:else}<path d="M0,5 H34" stroke-dasharray={DASHES[l.style]} />{/if}<path d="M30,1 L35,5 L30,9" /></svg>{l.word}</li>
  {/each}
</ul>

<style>
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-04) var(--space-md);
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: 13px;
    color: var(--color-text-secondary);
  }
  li {
    display: flex;
    align-items: center;
    gap: var(--space-06);
  }
  path {
    fill: none;
    stroke: currentColor;
    stroke-linecap: round;
    stroke-width: 1.6px;
    vector-effect: non-scaling-stroke;
  }
</style>
