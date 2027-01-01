<script lang="ts">
  // Every gun's shot against the armour of every ship: the ships stand from the
  // thinnest armour to the thickest, and the shot gets past all to its left.
  import { KIND_NAME } from "./model/fight";
  import { armourOf, barsOf, scaleOf, type Target, type TargetGun } from "./model/targets";

  let { guns, targets, picked, was }: { guns: TargetGun[]; targets: Target[]; picked: Target | null; /** How many it could damage before, by gun and place. */ was: (g: TargetGun) => number | null } = $props();

  const scale = $derived(scaleOf(targets, guns));
  const strips = $derived(
    guns.map((g, i) => {
      const bars = barsOf(targets, g, i, scale);
      const most = Math.max(...bars.map((b) => b.n), 1);
      const old = was(g);
      return { g, bars: bars.map((b) => ({ ...b, h: 18 + (b.n / most) * 82 })), by: old === null ? 0 : g.hurts - old };
    }),
  );
  const n = (v: number) => v.toLocaleString("en-US", { maximumFractionDigits: v < 10 ? 1 : 0 });
</script>

<div class="strips">
  <div class="legend">
    <b>Alpha against armour</b>
    <span><i class="hit"></i>Damages the hull</span>
    <span><i></i>No damage</span>
    {#if picked}<span><i class="mark"></i>{picked.ship.name}</span>{/if}
  </div>
  {#each strips as { g, bars, by }, i (g.gun.item + g.gun.turret)}
    <div class="strip">
      <span class="who"><b data-tip={g.gun.name}>{g.gun.count}× {g.gun.name}</b><small>{g.gun.turret ? "in turrets" : "for the pilot"}</small></span>
      <span class="plot" role="img" aria-label="{g.gun.name} damages {g.hurts} of {targets.length} ships">
        {#if g.kind}<i class="reach" style:width="{scale.at(g.alpha) * 100}%"></i>{/if}
        {#each bars as b (`${b.x} ${b.hit}`)}<u class:hit={b.hit} style:left="{b.x * 100}%" style:height="{b.h}%"></u>{/each}
        {#if picked && g.kind}<i class="mark" class:past={picked.by[i]} style:left="{scale.at(armourOf(picked.figures, g.kind)) * 100}%"></i>{/if}
      </span>
      <span class="fig"><b>{g.kind ? n(g.alpha) : "–"}</b><small>{g.kind ? `${KIND_NAME[g.kind].toLowerCase()} a shot` : "no hull damage"}</small></span>
      <span class="fig"><b>{g.hurts}{#if by}<em class:good={by > 0} class:bad={by < 0}>{by > 0 ? "+" : ""}{by}</em>{/if}</b><small>of {targets.length} ships</small></span>
    </div>
  {/each}
  <div class="strip axis"><span>Armour</span><span class="plot">{#each scale.marks as m (m)}<span style:left="{scale.at(m) * 100}%">{n(m)}</span>{/each}</span></div>
</div>

<style>
  .strips {
    container-type: inline-size;
    display: grid;
    gap: 6px;
    padding-bottom: 10px;
    font-variant-numeric: tabular-nums;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 18px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .legend b {
    flex: 1;
    font-size: 0.9375rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .legend span {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .legend i {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--foreground) 26%, var(--background));
  }
  .legend .hit {
    background: var(--hue-apricot);
  }
  .legend .mark {
    width: 0;
    height: 14px;
    border-left: 2px dashed var(--foreground);
    border-radius: 0;
    background: none;
  }
  .strip {
    display: grid;
    grid-template-columns: 11.5rem minmax(0, 1fr) 6.5rem 5.5rem;
    gap: 14px;
    align-items: end;
  }
  .who > *,
  .fig > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .who b {
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .plot {
    position: relative;
    display: block;
    height: 46px;
    border-radius: 6px;
    background: var(--sunk);
    overflow: hidden;
  }
  .reach {
    position: absolute;
    inset: 0 auto 0 0;
    box-sizing: border-box;
    border-right: 2px solid var(--hue-apricot);
    background: color-mix(in oklab, var(--hue-apricot) 22%, var(--background));
  }
  u {
    position: absolute;
    bottom: 0;
    width: calc(100% / 56 - 2px);
    border-radius: 2px 2px 0 0;
    background: color-mix(in oklab, var(--foreground) 26%, var(--background));
  }
  u.hit {
    background: var(--hue-apricot);
  }
  .plot .mark {
    position: absolute;
    inset: 0 auto 0;
    border-left: 2px dashed var(--foreground);
  }
  .fig {
    text-align: right;
  }
  .fig b {
    font-size: 1.125rem;
    font-weight: 700;
    line-height: 1.25;
  }
  em {
    margin-left: 6px;
    font-size: 0.75rem;
    font-style: normal;
    font-weight: var(--weight-semibold);
  }
  .good {
    color: var(--success-text);
  }
  .bad {
    color: var(--destructive-text);
  }
  .axis {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .axis .plot {
    height: 1.1em;
    background: none;
    overflow: visible;
  }
  .axis .plot span {
    position: absolute;
    translate: -50% 0;
  }
  @container (max-width: 640px) {
    .strip {
      grid-template-columns: 8.5rem minmax(0, 1fr) 5.5rem;
    }
    .strip .fig:nth-last-child(2) {
      display: none;
    }
  }
</style>
