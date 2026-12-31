<script lang="ts">
  // A place from outside, over the star map: the hologram with where one
  // lands and the ways in, and the panel that lists the same.
  import { untrack } from "svelte";
  import { Button, Loading } from "@veelume/ui";
  import type { MapSiteView, Service } from "$lib/bindings";
  import { marksOf } from "$lib/maps/outside/model";
  import { shortName, type Atlas, type Node } from "$lib/maps/star/atlas";
  import type { At } from "$lib/maps/star/nav";
  import type { Fact } from "$lib/maps/star/panel";
  import type { Offer } from "$lib/maps/star/services";
  import type { MapUrl } from "$lib/maps/url";
  import { dataStore } from "$lib/state/data.svelte";
  import { loadOutside, mapStore } from "$lib/state/maps.svelte";
  import OutsideStage from "./OutsideStage.svelte";
  import PlacePane from "./PlacePane.svelte";

  let {
    url,
    channel,
    atlas,
    node,
    about,
    here,
    now,
    onleave,
    ongo,
    onpick,
    onopen,
  }: {
    url: MapUrl;
    channel: string;
    atlas: Atlas;
    node: Node;
    /** What the map knows of it. */
    about: { facts: Fact[]; offer: Offer; lit: Service[] };
    here: Node | null;
    /** Unix ms. */
    now: number;
    /** Back to the star map as it was. */
    onleave: () => void;
    ongo: (to: At) => void;
    onpick: (n: Node) => void;
    /** Open a floor plan. */
    onopen: (site: MapSiteView) => void;
  } = $props();

  // The statuses count too: a new build under the same channel is a new map.
  $effect(() => {
    void dataStore.statuses;
    const [c, id] = [channel, node.id];
    untrack(() => void loadOutside(c, id));
  });
  const outside = $derived(mapStore.outside(node.id));
  const marks = $derived(outside ? marksOf(outside.spots, mapStore.sites) : []);

  const sel = $derived(url.values.sel);
  let stage = $state<OutsideStage>();
  /** Looked at one after the other. */
  let turn = 0;
  let over = $state("");
  function show(row: string) {
    const of = marks.filter((m) => m.row === row);
    turn = row === sel ? turn + 1 : 0;
    if (row !== sel) url.set("sel", row);
    stage?.goTo(of[turn % of.length]);
  }
</script>

<div class="around">
  {#if outside}
    <OutsideStage bind:this={stage} {outside} {marks} {sel} {over} covered={344} {onleave} {onopen} onpick={show} />
  {:else}
    <div class="empty">
      {#if mapStore.outsideError(node.id)}
        <p class="error">{mapStore.outsideError(node.id)}</p>
        <Button variant="secondary" onclick={() => loadOutside(channel, node.id)}>Try again</Button>
      {:else}
        <Loading label="Reading {shortName(node)}" detail="It is made from your game files once per patch, in about ten seconds." />
      {/if}
    </div>
  {/if}
  <PlacePane {atlas} {node} {marks} {about} {here} {now} {sel} bind:over onshow={show} {ongo} {onpick} {onopen} />
</div>

<style>
  .around {
    position: absolute;
    inset: 0;
    z-index: 10;
    background: var(--bg-sunk);
    animation: come 0.35s ease-out;
  }
  @keyframes come {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .around {
      animation: none;
    }
  }
  .empty {
    display: grid;
    place-content: center;
    justify-items: center;
    height: 100%;
    margin-right: 344px;
    color: var(--text-dim);
  }
</style>
