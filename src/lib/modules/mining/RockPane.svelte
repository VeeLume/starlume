<script lang="ts">
  // The picked rock type beside the list, on ground in the colour of its ore:
  // one rolled rock, its mix as cubes and in words, which the calculator takes
  // over, and its masses with the ship's class at each (drag to roll one of
  // that mass). Quality depends on the place, masses and classes do not.
  import { Button, Select } from "@veelume/ui";
  import { ArrowLeft } from "lucide-svelte";
  import type { AreaRockView, GeneratedView, MiningCatalogView, SpawnPlaceView } from "$lib/bindings";
  import Choice from "$lib/components/Choice.svelte";
  import Composition from "./Composition.svelte";
  import MassHist from "./MassHist.svelte";
  import OreMix from "./OreMix.svelte";
  import { oreName } from "$lib/ores";
  import { CLASSES, int, namesOf, pct, type Pick } from "./format";
  import { partsOf, rockHue } from "./ores";

  let {
    catalog,
    rock,
    where,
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
  const parts = $derived(partsOf((rolled?.entries ?? []).map((e) => ({ name: name(e.element), percent: e.percent, quality: e.quality }))));
  const hue = $derived(rockHue(rock.name, name(ores[0]?.element ?? "")));

  let box = $state<HTMLElement>();
  $effect(() => {
    void [where, rock.rockType];
    if (box) box.scrollTop = 0;
  });
</script>

<article bind:this={box} aria-label={oreName(rock.name)} style:--ore={hue}>
  {#if onback}<div class="back"><Button variant="ghost" onclick={onback}><ArrowLeft size={15} />All rocks</Button></div>{/if}
  <h2>{oreName(rock.name)}</h2>
  <p class="where">{where}</p>
  {#if error}
    <p class="error">{error}</p>
  {:else if rolled}
    <div class:stale><OreMix {parts} /></div>
    <Button class="w-full" disabled={stale} onclick={onuse}>Use in Calculator</Button>
    <div class="picks"><Choice label="Which rock" options={USUAL} value={pick} onchange={roll} /></div>
    <div class="rolled" class:stale>
      <p><b>{int(rolled.mass)} t</b><span>{rolled.scu.toFixed(1)} SCU</span></p>
      <Composition {parts} />
    </div>
    {#if rolled.masses.length}
      <h3 data-tip="{int(rolled.rolled)} rolled rocks. Drag to roll one of that weight.">By weight</h3>
      <MassHist buckets={rolled.masses} value={mass} onmass={(m) => onpick(`mass:${Math.round(m)}`)} />
      {#if classes}
        <div class="keys">
          {#each CLASSES.filter((c) => classes[c.id] >= 0.005) as c (c.id)}<span><i style:--hue={c.hue}></i>{cap(c.label)}<b>{pct(classes[c.id])}</b></span>{/each}
        </div>
      {/if}
    {/if}
    <h3>Another one</h3>
    <div class="more">
      <Select label="Another one" placeholder="Pick what it is like" options={others} value={other} onchange={roll} />
      {#if places.length > 1}
        <Select label="Where, for its quality" options={places.map((p) => ({ value: p.id, label: p.name }))} value={at} onchange={onat} />
      {/if}
    </div>
    {#if rolled.pickShare !== null && rolled.pickShare < 0.995}<p class="mixed">{pct(rolled.pickShare)} of these rocks have this mix.</p>{/if}
  {/if}
</article>

<style>
  article {
    height: 100%;
    min-height: 0;
    box-sizing: border-box;
    padding: 20px 24px 28px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
    border-radius: 12px 12px 0 0;
    background: color-mix(in oklab, var(--ore) 9%, var(--background));
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  .back {
    margin: -8px 0 8px -12px;
  }
  h2 {
    margin: 0;
    font: 700 2.375rem / 1.1 var(--font-display);
    color: color-mix(in oklab, var(--ore) 62%, var(--foreground));
  }
  h3 {
    margin: 0;
    padding: 20px 0 8px;
  }
  .where {
    margin: 6px 0 14px;
    color: var(--text-dim);
  }
  .picks {
    margin: 14px 0 4px;
  }
  .picks > :global(*) {
    display: flex;
    flex-wrap: wrap;
  }
  .picks > :global(* > *) {
    flex: 1 0 auto;
    justify-content: center;
  }
  .rolled p {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin: 0;
    padding: 10px 0 4px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .rolled p b {
    font-size: 1.25rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .rolled,
  .stale {
    transition: opacity var(--transition-fast);
  }
  .stale {
    opacity: 0.6;
  }
  .keys {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-top: 12px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .keys span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .keys i {
    width: 9px;
    height: 9px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--hue) 85%, transparent);
  }
  .keys b {
    font-weight: var(--weight-semibold);
    color: var(--text);
  }
  .more {
    display: flex;
    gap: 8px;
  }
  .more > :global(*) {
    flex: 1 1 0;
    min-width: 0;
  }
  .mixed {
    margin: 10px 0 0;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .error {
    margin: 0;
  }
</style>
