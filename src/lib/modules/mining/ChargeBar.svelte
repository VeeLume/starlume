<script lang="ts">
  // The charge bar in numbered steps in the game's colours: nothing below the
  // window, green inside, red above, and beside each step what to do there.
  // `acts` replaces the instructions (a crew support's); it is as high as its
  // place allows.
  import { stepLabel, type Step } from "./format";

  let {
    steps,
    acts = null,
    height = 320,
  }: {
    steps: Step[];
    /** One instruction per step, in place of the steps' own. */
    acts?: string[] | null;
    height?: number;
  } = $props();

  const W = 340;
  const PAD = 7;
  const X = 36;
  const BW = 84;
  const LX = X + BW + 20;
  const GAP = 28;

  const H = $derived(Math.max(height, steps.length * GAP + 20));
  const y = (c: number) => PAD + (1 - c) * (H - 2 * PAD);

  const segs = $derived(
    steps.map((s, i) => {
      const top = y(s.to) + (s.to < 1 ? 1 : 0);
      const bot = y(s.from) - (s.from > 0 ? 1 : 0);
      return { s, i, top, bot, mid: (top + bot) / 2, act: acts?.[i] ?? s.act };
    }),
  );
  // Labels at their step's middle, pushed apart so they never overlap.
  const labels = $derived.by(() => {
    const lab = segs.filter((g) => g.act).map((g) => ({ ...g, ly: g.mid })).sort((a, b) => a.mid - b.mid);
    for (let k = 1; k < lab.length; k++) lab[k].ly = Math.max(lab[k].ly, lab[k - 1].ly + GAP);
    const over = (lab.at(-1)?.ly ?? 0) - (H - PAD - 6);
    if (over > 0) {
      lab[lab.length - 1].ly -= over;
      for (let k = lab.length - 2; k >= 0; k--) lab[k].ly = Math.min(lab[k].ly, lab[k + 1].ly - GAP);
    }
    return lab;
  });
  // Ticks that would touch merge.
  const ticks = $derived.by(() => {
    const all = [...new Set([0, ...steps.flatMap((s) => [s.from, s.to]), 1])].sort((a, b) => a - b);
    const out: number[] = [];
    for (const c of all) if (!out.length || y(out[out.length - 1]) - y(c) >= 14) out.push(c);
    return out;
  });
  // The window's ring: around both halves when it is kept in two settings.
  const windowSeg = $derived.by(() => {
    const good = segs.filter((g) => g.s.tone === "good");
    return good.length ? { top: Math.min(...good.map((g) => g.top)), bot: Math.max(...good.map((g) => g.bot)) } : null;
  });
</script>

<svg viewBox="0 0 {W} {H}" width={W} height={H} role="img" aria-label="The charge bar in {steps.length} steps">
  {#each ticks as c (c)}
    <text class="tl" x={X - 8} y={y(c) + 4} text-anchor="end">{Math.round(c * 100)}</text>
  {/each}
  {#each segs as g (g.i)}
    <rect class="s-{g.s.tone}" x={X} y={g.top} width={BW} height={Math.max(2, g.bot - g.top)} rx="3" />
    {#if g.bot - g.top > 15}
      <text class="num" x={X + BW / 2} y={g.mid + 4.5} text-anchor="middle">{stepLabel(g.s)}</text>
    {/if}
  {/each}
  {#if windowSeg}
    <rect class="ring" x={X - 3} y={windowSeg.top - 3} width={BW + 6} height={windowSeg.bot - windowSeg.top + 6} rx="5" />
  {/if}
  {#each labels as g (g.i)}
    <path class="lead" d="M{X + BW + 6},{g.mid} L{X + BW + 11},{g.mid} L{LX - 6},{g.ly}" />
    <text class="act t-{g.s.tone}" class:long={g.act.length > 18} x={LX} y={g.ly + 5}>{g.act}</text>
  {/each}
</svg>

<style>
  svg {
    display: block;
    max-width: 100%;
  }
  text {
    font-family: var(--font-sans);
    font-variant-numeric: tabular-nums;
  }
  .lead {
    stroke: var(--text-faint);
    fill: none;
  }
  .tl {
    font-size: 0.75rem;
    fill: var(--text-dim);
  }
  .s-climb {
    fill: color-mix(in srgb, var(--text) 12%, transparent);
  }
  .s-good {
    fill: color-mix(in srgb, var(--success) 70%, transparent);
  }
  .s-warn1 {
    fill: color-mix(in srgb, var(--destructive) 30%, transparent);
  }
  .s-warn2 {
    fill: color-mix(in srgb, var(--destructive) 48%, transparent);
  }
  .s-bad {
    fill: color-mix(in srgb, var(--destructive) 70%, transparent);
  }
  .ring {
    fill: none;
    stroke: var(--success);
    stroke-width: 2;
  }
  .num {
    font-size: 0.9375rem;
    font-weight: var(--weight-semibold);
    fill: var(--text-strong);
  }
  .act {
    font-size: 0.9375rem;
    font-weight: 500;
    fill: var(--text);
  }
  .t-good {
    font-size: 1.25rem;
    font-weight: var(--weight-semibold);
    fill: var(--success-text);
  }
  .long {
    font-size: 0.9375rem;
  }
  .t-warn1,
  .t-warn2 {
    fill: var(--warning-text);
  }
  .t-bad {
    fill: var(--destructive-text);
  }
</style>
