<script lang="ts">
  // One item beside the list: its facts, then every way to get it as cards,
  // the easiest first, and under them all of the picked way. An armour switches
  // its piece and colour here. With a place picked on the page, that way is the
  // one shown and the place leads its list.
  import { Button, Select } from "@veelume/ui";
  import { ArrowUpRight } from "lucide-svelte";
  import type { CatalogDetailView, CatalogSource } from "$lib/bindings";
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import PieceSwitch from "$lib/components/browse/PieceSwitch.svelte";
  import { labelsOf, piecesOf, placeKey, placeName, plainLabel, variantWord, waysOf, type Around, type Entry, type Member, type Place } from "$lib/catalog/browse";
  import { SOURCE_LOOK, lookOf } from "$lib/catalog/look";
  import { fmtChance, fmtCraft, fmtN, plural } from "$lib/catalog/model";
  import { inLoadouts } from "$lib/catalog/ships";
  import { settingsStore } from "$lib/state/settings.svelte";
  import ItemPlan from "./ItemPlan.svelte";
  import LootRow from "./LootRow.svelte";

  let {
    entry,
    member,
    detail,
    place,
    around,
    heldOf,
    onpick,
    onback = undefined,
  }: {
    entry: Entry;
    /** Which of the entry's items is shown. */
    member: Member;
    detail: CatalogDetailView | undefined;
    place: Place | null;
    around: Around;
    heldOf: (guids: string[]) => number;
    onpick: (key: string) => void;
    onback?: () => void;
  } = $props();

  const FIRST = 8;
  const item = $derived(member.item);
  const look = $derived(lookOf(entry.kind));
  const crafting = $derived(settingsStore.current?.enabled_modules.includes("crafting") ?? false);
  const held = $derived(heldOf(item.guids));
  const sub = $derived([member.shelf.one, entry.set && item.stat && entry.part === item.stat ? `${item.stat} armour` : ""].filter(Boolean));

  // ── Which one ─────────────────────────────────────────────────────────────
  const pieces = $derived(piecesOf(entry.members));
  const alike = $derived(entry.members.filter((m) => m.piece === member.piece));
  const choices = $derived(
    labelsOf(alike).map((label) => {
      const m = alike.find((x) => x.label === label)!;
      const n = heldOf(m.item.guids);
      return { value: m.key, label: label || plainLabel(entry), detail: n ? `${fmtN(n)} held` : "" };
    }),
  );
  const heldPieces = $derived(pieces.filter((p) => entry.members.some((m) => m.piece === p && m.label === member.label && heldOf(m.item.guids))));
  /** The same colour of another piece, when it comes in it. */
  function pickPiece(piece: string) {
    const all = entry.members.filter((m) => m.piece === piece);
    onpick((all.find((m) => m.label === member.label) ?? all[0]).key);
  }

  // ── The ways ──────────────────────────────────────────────────────────────
  const NAME: Record<CatalogSource, string> = { shop: "Shop", craft: "Craft", market: "Players", loot: "Loot", ship: "Mission ships", reward: "Mission reward" };
  const owned = $derived(!!item.craft && around.owns(item.craft.blueprint));
  const sources = $derived(waysOf(item, around.owns));
  function card(source: CatalogSource): [figure: string, under: string] {
    switch (source) {
      case "shop":
        return [fmtN(item.shops[0][1]), `aUEC, ${plural(item.shops.length, "place")}`];
      case "craft":
        return [owned ? "Blueprint yours" : around.read ? "No blueprint" : "Blueprint", item.craft?.seconds ? fmtCraft(item.craft.seconds) : ""];
      case "market":
        return [`~${fmtN(item.market!.price)}`, `aUEC, ${item.market!.listings ? plural(item.market!.listings, "offer") : "no offer"}`];
      case "loot":
        return [`${fmtChance(item.loot[0][1])} a box`, `${plural(item.loot.length, "kind")} of place`];
      case "ship":
        return [plural(item.ships, "ship"), item.ships === 1 ? "carries it" : "carry it"];
      case "reward":
        return [detail ? plural(detail.rewards.length, "mission") : "Missions", detail?.rewards.length === 1 ? "hands it out" : "hand it out"];
    }
  }
  let wanted = $state<CatalogSource | "">("");
  let every = $state(false);
  // Another item, or another place, starts from its own best way.
  const from = $derived(`${member.key}|${place?.key ?? ""}`);
  $effect.pre(() => {
    void from;
    wanted = "";
    every = false;
  });
  const way = $derived(
    wanted && sources.includes(wanted) ? wanted : place && sources.includes(place.source) && [...item.shops, ...item.loot].some(([p]) => p === place.index) ? place.source : sources[0],
  );
  function pickWay(source: CatalogSource) {
    wanted = source;
    every = false;
  }

  /** What is at the picked place, before the rest. */
  const hereFirst = <T,>(list: T[], key: (x: T) => string) =>
    list.map((x) => ({ x, here: !!place && key(x) === place.key })).sort((a, b) => Number(b.here) - Number(a.here));
  const shops = $derived(hereFirst(detail?.shops ?? [], (s) => placeKey("shop", s.system, s.place)));
  const loot = $derived(hereFirst(detail?.loot ?? [], (l) => placeKey("loot", l.system, l.kind)));
  const lowest = $derived(item.shops[0]?.[1] ?? null);
  const rows = $derived(way === "shop" ? shops.length : way === "loot" ? loot.length : way === "ship" ? (detail?.ships.length ?? 0) : 0);
  const cut = $derived(every ? rows : FIRST);

  const market = $derived.by(() => {
    if (!item.market) return [];
    const { price, listings } = item.market;
    const gap = lowest == null ? null : price - lowest;
    return [
      { label: "Average asked, aUEC", value: `~${fmtN(price)}` },
      { label: "Offers now", value: fmtN(listings) },
      { label: "Against the cheapest shop", value: gap == null ? "Not sold there" : `${gap < 0 ? "−" : "+"}${fmtN(Math.abs(gap))}` },
    ];
  });
</script>

{#snippet subline()}
  <span class="sub">{#each sub as s (s)}<span>{s}</span>{/each}{#if held}<span class="good">You hold {fmtN(held)}</span>{/if}</span>
{/snippet}

{#snippet actions()}<ItemPlan {item} />{/snippet}

{#snippet top()}
  {#if pieces.length > 1 || choices.length > 1}
    <div class="controls">
      {#if pieces.length > 1}<PieceSwitch {pieces} picked={member.piece} marked={heldPieces} mark="you hold it" onpick={pickPiece} />{/if}
      {#if choices.length > 1}
        <div class="line">
          <Select class="variant" label={variantWord(entry) === "colour" ? "Colour" : "Version"} options={choices} value={member.key} onchange={onpick} />
          <span class="dim">{plural(choices.length, variantWord(entry))}</span>
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet figures(list: { label: string; value: string; good?: boolean }[])}
  <dl>
    {#each list as f (f.label)}<div><dt>{f.label}</dt><dd class:good={f.good} data-tip={f.value}>{f.value}</dd></div>{/each}
  </dl>
{/snippet}

<DetailPane
  label={item.name}
  title={item.name}
  sub={subline}
  icon={look.icon}
  hue={look.hue}
  {actions}
  {top}
  figures={[]}
  of={member.key}
  back={onback && { label: "Items", press: onback }}
>
  {#if detail?.facts.length}{@render figures(detail.facts)}{/if}
  <section>
    <h3>How to get it<span>{!sources.length ? "" : sources.length === 1 ? "one way" : `${sources.length} ways, easiest first`}</span></h3>
    {#if sources.length}
      <div class="ways" role="group" aria-label="Ways to get it">
        {#each sources as s (s)}
          {@const { icon: Icon, hue } = SOURCE_LOOK[s]}
          {@const [figure, under] = card(s)}
          <button type="button" class:on={s === way} aria-pressed={s === way} onclick={() => pickWay(s)}>
            <span class="name"><span style:color={hue}><Icon size={14} /></span>{NAME[s]}</span>
            <b>{figure}</b>
            <small>{under}</small>
          </button>
        {/each}
      </div>
    {:else}
      <p class="dim">The game's data and the shops name no way to get it.</p>
    {/if}

    {#if way === "shop"}
      {#each shops.slice(0, cut) as { x, here }, i (i)}
        <div class="li" class:here>
          <span class="cell"><span>{x.terminal}</span><small><span>{placeName(x.place)}</span>{#if x.system !== x.place}<span>{x.system}</span>{/if}</small></span>
          <small>{lowest != null && x.price > lowest ? `+${fmtN(x.price - lowest)}` : ""}</small>
          <b>{fmtN(x.price)}</b>
        </div>
      {/each}
    {:else if way === "loot"}
      <div class="loot">
        {#each loot.slice(0, cut) as { x, here } (placeKey("loot", x.system, x.kind))}
          <LootRow site={x} item={item.name} best={x === detail?.loot[0]} {here} />
        {/each}
      </div>
    {:else if way === "ship"}
      <p class="cols dim"><span>Ship</span><span>Missions</span></p>
      {#each detail?.ships.slice(0, cut) ?? [] as s (s.name)}
        <a class="li" href="/catalog/ships?sel={encodeURIComponent(s.name)}">
          <span class="cell"><span>{s.name}</span><small>{inLoadouts(s.carrying, s.loadouts)}</small></span>
          <span></span>
          <b>{fmtN(s.missions)}</b>
        </a>
      {/each}
    {:else if way === "market"}
      <div class="alone">{@render figures(market)}</div>
    {:else if way === "reward"}
      {#each detail?.rewards ?? [] as title, i (i)}<div class="li"><span>{title}</span></div>{/each}
    {:else if way === "craft" && detail?.craft}
      {@const c = detail.craft}
      <div class="alone">
        {@render figures([
          { label: "Blueprint", value: owned ? "Yours" : around.read ? "Not yours" : "Not read", good: owned },
          { label: "Time to craft", value: c.seconds ? fmtCraft(c.seconds) : "At once" },
          { label: "Missions that give it", value: c.missions ? fmtN(c.missions) : "None" },
        ])}
        {#if crafting}<Button variant="secondary" href="/crafting?sel={encodeURIComponent(c.family)}">Open the recipe<ArrowUpRight size={14} /></Button>{/if}
      </div>
    {/if}
    {#if rows > FIRST}<button type="button" class="link rest" onclick={() => (every = !every)}>{every ? "Show fewer" : `Show all ${rows}`}</button>{/if}
  </section>
</DetailPane>

<style>
  p {
    margin: 0;
  }
  .dim,
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .good {
    color: var(--success-text);
  }
  .sub span,
  small span {
    display: inline-block;
    margin-right: 12px;
  }
  .controls {
    display: grid;
    gap: 10px;
    padding: 0 18px 14px;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 32px;
  }
  .line :global(.variant) {
    flex: 0 1 240px;
    min-width: 0;
  }
  /* As many as there are, each as wide as it needs to be. */
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 1px;
    margin: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
    background: var(--border);
  }
  dl > div {
    flex: 1 1 auto;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
    padding: 8px 12px;
    background: var(--card);
  }
  dt {
    font-size: 0.75rem;
    color: var(--text-dim);
    white-space: nowrap;
  }
  dd {
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  dd.good {
    color: var(--success-text);
  }
  .ways {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
    margin-bottom: 12px;
  }
  .ways button {
    all: unset;
    box-sizing: border-box;
    min-width: 0;
    padding: 9px 12px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    cursor: pointer;
  }
  .ways button:hover {
    background: var(--secondary);
  }
  .ways button.on {
    border-color: var(--primary);
    background: var(--accent);
  }
  .ways button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-bottom: 4px;
    font-size: 0.75rem;
    white-space: nowrap;
    color: var(--text-dim);
  }
  .name span {
    display: grid;
  }
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .ways b,
  .ways small,
  .cell > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(64px, auto);
    gap: 0 12px;
    align-items: center;
    min-height: 42px;
    margin: 0 -8px;
    padding: 0 8px;
    border-radius: var(--radius);
    color: inherit;
    text-decoration: none;
  }
  .li.here,
  a.li:hover {
    background: var(--secondary);
  }
  a.li:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .li b {
    text-align: right;
  }
  .cell {
    min-width: 0;
  }
  .cols {
    display: flex;
    justify-content: space-between;
  }
  .alone {
    display: grid;
    gap: 12px;
    justify-items: start;
  }
  .alone dl {
    width: 100%;
    box-sizing: border-box;
  }
  .rest {
    display: inline-block;
    padding: 8px 0;
    font-size: 0.75rem;
  }
</style>
