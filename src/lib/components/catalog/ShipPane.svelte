<script lang="ts">
  // One mission ship beside the list: a few figures, the parts on it no shop
  // sells with what you hold and how else to get them, the ones shops sell too,
  // and the missions that can bring it, by faction. A part opens in Items. With
  // a part or a faction picked on the page, that one leads.
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import Chevron from "$lib/components/Chevron.svelte";
  import { SOURCE_LOOK, lookOf, shipLook } from "$lib/catalog/look";
  import { fmtN, plural } from "$lib/catalog/model";
  import { wantedOf, type Ship, type ShipPart } from "$lib/catalog/ships";
  import type { CatalogItemView, CatalogSource } from "$lib/bindings";

  let {
    ship,
    priced,
    carries,
    faction,
    itemOf,
    heldOf,
    owns,
    onback = undefined,
  }: {
    ship: Ship;
    /** Shop prices were read once. */
    priced: boolean;
    /** The picked part's GUID and faction's key, "" for none. */
    carries: string;
    faction: string;
    itemOf: (guid: string) => CatalogItemView | undefined;
    heldOf: (guids: string[]) => number;
    owns: (blueprint: string) => boolean;
    onback?: () => void;
  } = $props();

  const look = $derived(shipLook(ship.kind));
  const FIRST = 8;
  const TITLES = 6;

  /** The picked one before the rest. */
  const lead = (parts: ShipPart[]) => [...parts].sort((a, b) => Number(b.guid === carries) - Number(a.guid === carries));
  const wanted = $derived(lead(wantedOf(ship, priced)));
  const sold = $derived(priced ? lead(ship.parts.filter((p) => p.price != null)) : []);
  const firstSold = $derived(wanted.length > 6 ? 4 : 7);
  const factions = $derived([...ship.factions].sort((a, b) => Number(b.key === faction) - Number(a.key === faction)));

  let all = $state<Record<string, boolean>>({});
  /** The faction whose missions show; null for the first, "" for none. */
  let opened = $state<string | null>(null);
  const from = $derived(`${ship.name}|${carries}|${faction}`);
  $effect.pre(() => {
    void from;
    all = {};
    opened = null;
  });
  const open = $derived(opened ?? factions[0]?.key ?? "");

  const size = (p: ShipPart) => p.stat?.replace(/^S(\d+)$/, "Size $1") ?? "";
  /** How else to get what no shop sells. */
  const OTHER: CatalogSource[] = ["market", "craft", "reward", "loot"];
  function wayText(source: CatalogSource, item: CatalogItemView): string {
    if (source === "craft") return item.craft && owns(item.craft.blueprint) ? "You can craft it" : "Can be crafted";
    return source === "market" ? "Offered by players" : source === "reward" ? "A mission reward" : "Found as loot";
  }
</script>

{#snippet toggle(key: string, total: number, first: number)}
  {#if total > first}<button type="button" class="link" onclick={() => (all[key] = !all[key])}>{all[key] ? "Show fewer" : `Show all ${fmtN(total)}`}</button>{/if}
{/snippet}

{#snippet part(p: ShipPart, rare: boolean)}
  {@const { icon: Icon, hue } = lookOf(p.shelf.name)}
  {@const item = itemOf(p.guid)}
  {@const held = heldOf(item?.guids ?? [p.guid])}
  <a class="part" class:here={p.guid === carries} style:--hue={hue} href="/catalog?sel={encodeURIComponent(p.guid)}">
    <span class="mark"><Icon size={15} /></span>
    <span class="cell">
      <span data-tip={p.name}>{p.name}</span>
      <small>{#if size(p)}<span>{size(p)}</span>{/if}<span>{p.shelf.one}</span>{#if held}<span class="good">You hold {fmtN(held)}</span>{/if}</small>
    </span>
    {#if rare}
      <span class="ways">
        {#each item ? OTHER.filter((s) => item.sources.includes(s)) : [] as s (s)}
          {@const Way = SOURCE_LOOK[s].icon}
          <span class="mark" style:--hue={SOURCE_LOOK[s].hue} role="img" aria-label={wayText(s, item!)} data-tip={wayText(s, item!)}><Way size={14} /></span>
        {/each}
      </span>
      <span class="share">
        {#if ship.loadouts > 1}<b>{fmtN(p.carrying)} of {fmtN(ship.loadouts)}</b><u><i style:width="{(p.carrying / ship.loadouts) * 100}%"></i></u>{/if}
      </span>
    {:else}
      <small>{ship.loadouts > 1 ? `${fmtN(p.carrying)} of ${fmtN(ship.loadouts)}` : ""}</small>
      <b>{fmtN(p.price ?? 0)}</b>
    {/if}
  </a>
{/snippet}

<DetailPane
  label={ship.name}
  title={ship.name}
  sub={ship.role ?? ""}
  icon={look.icon}
  hue={look.hue}
  figures={[
    ...(priced ? [{ label: "not in shops", value: fmtN(ship.unsold.length) }] : []),
    { label: ship.parts.length === 1 ? "part" : "parts", value: fmtN(ship.parts.length) },
    { label: ship.missions === 1 ? "mission" : "missions", value: fmtN(ship.missions) },
    { label: ship.loadouts === 1 ? "loadout" : "loadouts", value: fmtN(ship.loadouts) },
  ]}
  of={from}
  back={onback && { label: "Mission ships", press: onback }}
>
  {#if wanted.length}
    <section>
      <h3>{priced ? "No shop sells" : "Parts on it"}<span>{ship.loadouts > 1 ? `in how many of ${fmtN(ship.loadouts)} loadouts` : plural(wanted.length, "part")}</span></h3>
      {#each wanted.slice(0, all.wanted ? undefined : FIRST) as p (p.guid)}{@render part(p, true)}{/each}
      {@render toggle("wanted", wanted.length, FIRST)}
    </section>
  {/if}
  {#if sold.length}
    <section>
      <h3>{wanted.length ? "Also in shops" : "Parts, all in shops"}<span>lowest price, aUEC</span></h3>
      {#each sold.slice(0, all.sold ? undefined : firstSold) as p (p.guid)}{@render part(p, false)}{/each}
      {@render toggle("sold", sold.length, firstSold)}
    </section>
  {/if}
  <section>
    <h3>Missions that bring it<span>{factions.length > 1 ? `${fmtN(ship.missions)} from ${factions.length} factions` : fmtN(ship.missions)}</span></h3>
    {#each factions as f (f.key)}
      {@const on = f.key === open}
      {@const key = `titles ${f.key}`}
      <button type="button" class="faction" aria-expanded={on} onclick={() => (opened = on ? "" : f.key)}>
        <Chevron open={on} dir="right" /><span>{f.name}</span><b>{fmtN(f.count)}</b>
      </button>
      {#if on}
        <div class="titles">
          {#each f.titles.slice(0, all[key] ? undefined : TITLES) as [title, n] (title)}
            <p><span data-tip={title}>{title}</span>{#if n > 1}<small>{fmtN(n)} missions</small>{/if}</p>
          {/each}
          {#if f.unnamed && (all[key] || f.titles.length <= TITLES)}<p>{fmtN(f.unnamed)} without a name</p>{/if}
          {@render toggle(key, f.titles.length, TITLES)}
        </div>
      {/if}
    {/each}
  </section>
</DetailPane>

<style>
  p {
    margin: 0;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
    white-space: nowrap;
  }
  .good {
    color: var(--success-text);
  }
  .part {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto 68px;
    gap: 0 10px;
    align-items: center;
    min-height: 42px;
    margin: 0 -8px;
    padding: 0 8px;
    border-radius: var(--radius);
    color: inherit;
    text-decoration: none;
  }
  .part:hover {
    background: color-mix(in oklab, var(--hue) 12%, transparent);
  }
  .part.here {
    background: color-mix(in oklab, var(--hue) 20%, var(--background));
  }
  .part:focus-visible,
  .faction:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .mark {
    display: grid;
    color: color-mix(in oklab, var(--hue) 78%, var(--foreground));
  }
  .cell {
    min-width: 0;
    line-height: 1.3;
  }
  .cell > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cell > span {
    font-weight: 500;
  }
  .cell small span {
    display: inline-block;
    margin-right: 12px;
  }
  .cell small span:last-child {
    margin-right: 0;
  }
  .ways {
    display: flex;
    gap: 7px;
  }
  .part > b,
  .share {
    text-align: right;
  }
  .share b {
    display: block;
    line-height: 1.3;
  }
  u {
    display: block;
    height: 4px;
    margin-top: 4px;
    border-radius: 2px;
    overflow: hidden;
    background: color-mix(in oklab, var(--foreground) 14%, transparent);
  }
  i {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: color-mix(in oklab, var(--hue) 85%, var(--foreground));
  }
  .faction {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto;
    gap: 0 10px;
    align-items: center;
    width: calc(100% + 16px);
    min-height: 30px;
    margin: 0 -8px;
    padding: 0 8px;
    border-radius: var(--radius);
    font-weight: 500;
    cursor: pointer;
  }
  .faction:hover {
    background: color-mix(in oklab, var(--hue) 12%, transparent);
  }
  .titles {
    padding: 0 0 6px 26px;
    line-height: 1.5rem;
    color: color-mix(in oklab, var(--foreground) 76%, var(--background));
  }
  .titles p {
    display: flex;
    gap: 12px;
    justify-content: space-between;
  }
  .titles p span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .titles p small {
    flex: none;
    line-height: inherit;
  }
</style>
