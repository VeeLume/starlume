<script lang="ts">
  // Where a ship is sold and rented, as a pane's section: the cheapest shops
  // first, the rest on a press. Players report the prices (UEX), since the
  // game files name no shops.
  import { ExternalLink, Store } from "lucide-svelte";
  import { fmtN, plural } from "$lib/catalog/model";
  import OwnedLine from "$lib/components/items/OwnedLine.svelte";
  import { shipsMarket, shipsPrices } from "$lib/state/ships.svelte";
  import type { OfferView } from "$lib/bindings";
  import UexLink from "./UexLink.svelte";

  let { ship }: { ship: string } = $props();

  const FIRST = 2;
  const m = $derived(shipsMarket.of(ship));
  const prices = $derived(shipsPrices.of(ship));
  let every = $state(false);
  $effect.pre(() => {
    void ship;
    every = false;
  });
  const buy = $derived(prices?.buy ?? (m?.buy ? [m.buy] : []));
  const rent = $derived(prices?.rent ?? (m?.rent ? [m.rent] : []));
  const more = $derived(Math.max(0, buy.length - FIRST) + Math.max(0, rent.length - 1));
  const ago = (t: number) => {
    const d = Math.floor((Date.now() / 1000 - t) / 86400);
    return d < 1 ? "seen today" : d < 2 ? "seen yesterday" : `seen ${d} days ago`;
  };
  const place = (o: OfferView) => o.place.split(" · ").slice(0, 2).filter((p) => !o.terminal.includes(p)).join(", ");
</script>

<section>
  <h3>Get one</h3>
  {#each every ? buy : buy.slice(0, FIRST) as o (o.terminal + o.place)}
    <OwnedLine line={{ icon: Store, hue: "var(--hue-teal)", name: o.terminal, facts: [place(o), ago(o.updated)], value: `${fmtN(o.price)} aUEC` }} />
  {/each}
  {#each every ? rent : rent.slice(0, 1) as o (o.terminal + o.place)}
    <OwnedLine line={{ icon: Store, hue: "var(--hue-sand)", name: o.terminal, facts: ["To rent", place(o), ago(o.updated)], value: `${fmtN(o.price)} a day` }} />
  {/each}
  {#if m?.storeUsd}<OwnedLine line={{ icon: ExternalLink, hue: "var(--muted-foreground)", name: "Pledge store", value: `$${fmtN(m.storeUsd)}` }} />{/if}
  {#if !buy.length && !rent.length && !m?.storeUsd}<OwnedLine line={{ icon: Store, hue: "var(--muted-foreground)", name: "Not sold anywhere", quiet: true }} />{/if}
  {#if more && !every}<p><button type="button" class="link" onclick={() => (every = true)}>Show {plural(more, "more shop")}</button></p>{/if}
  {#if buy.length || rent.length}<p class="source">Prices from <UexLink />, reported by players</p>{/if}
</section>

<style>
  p {
    margin: 6px 0 0;
  }
  .source {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
