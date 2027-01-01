<script lang="ts">
  // The picked ship beside the list of all ships: what it looks like, its
  // ratings in its class, its few figures, yours with their loadouts, where to
  // get one, its editions and what it comes with.
  import type { Component } from "svelte";
  import { Button } from "@veelume/ui";
  import { Bookmark, MapPin, Rocket } from "lucide-svelte";
  import type { ShipRowView } from "$lib/bindings";
  import { shipLook } from "$lib/catalog/look";
  import { fmtN, plural } from "$lib/catalog/model";
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import PaneLine from "$lib/components/browse/PaneLine.svelte";
  import GetShip from "./GetShip.svelte";
  import OwnedLine from "$lib/components/items/OwnedLine.svelte";
  import { copyHeadings, FITTED, myItemsShipHref, SAVED } from "$lib/ownedShips";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { shipsLoadouts, shipsOwned, shipsStock } from "$lib/state/ships.svelte";
  import RatingTiles from "./RatingTiles.svelte";
  import ShipPicture from "./ShipPicture.svelte";
  import { SYSTEMS } from "./SlotCards.svelte";
  import type { RatedShip } from "./model/fleet";
  import type { ListShip } from "./model/list";
  import { fittedParts, partText } from "./model/parts";
  import { crewTitle } from "./seats";

  let {
    row,
    rated,
    count,
    editions,
    compared,
    back = undefined,
    onbuild,
    oncompare,
    onpick,
  }: {
    row: ListShip;
    rated: RatedShip | null;
    /** How many ships the ratings compare. */
    count: number;
    /** The other ships it is an edition of, or that are editions of it. */
    editions: ShipRowView[];
    compared: boolean;
    back?: { label: string; press: () => void };
    /** Open it on its Build page, on one of its loadouts when named. */
    onbuild: (loadout?: string) => void;
    oncompare: () => void;
    onpick: (guid: string) => void;
  } = $props();

  const s = $derived(row.ship);
  const m = $derived(row.market);
  const f = $derived(rated?.figures);

  const mmss = (t: number) => `${Math.floor(t / 60)}:${String(Math.round(t % 60)).padStart(2, "0")}`;
  const figures = $derived([
    { value: s.cargo ? fmtN(s.cargo) : "–", label: "SCU cargo" },
    { value: f?.scmSpeed ? fmtN(f.scmSpeed) : "–", label: "m/s in combat" },
    { value: f?.quantum32Gm ? mmss(f.quantum32Gm) : "–", label: "for 32 Gm" },
    { value: f?.dimensions ? `${Math.round(Math.max(...f.dimensions))} m` : "–", label: m?.pad ? `long, pad ${m.pad}` : "long" },
  ]);

  // ── Yours ─────────────────────────────────────────────────────────────────
  const copies = $derived(shipsOwned.of(s.guid)?.ships ?? []);
  const heads = $derived(copyHeadings(copies));
  const saved = $derived(shipsLoadouts.of(s.guid));
  const myItems = $derived(settingsStore.current?.enabled_modules.includes("items") ?? false);

  const parts = $derived.by(() => {
    const slots = shipsStock.of(s.guid);
    return slots ? [...fittedParts(slots)] : [];
  });
  const look = (system: string) => SYSTEMS.find((x) => x.id === system);
</script>

{#snippet picture()}<ShipPicture ship={s} large />{/snippet}
{#snippet sub()}<span class="sub"><span>{s.manufacturer ?? ""}</span>{#if s.role}<span>{s.role}</span>{/if}<span data-tip={crewTitle(s.seats)}>{plural(s.seats.crew, "crew seat")}</span></span>{/snippet}
{#snippet lead()}
  <div class="lead">{#if rated}<RatingTiles ratings={rated.ratings} cls={rated.cls} {count} />{/if}</div>
{/snippet}
{#snippet ways()}
  <div class="ways">
    <Button variant="primary" onclick={() => onbuild()}>Outfit it</Button>
    <Button variant="secondary" onclick={oncompare}>{compared ? "Comparing" : "Compare"}</Button>
  </div>
{/snippet}

<DetailPane label={s.name} title={s.name} {sub} icon={Rocket} {picture} hue={shipLook(row.kind).hue} {lead} {figures} top={ways} of={s.guid} {back}>
  {#if copies.length || saved.length}
    <section>
      <h3>{copies.length > 1 ? "Your ships" : copies.length ? "Your ship" : "Your loadouts"}</h3>
      {#each copies as c, i (c.urn)}
        {#if c.live}<OwnedLine line={{ icon: MapPin, hue: "var(--hue-sky)", name: FITTED, facts: [heads[i]], value: "Build", press: () => onbuild(`live:${c.urn}`) }} />{/if}
        <OwnedLine line={{ icon: MapPin, hue: "var(--hue-sky)", name: SAVED, facts: [heads[i]], value: "Build", press: () => onbuild(`insured:${c.urn}`) }} />
      {/each}
      {#each saved as l (l.id)}
        <OwnedLine line={{ icon: Bookmark, hue: "var(--primary)", name: l.name, facts: ["Your loadout"], value: "Build", press: () => onbuild(l.id) }} />
      {/each}
      {#if myItems && copies.length}<p><a class="link" href={myItemsShipHref(copies[0].urn, copies[0].ownership === "bricked")}>Show in My Items</a></p>{/if}
    </section>
  {/if}

  <GetShip ship={s.guid} />

  {#if f?.deflection}
    <section>
      <h3>Shots blocked by armour</h3>
      <PaneLine name="Ballistic" value="up to {fmtN(f.deflection.physical)}" />
      <PaneLine name="Energy" value="up to {fmtN(f.deflection.energy)}" />
    </section>
  {/if}

  {#if parts.length}
    <section>
      <h3>Stock parts</h3>
      {#each parts as [system, list] (system)}
        {@const sizes = [...new Set(list.map((p) => p.size))].sort((a, b) => a - b)}
        <PaneLine icon={look(system)?.icon as unknown as Component} hue={look(system)?.hue} name={list.map(partText).join(", ")} value="Size {sizes.join(", ")}" />
      {/each}
    </section>
  {/if}

  {#if editions.length}
    <section>
      <h3>Editions<span>{editions.length}</span></h3>
      {#each editions as e (e.guid)}<PaneLine icon={Rocket} name={e.name} value={e.reward ? "Reward" : ""} onclick={() => onpick(e.guid)} />{/each}
    </section>
  {/if}
</DetailPane>

<style>
  .sub > span {
    display: inline-block;
    margin-right: 14px;
  }
  /* Its place is kept while the ratings are worked out. */
  .lead {
    min-height: 206px;
    margin-bottom: 14px;
  }
  .ways {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 16px;
  }
  p {
    margin: 6px 0 0;
  }
</style>
