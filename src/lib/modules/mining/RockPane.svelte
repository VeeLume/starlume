<script lang="ts">
  // The picked rock type beside the list: its masses and how much of it the
  // ship cracks, its rolls by weight with the ship's class at each mass (drag
  // to roll one of that mass), and one rolled rock, which the calculator takes
  // over. Quality depends on the place, masses and classes do not.
  import { Button, Select } from "@veelume/ui";
  import { Gem } from "lucide-svelte";
  import type { AreaRockView, GeneratedView, MiningCatalogView, SpawnPlaceView } from "$lib/bindings";
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import Choice from "./Choice.svelte";
  import Composition from "./Composition.svelte";
  import MassHist from "./MassHist.svelte";
  import { CLASSES, int, kt, namesOf, oreName, pct, type Pick } from "./format";

  let {
    catalog,
    rock,
    where,
    good,
    places,
    at,
    rolled,
    stale,
    error,
    pick,
    ore,
    ship,
    onpick,
    onore,
    onat,
    onuse,
    onback = undefined,
  }: {
    catalog: MiningCatalogView;
    rock: AreaRockView;
    where: string;
    /** The share the ship cracks easy or manageable, when known. */
    good: number | null;
    /** The places it spawns at, for the quality. */
    places: SpawnPlaceView[];
    at: string;
    rolled: GeneratedView | null;
    /** The roll on show is for an earlier pick. */
    stale: boolean;
    error: string;
    pick: Pick;
    ore: string;
    /** The loadout's name; null without a laser. */
    ship: string | null;
    onpick: (pick: Pick) => void;
    onore: (element: string) => void;
    onat: (place: string) => void;
    onuse: () => void;
    onback?: () => void;
  } = $props();

  const names = $derived(namesOf(catalog));
  const name = (id: string) => names.get(id) ?? "Unknown";
  const ores = $derived([...rock.ores].sort((a, b) => b.meanShare * b.chance - a.meanShare * a.chance));
  const classes = $derived(ship ? (rolled?.classes ?? null) : null);
  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);

  const figures = $derived([
    ...(rock.mass
      ? [
          { label: "Lightest", value: `${kt(rock.mass.min)} t` },
          { label: "Most common", value: `${kt(rock.mass.mode)} t` },
          { label: "Heaviest", value: `${kt(rock.mass.max)} t` },
        ]
      : []),
    good === null ? { label: "Of rocks there", value: pct(rock.share) } : { label: "You crack", value: pct(good) },
  ]);

  // Which rock to roll: the usual four side by side, everything else in a menu.
  const USUAL = [
    { value: "common", label: "Usual mix" },
    { value: "small", label: "Lightest" },
    { value: "average", label: "Median" },
    { value: "large", label: "Heaviest" },
  ];
  const others = $derived([
    ...(classes ? CLASSES.filter((c) => classes[c.id] > 0).map((c) => ({ value: `class:${c.id}`, label: cap(c.label), group: "One that is" })) : []),
    ...ores.slice(0, 4).flatMap((o) => {
      const n = oreName(name(o.element));
      return [
        { value: `ore|${o.element}`, label: `Richest in ${n}`, group: "One with the most" },
        { value: `quality|${o.element}`, label: `Best ${n} quality`, group: "One with the most" },
      ];
    }),
  ]);
  const other = $derived(pick === "ore" || pick === "quality" ? `${pick}|${ore}` : pick);
  function roll(v: string) {
    const [p, element] = v.split("|");
    if (element) onore(element);
    onpick(p as Pick);
  }
  const mass = $derived(pick.startsWith("mass:") ? Number(pick.slice(5)) : (rolled?.mass ?? 0));
  const rows = $derived((rolled?.entries ?? []).map((e) => ({ name: name(e.element), percent: e.percent, quality: e.quality })));
</script>

{#snippet actions()}<Button disabled={!rolled || stale} onclick={onuse}>Use in Calculator</Button>{/snippet}

<DetailPane
  label={oreName(rock.name)}
  title={oreName(rock.name)}
  sub={where}
  icon={Gem}
  hue="var(--hue-sand)"
  {actions}
  {figures}
  of="{where} {rock.rockType}"
  back={onback ? { label: "All rocks", press: onback } : undefined}
>
  {#if error}
    <section><p class="error">{error}</p></section>
  {:else if rolled}
    {#if rolled.masses.length}
      <section>
        <h3>By weight<span>{int(rolled.rolled)} rolled rocks</span></h3>
        <MassHist buckets={rolled.masses} value={mass} onmass={(m) => onpick(`mass:${Math.round(m)}`)} />
        {#if classes}
          <div class="keys">
            {#each CLASSES as c (c.id)}<span><i style:--hue={c.hue}></i>{cap(c.label)}<b>{pct(classes[c.id])}</b></span>{/each}
          </div>
        {/if}
      </section>
    {/if}
    <section>
      <h3>Roll one</h3>
      <div class="picks"><Choice label="Which rock" options={USUAL} value={pick} onchange={roll} /></div>
      <div class="more">
        <Select label="Another one" placeholder="Another one" options={others} value={other} onchange={roll} />
        {#if places.length > 1}
          <Select label="Where, for its quality" options={places.map((p) => ({ value: p.id, label: p.name }))} value={at} onchange={onat} />
        {/if}
      </div>
      <div class="rolled" class:stale>
        <p>
          <b>{int(rolled.mass)} t</b><span>{rolled.scu.toFixed(1)} SCU</span>
          {#if rolled.pickShare !== null}<span>{pct(rolled.pickShare)} of them have this mix</span>{/if}
          {#if rolled.place}<span>{rolled.place.name}</span>{/if}
        </p>
        <Composition {rows} />
      </div>
    </section>
  {/if}
</DetailPane>

<style>
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-top: 8px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .keys span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .keys i {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--hue) 70%, transparent);
  }
  .keys b {
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  .picks > :global(*) {
    display: flex;
    flex-wrap: wrap;
  }
  .picks > :global(* > *) {
    flex: 1 0 auto;
    justify-content: center;
  }
  .more {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }
  .more > :global(*) {
    flex: 1 1 0;
    min-width: 0;
  }
  .rolled {
    padding-top: 14px;
    transition: opacity var(--transition-fast);
  }
  .stale {
    opacity: 0.6;
  }
  .rolled p {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 12px;
    margin: 0 0 4px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .rolled p b {
    font-size: 1rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .error {
    margin: 0;
  }
</style>
