<script lang="ts">
  // One item beside the list: a few figures, its piece and colour, every way to
  // get it as a card, the easiest first, then all of the picked way, and the
  // facts that are no figure. With a place picked on the page, that way is the
  // one shown and the place leads its list.
  import { Select } from "@veelume/ui";
  import type { CatalogDetailView, CatalogSource } from "$lib/bindings";
  import DetailPane from "$lib/components/browse/DetailPane.svelte";
  import PaneLine from "$lib/components/browse/PaneLine.svelte";
  import PieceSwitch from "$lib/components/browse/PieceSwitch.svelte";
  import { figuresOf, labelsOf, piecesOf, placeKey, placeName, plainLabel, variantWord, waysOf, type Around, type Entry, type Member, type Place } from "$lib/catalog/browse";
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
  const facts = $derived(figuresOf(detail?.facts ?? []));
  /** Their place is kept until they are read. */
  const figures = $derived(detail ? facts.figures : [{ label: "\u00a0", value: "\u00a0" }]);
  const sub = $derived([member.shelf.one, item.maker && item.maker !== "Unknown" ? item.maker : ""].filter(Boolean));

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

  /** What the picked way is called over its list, and the sum of it. */
  const LIST: Record<CatalogSource, string> = { shop: "Shops", craft: "The recipe", market: "From players", loot: "Where it lies", ship: "Mission ships", reward: "Missions" };
  const sum = $derived.by(() => {
    if (way === "shop") {
      const highest = Math.max(0, ...shops.map((s) => s.x.price));
      return shops.length < 2 || lowest == null ? "" : highest > lowest ? `${fmtN(lowest)} to ${fmtN(highest)}` : "the same everywhere";
    }
    return way === "ship" ? "Missions" : way === "loot" ? "Chance a box" : "";
  });
  const gap = $derived(lowest == null || !item.market ? null : item.market.price - lowest);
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

<DetailPane
  label={item.name}
  title={item.name}
  sub={subline}
  icon={look.icon}
  hue={look.hue}
  {actions}
  {top}
  {figures}
  of={member.key}
  back={onback && { label: "Items", press: onback }}
>
  <section>
    <h3>How to get it<span>{!sources.length ? "" : sources.length === 1 ? "one way" : `${sources.length} ways, easiest first`}</span></h3>
    {#if sources.length}
      <div class="ways" style:--n={sources.length < 4 ? sources.length : sources.length === 4 ? 2 : 3} role="group" aria-label="Ways to get it">
        {#each sources as s (s)}
          {@const { icon: Icon, hue } = SOURCE_LOOK[s]}
          {@const [figure, under] = card(s)}
          <button type="button" class:on={s === way} aria-pressed={s === way} style:--hue={hue} onclick={() => pickWay(s)}>
            <span class="name"><Icon size={15} />{NAME[s]}</span>
            <b>{figure}</b>
            <small>{under}</small>
          </button>
        {/each}
      </div>
    {:else}
      <p class="dim">The game's data and the shops name no way to get it.</p>
    {/if}
  </section>

  {#if way}
    {@const { icon, hue } = SOURCE_LOOK[way]}
    {@const Icon = icon}
    <section>
      <h3>{LIST[way]}{#if sum}<span>{sum}</span>{/if}</h3>
      <div style:--hue={hue}>
        {#if way === "shop"}
          {#each shops.slice(0, cut) as { x, here }, i (i)}
            <div class="li" class:here>
              <span class="mark"><Icon size={15} /></span>
              <span class="cell"><span>{x.terminal}</span><small><span>{placeName(x.place)}</span>{#if x.system !== x.place}<span>{x.system}</span>{/if}</small></span>
              <small>{lowest != null && x.price > lowest ? `+${fmtN(x.price - lowest)}` : ""}</small>
              <b>{fmtN(x.price)}</b>
            </div>
          {/each}
        {:else if way === "loot"}
          {#each loot.slice(0, cut) as { x, here } (placeKey("loot", x.system, x.kind))}
            <LootRow site={x} item={item.name} {here} />
          {/each}
        {:else if way === "ship"}
          {#each detail?.ships.slice(0, cut) ?? [] as s (s.name)}
            <a class="li" href="/catalog/ships?sel={encodeURIComponent(s.name)}">
              <span class="mark"><Icon size={15} /></span>
              <span class="cell"><span>{s.name}</span><small>{inLoadouts(s.carrying, s.loadouts)}</small></span>
              <span></span>
              <b>{fmtN(s.missions)}</b>
            </a>
          {/each}
        {:else if way === "market" && item.market}
          <PaneLine {icon} {hue} name="Average asked, aUEC" value="~{fmtN(item.market.price)}" />
          <PaneLine {icon} {hue} name="Offers now" value={fmtN(item.market.listings)} />
          <PaneLine {icon} {hue} name="Against the cheapest shop" value={gap == null ? "Not sold there" : `${gap < 0 ? "−" : "+"}${fmtN(Math.abs(gap))}`} />
        {:else if way === "reward"}
          {#each detail?.rewards ?? [] as title, i (i)}<PaneLine {icon} {hue} name={title} />{/each}
        {:else if way === "craft" && detail?.craft}
          {@const c = detail.craft}
          <PaneLine {icon} {hue} name="Blueprint" value={owned ? "Yours" : around.read ? "Not yours" : "Not read"} tone={owned ? "good" : ""} />
          <PaneLine {icon} {hue} name="Time to craft" value={c.seconds ? fmtCraft(c.seconds) : "At once"} />
          <PaneLine {icon} {hue} name="Missions that give it" value={c.missions ? fmtN(c.missions) : "None"} />
          {#if crafting}<a class="link rest" href="/crafting?sel={encodeURIComponent(c.family)}">Open the recipe</a>{/if}
        {/if}
      </div>
      {#if rows > FIRST}<button type="button" class="link rest" onclick={() => (every = !every)}>{every ? "Show fewer" : `Show all ${rows}`}</button>{/if}
    </section>
  {/if}

  {#if facts.rest.length}
    <section>
      <h3>Details</h3>
      {#each facts.rest as f (f.label)}<div class="fact"><span>{f.label}</span><b>{f.value}</b></div>{/each}
    </section>
  {/if}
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
    margin-right: 14px;
  }
  .controls {
    display: grid;
    gap: 10px;
    margin-top: 16px;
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
  b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  /* A card for each way, in the way's own hue. */
  .ways {
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    gap: 6px;
  }
  .ways button {
    all: unset;
    box-sizing: border-box;
    min-width: 0;
    padding: 10px 11px;
    border-radius: 9px;
    background: color-mix(in oklab, var(--hue) 11%, var(--background));
    cursor: pointer;
  }
  .ways button:hover {
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .ways button.on {
    background: color-mix(in oklab, var(--hue) 32%, var(--background));
  }
  .ways button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 0.8125rem;
    white-space: nowrap;
  }
  .name :global(svg),
  .mark {
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .ways b {
    margin-top: 5px;
    font-size: 1rem;
    line-height: 1.25;
  }
  .ways b,
  .ways small,
  .cell > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ways small {
    color: color-mix(in oklab, var(--foreground) 70%, var(--background));
  }
  .li {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto minmax(56px, auto);
    gap: 0 10px;
    align-items: center;
    min-height: 42px;
    margin: 0 -8px;
    padding: 0 8px;
    border-radius: var(--radius);
    color: inherit;
    text-decoration: none;
  }
  a.li:hover {
    background: color-mix(in oklab, var(--hue) 12%, transparent);
  }
  .li.here {
    background: color-mix(in oklab, var(--hue) 20%, var(--background));
  }
  a.li:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .li b {
    text-align: right;
  }
  .mark {
    display: grid;
  }
  .cell {
    min-width: 0;
  }
  .cell > span {
    font-weight: 500;
  }
  .fact {
    display: flex;
    justify-content: space-between;
    gap: 20px;
    padding: 4px 0;
  }
  .fact span {
    flex: none;
    color: color-mix(in oklab, var(--foreground) 82%, var(--background));
  }
  .fact b {
    text-align: right;
  }
  .rest {
    display: inline-block;
    padding: 6px 0;
  }
</style>
