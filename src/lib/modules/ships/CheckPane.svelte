<script lang="ts">
  // What the picked swaps do together, worked out on the ship: its ratings and
  // every figure that moves, good or bad, then what to get and where.
  import { Button } from "@veelume/ui";
  import { Hammer, PackageCheck, Store, User } from "lucide-svelte";
  import type { ShipPageView, ShipRowView } from "$lib/bindings";
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import RatingTiles from "./RatingTiles.svelte";
  import type { Advice, FromId } from "./model/checkup";
  import { ROWS, compareRow, sideOf } from "./model/compare";
  import type { Fleet } from "./model/fleet";
  import { count } from "./model/offer";
  import UexLink from "./UexLink.svelte";

  let {
    swaps,
    title,
    hue,
    icon,
    ship,
    fleet,
    before,
    after,
    onfit,
    onmore,
    onplan,
    back = undefined,
  }: {
    swaps: Advice[];
    title: string;
    hue: string;
    icon: unknown;
    ship: ShipRowView;
    fleet: Fleet;
    before: ShipPageView;
    /** Null until it is worked out. */
    after: ShipPageView | null;
    onfit: (swaps: Advice[]) => void;
    onmore: (ports: string[][]) => void;
    onplan: ((swaps: Advice[]) => Promise<boolean>) | null;
    back?: { label: string; press: () => void };
  } = $props();

  const was = $derived(sideOf(ship, before, null, fleet.hulls));
  const now = $derived(after && sideOf(ship, after, null, fleet.hulls));
  const moved = $derived(
    now
      ? ROWS.flatMap((g) => g.rows)
          .flatMap((r) => compareRow(r, [was, now]) ?? [])
          .filter((r) => r.differs)
      : [],
  );
  const cost = $derived(swaps.reduce((n, s) => n + (s.to?.got.cost ?? 0), 0));
  const key = $derived(JSON.stringify(swaps.map((s) => [s.topic.key, s.to?.part.item])));
  let planned = $state("");
  const ICON: Record<FromId, typeof Store> = { shops: Store, held: PackageCheck, craft: Hammer, players: User };
  const many = $derived(swaps.length > 2 ? `Fit all ${swaps.length}` : swaps.length > 1 ? "Fit both" : "Fit it");
</script>

{#snippet sub()}<span>{swaps.length === 1 ? swaps[0].to!.part.name : `${swaps.length} swaps together`}</span>{/snippet}

<DetailPane label="Swap" {title} {sub} {hue} {icon} of={key} figures={[]} {back}>
  {#snippet lead()}
    <div class="tiles"><RatingTiles ratings={fleet.rate(ship.guid, (now ?? was).figures)} was={fleet.rate(ship.guid, was.figures)} cls={fleet.classOf(ship.guid)} count={fleet.count} small /></div>
    <div class="acts">
      <Button onclick={() => onfit(swaps)}>{many}</Button>
      {#if onplan}<Button variant="secondary" disabled={planned === key} onclick={async () => (await onplan(swaps)) && (planned = key)}>{planned === key ? "In your plans" : "Add to your plans"}</Button>{/if}
    </div>
  {/snippet}
  <section>
    <h3>What changes</h3>
    {#each moved as m (m.row.key)}
      <div class="line" data-tip={m.row.hint}>
        <span>{m.row.label}</span><em>{m.cells[0].text}</em><b class:good={m.cells[1].best} class:bad={m.cells[0].best}>{m.cells[1].text}</b>
      </div>
    {:else}<p>{now ? "No figure of the ship." : "Working it out…"}</p>{/each}
  </section>
  <section>
    <h3>What you need</h3>
    {#each swaps as s (s.topic.key)}
      {@const got = s.to!.got}
      {@const Icon = ICON[got.from]}
      <div class="from">
        <Icon size={16} />
        <span><b>{s.topic.ports.length}× {s.to!.part.name}</b><small>{got.place}{got.have && got.from !== "held" ? `, and you hold ${got.have}` : ""}</small></span>
        <b>{got.cost === null ? "" : count(got.cost)}</b>
        <button type="button" onclick={() => onmore(s.topic.ports)}>Other parts</button>
      </div>
    {/each}
    {#if cost && swaps.length > 1}<div class="from all"><span>In all</span><b>{count(cost)}</b></div>{/if}
    {#if cost}<p>Prices in aUEC from <UexLink /> player reports</p>{/if}
  </section>
</DetailPane>

<style>
  .acts {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    gap: 8px;
    margin-top: 12px;
  }
  .line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 5rem 5rem;
    gap: 8px;
    align-items: center;
    min-height: 30px;
  }
  .line em {
    font-style: normal;
    text-align: right;
    color: var(--text-dim);
  }
  .line b {
    text-align: right;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  .good {
    color: var(--success-text);
  }
  .bad {
    color: var(--destructive-text);
  }
  .from {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: 2px 12px;
    align-items: center;
    padding: 7px 0;
  }
  .all {
    border-top: 1px solid var(--border);
  }
  .all > span {
    grid-column: 2;
  }
  .from > span {
    display: grid;
    min-width: 0;
  }
  small,
  p {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  button {
    all: unset;
    grid-column: 2;
    justify-self: start;
    font-size: 0.8125rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  button:hover {
    text-decoration: underline;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
</style>
