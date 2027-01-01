<script lang="ts">
  // The picked part of the picker beside its list: its ratings next to those of
  // the part in the slot, the way to fit it, then what the part and the ship
  // gain and lose, and where to get it.
  import { Button } from "@veelume/ui";
  import { ArrowLeftRight, Hammer, PackageCheck, Store } from "lucide-svelte";
  import type { CandidateView, CraftMarkView, StatView } from "$lib/bindings";
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import type { Figure } from "./figures";
  import type { RatePart } from "./model/partRating";
  import { bare, count, held, placeOf, whatIs, type ShipFigure } from "./model/offer";
  import UexLink from "./UexLink.svelte";

  let {
    c,
    fitted,
    figures,
    ships,
    ports,
    rate,
    hurts = null,
    craftable,
    hue,
    icon,
    back = undefined,
    onpick,
  }: {
    c: CandidateView;
    /** The part in the slot now. */
    fitted: CandidateView | null;
    figures: Figure[];
    /** The ship's figures the part moves. */
    ships: ShipFigure[];
    /** How many ports it goes to. */
    ports: number;
    rate: RatePart;
    /** How many ships a gun's shot gets past the armour of, of how many. */
    hurts?: { of: number; by: (stats: StatView[]) => number } | null;
    /** You have its blueprint. */
    craftable: boolean;
    hue: string;
    icon: unknown;
    back?: { label: string; press: () => void };
    onpick: (item: string, craft: CraftMarkView | null, one: boolean) => void;
  } = $props();

  const old = $derived(fitted && !c.fitted ? fitted : null);
  const ratings = $derived(rate(c.itemType, c.size, c.stats));
  const ratingsWas = $derived(old ? rate(old.itemType, old.size, old.stats) : []);

  interface Line {
    key: string;
    label: string;
    hint?: string;
    now: number;
    was: number | null;
    better: number;
    fmt: (v: number) => string;
    /** As sold, when crafting moved it. */
    sold?: number | null;
  }
  const line = (key: string, label: string, now: number | null, was: number | null, better: number, fmt: (v: number) => string, more: Partial<Line> = {}): Line[] =>
    now === null ? [] : [{ key, label, now, was, better, fmt, ...more }];
  const part = $derived([
    ...figures.flatMap((f) =>
      line(f.key, f.unit ? `${f.label}, ${f.unit}` : f.label, f.get(c.stats), old ? f.get(old.stats) : null, f.better, (v) => bare(f, v), {
        hint: f.hint,
        sold: c.stats.find((s) => s.key === f.key)?.stock,
      }),
    ),
    ...(hurts && c.itemType === "WeaponGun" ? line("hurts", `Ships it can damage, of ${hurts.of}`, hurts.by(c.stats), old ? hurts.by(old.stats) : null, 1, count, { hint: "Ships whose armour its shot gets past" }) : []),
  ]);
  const ship = $derived(ships.flatMap((f) => line(f.key, f.label, f.get(c), old ? f.get(old) : null, f.better, f.fmt, { hint: f.hint })));

  const tone = (l: Line) => (l.was === null || l.fmt(l.was) === l.fmt(l.now) || !l.better ? "" : l.now > l.was === l.better > 0 ? "good" : "bad");
  const wide = (v: number, l: Line) => `${(Math.max(v, 0) / Math.max(l.now, l.was ?? 0, 1e-9)) * 100}%`;

  const ago = (t: number) => {
    const d = Math.floor((Date.now() / 1000 - t) / 86400);
    return d < 1 ? "today" : d < 2 ? "yesterday" : `${d} d ago`;
  };
  const sells = $derived(c.market.filter((m) => m.now || m.week || m.month));
</script>

{#snippet lines(list: Line[])}
  {#each list as l (l.key)}
    <div class="line" data-tip={l.hint}>
      <span>{l.label}</span>
      {#if old}<em>{l.was === null ? "–" : l.fmt(l.was)}</em>{/if}
      <b class={tone(l)} class:made={l.sold != null} data-tip={l.sold != null ? `As sold: ${l.fmt(l.sold)}` : undefined}>{l.fmt(l.now)}</b>
      {#if old}<i class="bars"><u class="old" style:width={wide(l.was ?? 0, l)}></u><u style:width={wide(l.now, l)}></u></i>{/if}
    </div>
  {/each}
{/snippet}

{#snippet sub()}<span class="sub">{#each whatIs(c) as w (w)}<span>{w}</span>{/each}{#if c.fitted}<span>fitted now</span>{:else if old}<span>against {old.name}</span>{/if}</span>{/snippet}

<DetailPane label="Part" title={c.name} {sub} {hue} {icon} of={c.item} figures={[]} {back}>
  {#snippet lead()}
    {#if ratings.length}
      <div class="tiles">
        {#each ratings as r, i (r.key)}
          {@const w = ratingsWas[i]?.points ?? null}
          <div class="tile" style:--on="{r.strength * 100}%" data-tip={r.tip}>
            <span>{r.label}</span><b>{r.points ?? "–"}</b>
            <small>{!old || w === null ? "of 10" : w === r.points ? "as before" : `was ${w}`}</small>
          </div>
        {/each}
      </div>
    {/if}
    <div class="acts">
      <Button disabled={c.fitted} onclick={() => onpick(c.item, c.craft, false)}>{c.fitted ? "Fitted" : ports > 1 ? `Fit to all ${ports}` : "Fit it"}</Button>
      {#if ports > 1}<Button variant="secondary" disabled={c.fitted} onclick={() => onpick(c.item, c.craft, true)}>Only one</Button>{/if}
    </div>
  {/snippet}
  {#if part.length}<section><h3>The part</h3>{@render lines(part)}</section>{/if}
  {#if ship.length}<section><h3>On your ship</h3>{@render lines(ship)}</section>{/if}
  <section>
    <h3>Where to get it</h3>
    {#each c.owned ?? [] as o (o.place)}
      <div class="from have"><PackageCheck size={16} /><span><b>{o.place}</b><small>in your storage</small></span><b>{o.count}</b></div>
    {/each}
    {#if craftable}<div class="from have"><Hammer size={16} /><span><b>Craft it</b><small>you have the blueprint</small></span></div>{/if}
    {#each c.shops as o (o.terminal)}
      <div class="from" data-tip="Reported {ago(o.updated)}"><Store size={16} /><span><b>{o.terminal}</b><small>{placeOf(o).slice(-1)[0]}</small></span><b>{count(o.price)}</b></div>
    {/each}
    {#each sells as m (m.side + m.tier)}
      <div class="from">
        <ArrowLeftRight size={16} /><span
          ><b>{m.side === "sell" ? "Players sell it" : "Players look for it"}{m.tier ? ` at quality ${m.tier}` : ""}</b><small
            >{m.listings ? `${m.listings} listed` : m.now ? "listed now" : m.week ? "this week" : "this month"}</small
          ></span
        ><b>{count(m.now || m.week || m.month)}</b>
      </div>
    {/each}
    {#if !held(c) && !craftable && !c.shops.length && !sells.length}<p class="none">No shop or player is known to sell it.</p>{/if}
    {#if c.shops.length || sells.length}<p class="none">Prices in aUEC from <UexLink /> player reports</p>{/if}
  </section>
</DetailPane>

<style>
  .sub {
    display: flex;
    flex-wrap: wrap;
    gap: 0 14px;
  }
  .tiles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .tile {
    display: grid;
    gap: 2px;
    padding: 9px 12px;
    border-radius: 9px;
    background: color-mix(in oklab, var(--hue) var(--on), var(--sunk));
    line-height: 1.25;
    color: var(--foreground);
  }
  .tile span {
    font-size: 0.8125rem;
    font-weight: var(--weight-semibold);
  }
  .tile b {
    font-size: 1.375rem;
    font-weight: 700;
  }
  small {
    font-size: 0.75rem;
    font-weight: 400;
  }
  .acts {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    gap: 8px;
    margin-top: 12px;
  }
  .line {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 4.75rem 4.75rem;
    gap: 0 8px;
    align-items: baseline;
    min-height: 34px;
  }
  .line > * {
    grid-row: 1;
  }
  .line em {
    grid-column: 2;
    font-style: normal;
    text-align: right;
    color: var(--text-dim);
  }
  .line b {
    grid-column: 3;
    font-weight: var(--weight-semibold);
    text-align: right;
  }
  .bars {
    grid-area: 2 / 1 / 3 / -1;
    display: grid;
    gap: 2px;
    align-self: start;
  }
  .bars u {
    height: 4px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .bars .old {
    background: color-mix(in oklab, var(--foreground) 32%, transparent);
  }
  .made {
    color: color-mix(in srgb, var(--hue-quality) 70%, var(--text-strong));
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
    gap: 12px;
    align-items: center;
    min-height: 40px;
  }
  .from > :global(svg) {
    color: var(--text-dim);
  }
  .have > :global(svg) {
    color: var(--success-text);
  }
  .from span > * {
    display: block;
    line-height: 1.35;
  }
  .from b {
    font-weight: var(--weight-semibold);
  }
  .from small,
  .none {
    color: var(--text-dim);
  }
  .none {
    margin: 6px 0 0;
    font-size: 0.8125rem;
  }
</style>
