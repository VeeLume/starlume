<script lang="ts">
  // What a ship looks like: the store's picture, else its kind's icon in its
  // hue.
  import type { ShipRowView } from "$lib/bindings";
  import { shipLook } from "$lib/catalog/look";
  import { shipsImages } from "$lib/state/ships.svelte";
  import { shipKind } from "./model/list";

  let { ship, large = false }: { ship: ShipRowView; large?: boolean } = $props();

  const look = $derived(shipLook(shipKind(ship)));
  const Icon = $derived(look.icon);
  const src = $derived((large ? shipsImages.large.get(ship.guid) : undefined) ?? shipsImages.byGuid.get(ship.guid));
</script>

<span class="pic" style:--hue={look.hue}>
  {#if src}<img {src} alt="" loading="lazy" />{:else}<Icon size={large ? 46 : 15} strokeWidth={large ? 1.3 : 2} />{/if}
</span>

<style>
  .pic {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    overflow: hidden;
    border-radius: inherit;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
