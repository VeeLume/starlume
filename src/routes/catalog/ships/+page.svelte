<script lang="ts">
  // Mission ships: the ships missions can spawn, with the parts on them (UX
  // board "Item Catalog", 2026-12-22). A place to find parts no shop sells,
  // so the ships with the most of those lead. The game's data says a mission
  // can spawn a ship, never how likely.
  import { Placeholder, Surface, createBrowseState, sampleRows, type Status } from "@veelume/ui";
  import ShipPane from "$lib/components/catalog/ShipPane.svelte";
  import ShipRow from "$lib/components/catalog/ShipRow.svelte";
  import BarLead from "$lib/components/BarLead.svelte";
  import WordField from "$lib/components/WordField.svelte";
  import { findShips, type Ship } from "$lib/catalog/ships";
  import { itemCatalog } from "$lib/state/itemCatalog.svelte";

  const browse = createBrowseState({
    q: { kind: "text" },
    sel: { kind: "one", default: "", narrows: false },
  });
  const v = $derived(browse.values);

  let sheetOpen = $state(!!browse.values.sel);
  let sheetWidth = $state<number | null>(400);
  /** How wide the rows are: a scrollbar takes its room from them only. */
  let rowWidth = $state(0);

  const ships = $derived(itemCatalog.ships ?? []);
  const shown = $derived(findShips(ships, v.q));
  const opened = $derived(v.sel ? (ships.find((s) => s.name === v.sel) ?? null) : null);
  const priced = $derived(!!itemCatalog.prices?.fetchedAt);

  /** A ship as the kit's list knows its rows. */
  type ShipLine = Ship & { key: string; title: string };
  /** What the list draws while its first rows are on their way. */
  const SAMPLE = sampleRows(12).map(
    ({ key, title }): ShipLine => ({ key, title, name: title, role: "nnnnnnnnnnnn", loadouts: 0, parts: [], unsold: [], missions: [], text: "" }),
  );
  const descriptor = $derived({
    sources: () => shown.map((s): ShipLine => ({ ...s, key: s.name, title: s.name })),
    derive: (list: ShipLine[]) => list,
  });
  const status = $derived<Status>(itemCatalog.ships ? "ready" : itemCatalog.error ? "error" : "loading");

  function pick(ship: Ship) {
    browse.set("sel", ship.name);
    sheetOpen = true;
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key !== "Escape" || !sheetOpen) return;
    if ((e.target as HTMLElement | null)?.closest("input, textarea, select, [role=menu]")) return;
    sheetOpen = false;
  }
</script>

<svelte:window {onkeydown} />

{#snippet columns()}
  <div class="colsrow" aria-hidden="true">
    <div class="ship-grid cols" style:width={rowWidth ? `${rowWidth}px` : undefined}>
      <span></span><span>Ship</span><span class="right">Missions</span><span class="right">Parts</span><span>{priced ? "Not sold in shops" : ""}</span>
    </div>
  </div>
{/snippet}

{#snippet nothing()}
  <p class="nothing">Nothing matches.</p>
{/snippet}

<BarLead>
  <WordField words={[]} q={v.q} placeholder="Ship, part or mission" suggestions={[]} onq={(text) => browse.set("q", text)} onback={() => {}} />
</BarLead>

<div class="work">
  <Surface.Supporting title="Ship" open={sheetOpen} onopen={(next) => (sheetOpen = next)} width={sheetWidth} onresize={(w) => (sheetWidth = w)}>
    {#snippet main()}
      <div class="listbox">
        <Surface.Root {descriptor} {browse} selected={opened?.name ?? null} class="min-h-0 flex-1">
          <Surface.List {status} sample={SAMPLE} header={columns} empty={nothing}>
            {#snippet row(s: ShipLine)}
              <ShipRow bind:width={rowWidth} ship={s} selected={s.name === opened?.name} onclick={() => pick(s)} />
            {/snippet}
          </Surface.List>
        </Surface.Root>
      </div>
    {/snippet}
    {#snippet pane()}
      {#if opened}
        <ShipPane ship={opened} {priced} />
      {:else}
        <Placeholder>Pick a ship to see its parts and missions.</Placeholder>
      {/if}
    {/snippet}
  </Surface.Supporting>
</div>

<style>
  .work {
    flex: 1;
    min-height: 0;
  }
  .listbox {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  /* The columns of the header row and of every ShipRow. */
  .work :global(.ship-grid) {
    display: grid;
    grid-template-columns: 32px minmax(150px, 1fr) 68px 44px minmax(120px, 1.3fr);
    column-gap: 12px;
    align-items: center;
    padding: 0 10px;
  }
  .colsrow {
    flex-shrink: 0;
    border-bottom: 1px solid var(--border);
  }
  .work :global(.ship-grid.cols) {
    box-sizing: border-box;
    height: 30px;
    font-family: var(--font-display);
    font-size: 0.7rem;
    letter-spacing: var(--label-tracking);
    text-transform: var(--label-transform);
    white-space: nowrap;
    color: var(--text-dim);
  }
  .right {
    text-align: right;
  }
  .nothing {
    margin: 0;
    padding: 28px 10px;
    color: var(--text-dim);
  }
</style>
