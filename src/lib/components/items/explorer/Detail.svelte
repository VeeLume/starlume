<script lang="ts">
  // The item sheet: what the selection is and where — the explorer opens it
  // beside the cards while something is picked (design pass). Sections fill
  // in as the game data grows; a material gets its own read
  // (ResourceDetail).
  import { Button } from "@veelume/ui";
  import { Dot, Paperclip } from "lucide-svelte";
  import { kitOf } from "../model/classify";
  import { avgIngredientQuality, statDeltas } from "../model/crafted";
  import { offSaved } from "../model/loadout";
  import {
    ancestors,
    container,
    isFolder,
    pathLabel,
    stowed,
    units,
    visible,
    type ItemNode,
    type Node,
    type Tree,
  } from "../model/tree";
  import Delta from "./Delta.svelte";
  import Quality from "./Quality.svelte";
  import ResourceDetail from "./ResourceDetail.svelte";
  import Pill from "$lib/components/Pill.svelte";
  import { fmtN, nodeIcon, rentalEnd, SOURCE } from "./ui";
  import { categoryOf } from "../model/classify";
  import { untrack } from "svelte";
  import { goto } from "$app/navigation";
  import { ArrowUpRight } from "lucide-svelte";
  import { NO_READ } from "$lib/ownedShips";
  import { dataStore } from "$lib/state/data.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { loadShips, openCopy, shipsStore } from "$lib/state/ships.svelte";

  let {
    node,
    tree,
    showBricked,
    here,
    ongo,
  }: {
    node: Node | null;
    tree: Tree;
    showBricked: boolean;
    /** The stack the selection stands for in the open container. */
    here: ItemNode[];
    ongo: (folder: Node, select?: Node) => void;
  } = $props();

  const item = $derived(node?.type === "item" ? node : null);
  const crafted = $derived(item?.item.crafted ?? null);
  const kit = $derived(item?.item.kind.item_type === "WeaponPersonal" ? kitOf(item) : []);
  const attached = $derived(
    item && item.item.kind.item_type !== "WeaponPersonal"
      ? item.kids.filter((k): k is ItemNode => k.type === "item" && !isFolder(k) && visible(k, showBricked))
      : [],
  );
  const chain = $derived(
    node ? ancestors(node).filter((x) => !(x.type === "place" && (x.level === "root" || x.level === "system"))) : [],
  );
  const elsewhere = $derived.by(() => {
    if (!item) return [];
    const m = new Map<string, { c: Node; n: number; first: ItemNode }>();
    for (const x of tree.byKind.get(item.item.kind.guid) ?? []) {
      if (x === item || here.includes(x) || !visible(x, showBricked)) continue;
      const c = container(x);
      if (!c) continue;
      const e = m.get(c.id) ?? { c, n: 0, first: x };
      e.n += x.item.stack;
      m.set(c.id, e);
    }
    return [...m.values()].sort((a, b) => b.n - a.n).slice(0, 6);
  });
  const inside = $derived.by(() => {
    if (!node || node.type === "item" || (node.type === "place" && node.level === "group")) return [];
    const cats = new Map<string, number>();
    const mats = new Set<string>();
    const walk = (x: Node) => {
      for (const k of x.kids) {
        if (k.type === "item" && visible(k, showBricked)) {
          if (k.item.resource) mats.add(k.item.resource.name);
          else cats.set(categoryOf(k), (cats.get(categoryOf(k)) ?? 0) + k.item.stack);
        }
        if (k.type !== "ship" || node.type !== "ship") walk(k);
      }
    };
    walk(node);
    if (mats.size) cats.set("Resources", mats.size);
    return [...cats.entries()].sort((a, b) => Number(a[0] === "Other") - Number(b[0] === "Other") || b[1] - a[1]);
  });
  // "Open in Ships": the same ship in the planner, on this copy's saved
  // loadout. Only a copy with an entitlement has one there (a bricked
  // leftover has none), and only while Ships is a module in use. The
  // button is there from the start and off until the catalog says the
  // class is one of its ships, so nothing moves when the list arrives.
  const shipsOn = $derived(settingsStore.current?.enabled_modules.includes("ships") ?? false);
  const copy = $derived(node?.type === "ship" && node.ship.key.startsWith("urn:") ? node.ship : null);
  const inShips = $derived(!!copy && !!shipsStore.ships?.some((s) => s.guid === copy.kind.guid.toLowerCase()));
  $effect(() => {
    const c = dataStore.channel;
    if (shipsOn && copy && c && !shipsStore.ships) untrack(() => void loadShips(c));
  });
  function openInShips() {
    const c = dataStore.channel;
    if (!copy || !c) return;
    void openCopy(c, copy.kind.guid.toLowerCase(), copy.key);
    void goto("/ships?tab=build");
  }

  const subtitle = $derived(
    !node
      ? ""
      : node.type === "place"
        ? node.sub
        : node.type === "ship"
          ? `Ship${node.ship.kind.size ? ` · S${node.ship.kind.size}` : ""}`
          : `${categoryOf(node)}${node.item.kind.size && ["Ship parts", "Weapons"].includes(categoryOf(node)) ? ` · S${node.item.kind.size}` : ""}`,
  );
</script>

{#if !node}
  <p class="dim">Select an item to see where it is and what it is.</p>
{:else if item?.item.resource}
  <ResourceDetail node={item} {tree} {ongo} />
{:else}
  <div class="head">
    <div class="titles">
      <h3>{node.name}</h3>
      <p class="sub">{subtitle}{here.length > 1 ? ` · ${here.reduce((s, x) => s + x.item.stack, 0)} here` : ""}</p>
    </div>
    {#if crafted}{@const q = avgIngredientQuality(crafted)}{#if q != null}<Quality {q} prefix="avg Q" />{/if}{/if}
  </div>
  {#if item}
    <div class="tags">
      {#if item.item.fitted && container(item)?.type === "ship"}<Pill label="fitted" />{/if}
      {#if item.item.ownership === "rented"}<Pill label="rented" tone="warning" />{/if}
      {#if item.item.ownership === "bricked"}<Pill label="bricked" tone="destructive" />{/if}
      {#if item.item.ammo != null}<Pill label={`${item.item.ammo} rds`} />{/if}
    </div>
  {/if}

  {#if node.type === "ship"}
    {@const s = node.ship}
    {@const off = offSaved(s)}
    <h4>Ship</h4>
    <dl>
      {#if SOURCE[s.source]}<dt>Source</dt><dd>{SOURCE[s.source]}</dd>{/if}
      {#if s.rental_expiry}<dt>Rental</dt><dd class="warn">ends {rentalEnd(s.rental_expiry)}</dd>{/if}
      <dt>Fitted vs saved</dt>
      <dd>
        {#if node.virtual}<span class="dim">{NO_READ[s.geid ? "away" : "not_spawned"]}</span>{:else if off == null}<span class="dim"
            >no saved loadout read</span
          >{:else if off}<span class="warn">{off} differ</span>{:else}<span class="good">match</span>{/if}
      </dd>
      {#if !node.virtual}
        <dt>Fitted parts</dt><dd class="num">{units(node, (x) => x.item.fitted && visible(x, showBricked))}</dd>
        <dt>Stored on board</dt><dd class="num">{stowed(node, (x) => visible(x, showBricked)).reduce((n, x) => n + x.item.stack, 0)}</dd>
      {/if}
    </dl>
    {#if shipsOn && copy}
      <!-- The tip sits around it: a disabled button takes no pointer. -->
      <span class="jump" data-tip={inShips ? "Plan a loadout from this ship's saved one" : "Not a ship the Ships page lists"}
        ><Button variant="secondary" class="w-full" disabled={!inShips} onclick={openInShips}>Open in Ships<ArrowUpRight size={14} /></Button></span
      >
    {/if}
  {/if}

  {#if crafted}
    <h4>Crafted</h4>
    <div class="deltas">{#each statDeltas(crafted) as d (d.name)}<Delta {d} />{/each}</div>
    <p class="ingredients">
      {#each crafted.ingredients as g, i (i)}<span>{g.name ?? "?"} Q{g.quality}</span>{/each}
    </p>
  {/if}

  {#if node.type !== "place" || node.level !== "root"}
    <h4>Where</h4>
    <div class="where">
      {#each chain as x, k (x.id)}
        {@const Icon = x === node ? Dot : nodeIcon(x)}
        <button
          type="button"
          class="where-row"
          class:self={x === node}
          style:padding-left="{k * 12 + 4}px"
          disabled={x === node}
          onclick={() => ongo(isFolder(x) ? x : (container(x) ?? x), x)}><Icon size={12} />{x.name}</button
        >
      {/each}
    </div>
  {/if}

  {#if kit.length || attached.length}
    <h4>Attached</h4>
    {#each kit as k (k.part.id)}
      <div class="att">
        <span class="slot">{k.slot}</span>
        <span class="att-name" class:added={k.state === "added"}>{k.part.item.kind.name}</span>
        {#if k.part.item.ammo != null}<span class="num dim">{k.part.item.ammo} rds</span>{/if}
        {#if k.state === "stock"}<span class="dim">stock</span>{:else if k.state === "added"}<Pill label="added" tone="primary" />{/if}
      </div>
    {/each}
    {#each attached as a (a.id)}
      <div class="att"><Paperclip size={12} /><span class="att-name">{a.item.kind.name}</span></div>
    {/each}
  {/if}

  {#if elsewhere.length}
    <h4>Also elsewhere</h4>
    {#each elsewhere as e (e.c.id)}
      <button type="button" class="link" onclick={() => ongo(e.c, e.first)}
        ><span class="num n">{e.n}×</span><span>{pathLabel(e.c)}</span></button
      >
    {/each}
  {/if}

  {#if inside.length}
    <h4>Inside</h4>
    {#each inside as [c, k] (c)}
      <div class="fact"><span class="dim">{c}</span><span class="num">{fmtN(k)}{#if c === "Resources"}<span class="dim">{" materials"}</span>{/if}</span></div>
    {/each}
  {/if}
{/if}

<style>
  .head {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding-right: 28px;
  }
  .titles {
    flex: 1;
    min-width: 0;
  }
  h3 {
    margin: 0;
    font-family: var(--font-body);
    font-size: 1.1rem;
    font-weight: var(--weight-semibold);
    line-height: 1.3;
    color: var(--text-strong);
  }
  .sub {
    margin: 3px 0 0;
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  h4 {
    margin: 18px 0 6px;
    font-family: var(--font-display);
    font-size: 0.72rem;
    font-weight: 400;
    letter-spacing: var(--label-tracking);
    text-transform: var(--label-transform);
    color: var(--text-faint);
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 5px 12px;
    margin: 0;
    font-size: var(--text-control);
  }
  dt {
    color: var(--text-dim);
  }
  dd {
    margin: 0;
    text-align: right;
  }
  .jump {
    display: block;
    margin-top: 10px;
  }
  .deltas {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .ingredients {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
    margin: 6px 0 0;
    font-family: var(--font-mono);
    font-size: 0.7rem;
    color: var(--text-dim);
  }
  .where {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .where-row,
  .link {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 2px 4px;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--text-dim);
    font: inherit;
    font-size: 0.8rem;
    text-align: left;
    cursor: pointer;
  }
  .where-row:hover:not(.self),
  .link:hover {
    color: var(--text);
    background: var(--bg-raised);
  }
  .where-row.self {
    color: var(--text-strong);
    cursor: default;
  }
  .link .n {
    width: 26px;
    text-align: right;
    color: var(--text);
  }
  .att {
    display: flex;
    align-items: baseline;
    gap: 6px;
    padding: 2px 0;
    font-size: 0.8rem;
    color: var(--text-faint);
  }
  .slot {
    flex: 0 0 26px;
    font-family: var(--font-mono);
    font-size: 0.6rem;
  }
  .att-name {
    flex: 1;
    min-width: 0;
    color: var(--text-dim);
  }
  .att-name.added {
    color: var(--text-strong);
  }
  .fact {
    display: flex;
    justify-content: space-between;
    padding: 2px 0;
    font-size: 0.8rem;
  }
  .dim {
    color: var(--text-dim);
  }
  .warn {
    color: var(--warning-text);
  }
  .good {
    color: var(--success-text);
  }
  .num {
    font-family: var(--font-mono);
  }
</style>
