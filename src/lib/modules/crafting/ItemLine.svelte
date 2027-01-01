<script lang="ts">
  // An item in the list: what it is, what it is made of (the larger, the more
  // of it; an outline where your stock is short of it), the time, how much of
  // it is yours, and what stands between you and crafting it. One you have no
  // blueprint of is quieter.
  import { Bookmark, Target } from "lucide-svelte";
  import OreCube from "$lib/components/OreCube.svelte";
  import { oreHue } from "$lib/ores";
  import { needOf } from "$lib/recipe";
  import { makerOf, partText, sayOf, type PlacedItem } from "./browse";
  import { lookOf } from "./look";
  import { classText, fmtAmount, fmtTime } from "./model";

  let {
    item,
    selected,
    under,
    onclick,
  }: {
    item: PlacedItem;
    selected: boolean;
    /** The heading above says its part already. */
    under: boolean;
    onclick: () => void;
  } = $props();

  const look = $derived(lookOf(item.kind));
  const Icon = $derived(look.icon);
  const first = $derived(item.families[0].variants[0]);
  const facts = $derived([under ? "" : partText(item), classText(first), makerOf(first)].filter(Boolean));
  const more = $derived(item.set ? (item.colours > 1 ? `${item.colours} colours` : "") : item.blueprints > 1 ? `${item.blueprints} variants` : "");
  const { say, under: about } = $derived(sayOf(item));
  /** Which pieces of a set you have a blueprint of, not in how many colours. */
  const owned = $derived(new Set(item.ownedPieces));

  /** What the recipe takes, one mark per material however many slots take it. */
  const materials = $derived.by(() => {
    const by = new Map<string, { name: string; bulk: boolean; amount: number }>();
    for (const m of item.lead.variants[0].materials) {
      const had = by.get(m.name);
      if (had) had.amount += needOf(m);
      else by.set(m.name, { name: m.name, bulk: m.scu != null, amount: needOf(m) });
    }
    const all = [...by.values()];
    const most = Math.max(0.01, ...all.filter((m) => m.bulk).map((m) => m.amount));
    const wide = all.length > 3 ? 16 : 25;
    return all.map((m) => {
      const short = item.lacks.includes(m.name);
      return {
        ...m,
        short,
        tip: `${m.name}, ${fmtAmount(m.amount, m.bulk)}${short ? ", too little in stock" : ""}`,
        size: Math.round(wide * (m.bulk ? Math.cbrt(Math.max(0.08, m.amount / most)) : 0.55)),
      };
    });
  });
</script>

<button type="button" class="item" class:on={selected} class:shut={!item.owned} data-open aria-pressed={selected} style:--hue={look.hue} {onclick}>
  <span class="tile" data-tip={item.kind} role="img" aria-label={item.kind}><Icon size={15} /></span>
  <span class="cell">
    <span class="title">
      <b>{item.title}</b>
      {#if more}<small>{more}</small>{/if}
      {#if item.mark === "planned"}<span class="mark" data-tip="In your plans" role="img" aria-label="In your plans"><Target size={13} /></span>
      {:else if item.mark}<span class="mark" data-tip="Bookmarked in Plans" role="img" aria-label="Bookmarked in Plans"><Bookmark size={13} /></span>{/if}
    </span>
    <span class="facts">
      {#if item.set}
        {#each item.pieces as p (p.name)}<small class:yours={owned.has(p.name)}>{p.name}</small>{/each}
      {:else}
        {#each facts as f (f)}<small>{f}</small>{/each}
      {/if}
    </span>
  </span>
  <span class="made">
    {#each materials as m (m.name)}<span data-tip={m.tip} role="img" aria-label={m.tip}><OreCube hue={oreHue(m.name)} size={m.size} gem={!m.bulk} outline={m.short} /></span>{/each}
  </span>
  <span class="time">{fmtTime(item.lead.variants[0].craftSeconds)}</span>
  <span class="cell right own">
    {#if item.owned}<span>{item.blueprints === 1 ? "Yours" : `${item.owned} of ${item.blueprints}`}</span>{#if item.blueprints > 1}<small>yours</small>{/if}{/if}
  </span>
  <span class="cell right">
    <b class="say" class:ready={item.stage === "ready"} class:short={item.owned > 0 && item.lacks.length > 0} data-tip={item.lacks.length > 2 ? item.lacks.join(", ") : undefined}>{say}</b>
    <small>{about}</small>
  </span>
</button>

<style>
  .item {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) 84px 48px 56px 168px;
    column-gap: 14px;
    align-items: center;
    width: 100%;
    height: 46px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.3;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .item:hover {
    background: var(--secondary);
  }
  .item.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  .item:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 7px;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .on .tile {
    background: color-mix(in oklab, var(--hue) 32%, var(--background));
  }
  .cell {
    min-width: 0;
  }
  .cell > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cell > .title {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .title b {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .title small {
    flex: none;
  }
  .mark {
    flex: none;
    align-self: center;
    color: var(--primary-text);
  }
  .cell > .facts {
    display: flex;
    gap: 14px;
  }
  .facts small {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  .made {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .right,
  .time {
    text-align: right;
  }
  .say {
    font-size: 0.9375rem;
    color: var(--text-strong);
  }
  .facts .yours,
  .ready {
    color: var(--success-text);
  }
  .short {
    color: var(--warning-text);
  }
  .shut .title b,
  .shut .time {
    font-weight: 400;
    color: var(--text-dim);
  }
  .shut .say {
    font-weight: 400;
    color: var(--text);
  }
  .shut .tile {
    opacity: 0.6;
  }
  /* A narrow list keeps the name readable: the recipe itself has the rest. */
  @container rows (max-width: 719px) {
    .item {
      grid-template-columns: 30px minmax(0, 1fr) 84px 48px 132px;
      column-gap: 12px;
    }
    .own {
      display: none;
    }
  }
  @container rows (max-width: 559px) {
    .item {
      grid-template-columns: 30px minmax(0, 1fr) 84px 124px;
    }
    .time {
      display: none;
    }
  }
  @container rows (max-width: 439px) {
    .item {
      grid-template-columns: 30px minmax(0, 1fr) 124px;
    }
    .made {
      display: none;
    }
  }
</style>
