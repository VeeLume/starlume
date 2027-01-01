<script lang="ts">
  // One target beside the list: how long it lasts, which of the guns damage it
  // and by how much, and what its shields, armour and hull do to a hit.
  import { Check, X } from "lucide-svelte";
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import { shipLook } from "$lib/catalog/look";
  import ShipPicture from "./ShipPicture.svelte";
  import { KIND_NAME, KINDS, type Gun, type Kind } from "./model/fight";
  import { armourOf, dpsShare, timeText, type Target, type TargetGun } from "./model/targets";

  let { t, guns, onswap, back = undefined }: { t: Target; guns: TargetGun[]; /** Look for another gun in this one's place. */ onswap: (g: Gun) => void; back?: { label: string; press: () => void } } = $props();

  const look = $derived(shipLook(t.kind));
  const dps = $derived(dpsShare(
    guns.map((g) => g.gun),
    t.figures,
  ));
  const n = (v: number) => v.toLocaleString("en-US", { maximumFractionDigits: v < 10 ? 1 : 0 });
  const pct = (v: number | null | undefined, none: number) => `${Math.round((v ?? none) * 100)}%`;
  const defence = $derived([
    { label: "Shields cancel", hint: "Of every hit while the shields are up", of: (k: Kind) => pct(t.figures.shieldResistance?.[k], 0) },
    { label: "Goes past the shields", hint: "Of every hit, while they are up", of: (k: Kind) => pct(1 - (t.figures.shieldAbsorption?.[k] ?? 1), 0) },
    { label: "Armour", hint: "A shot has to do more than this, or it does nothing", of: (k: Kind) => n(armourOf(t.figures, k)) },
    { label: "Hull takes", hint: "Of a hit that gets past the armour", of: (k: Kind) => pct(t.figures.hullDamage?.[k], 1) },
  ]);
  /** The longest bar holds the larger of shot and armour. */
  const wide = $derived(Math.max(...guns.map((g) => Math.max(g.alpha, g.kind ? armourOf(t.figures, g.kind) : 0)), 1));
  const at = (v: number) => `${Math.sqrt(v / wide) * 100}%`;
</script>

{#snippet sub()}<span class="sub">{#each [t.ship.manufacturer, t.ship.role].filter(Boolean) as x (x)}<span>{x}</span>{/each}</span>{/snippet}

<DetailPane
  label="Target"
  title={t.ship.name}
  {sub}
  icon={look.icon}
  hue={look.hue}
  of={t.ship.guid}
  {back}
  figures={[
    { label: "shields down", value: timeText(t.shields) },
    { label: "hull gone", value: t.hull === null ? "Never" : timeText(t.hull), bad: t.hull === null },
    { label: `dps of ${n(dps.all)}`, value: n(dps.does) },
  ]}
>
  {#snippet picture()}<ShipPicture ship={t.ship} large />{/snippet}
  <section>
    <h3>Alpha against its armour</h3>
    {#each guns as g, i (g.gun.item + g.gun.turret)}
      {@const armour = g.kind ? armourOf(t.figures, g.kind) : 0}
      <div class="gun" class:no={!t.by[i]}>
        {#if t.by[i]}<Check size={16} />{:else}<X size={16} />{/if}
        <span><b>{g.gun.name}</b><small>{g.gun.turret ? "in turrets" : "for the pilot"}{#if !t.by[i]}<button type="button" class="link" onclick={() => onswap(g.gun)}>Find one that does</button>{/if}</small></span>
        <span class="v"><b>{g.kind ? n(g.alpha) : "–"}</b><small>{g.kind ? `armour ${n(armour)}` : "distortion"}</small></span>
        <i class="bar"><u style:width={at(g.alpha)}></u>{#if g.kind}<s style:left={at(armour)}></s>{/if}</i>
      </div>
    {/each}
  </section>
  <section>
    <h3>Defence</h3>
    <div class="def head"><span></span>{#each KINDS as k (k)}<span>{KIND_NAME[k]}</span>{/each}</div>
    {#each defence as d (d.label)}<div class="def" data-tip={d.hint}><span>{d.label}</span>{#each KINDS as k (k)}<b>{d.of(k)}</b>{/each}</div>{/each}
    <div class="def"><span>Shield HP</span><b class="both">{n(t.figures.shieldHealth)}</b></div>
    <div class="def" data-tip="Of the parts it is lost without"><span>Hull HP</span><b class="both">{n(t.figures.vitalHealth)}</b></div>
  </section>
  <p class="note">With every shot a hit, and the shields not coming back in between.</p>
</DetailPane>

<style>
  .sub {
    display: flex;
    flex-wrap: wrap;
    gap: 0 14px;
  }
  .gun {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: 4px 12px;
    align-items: center;
    padding: 5px 0 9px;
  }
  .gun > :global(svg) {
    color: var(--success-text);
  }
  .no > :global(svg) {
    color: var(--text-dim);
  }
  .gun span > * {
    display: block;
    line-height: 1.35;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  small .link {
    margin-left: 12px;
  }
  .v {
    text-align: right;
  }
  .bar {
    position: relative;
    grid-column: 1 / -1;
    height: 7px;
    border-radius: 4px;
    background: color-mix(in oklab, var(--foreground) 12%, transparent);
  }
  u {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: var(--hue-apricot);
  }
  .no u {
    background: color-mix(in oklab, var(--foreground) 38%, transparent);
  }
  s {
    position: absolute;
    top: -4px;
    bottom: -4px;
    width: 2px;
    margin-left: -1px;
    background: var(--foreground);
  }
  .def {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 5rem 5rem;
    gap: 8px;
    align-items: baseline;
    min-height: 28px;
  }
  .def > :not(:first-child) {
    text-align: right;
  }
  .def .both {
    grid-column: 3;
  }
  .head {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .note {
    margin: 12px 0 0;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
</style>
