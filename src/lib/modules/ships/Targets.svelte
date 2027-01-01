<script lang="ts">
  // What the open ship's guns can do to every other ship: each gun's shot
  // against all armour, the ships by which guns damage them with how long they
  // last, and the picked one beside the list. Damage: ./model/fight.
  import type { Snippet } from "svelte";
  import { Placeholder, SearchField, Surface, createScroller, type GroupHeader } from "@veelume/ui";
  import { Check, Rocket, X } from "lucide-svelte";
  import type { FleetShipView, ShipRowView } from "$lib/bindings";
  import { shipLook } from "$lib/catalog/look";
  import { holds } from "$lib/search/match";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import GroupHead from "$lib/components/browse/GroupHead.svelte";
  import RailEntry from "$lib/components/browse/RailEntry.svelte";
  import ShipPicture from "./ShipPicture.svelte";
  import TargetPane from "./TargetPane.svelte";
  import TargetStrips from "./TargetStrips.svelte";
  import type { BuildBrowse } from "./browse";
  import type { Gun } from "./model/fight";
  import { bareName, LIST_KINDS } from "./model/list";
  import { armourOf, groupTargets, targetsOf, timeText, type Target, type TargetGun } from "./model/targets";

  let {
    guns,
    gunsWas = null,
    hulls,
    ships,
    browse,
    onswap,
  }: {
    guns: Gun[];
    /** Of the loadout it is compared with. */
    gunsWas?: Gun[] | null;
    hulls: readonly FleetShipView[];
    ships: ShipRowView[];
    /** The page's address: `q`, `kind` and `sel`. */
    browse: BuildBrowse;
    onswap: (g: Gun) => void;
  } = $props();

  const v = $derived(browse.values);
  const all = $derived(targetsOf(guns, hulls, ships));
  const before = $derived(gunsWas ? targetsOf(gunsWas, hulls, ships) : null);
  /** What stood in the same place before damaged so many: the same gun, else
   *  the one that stands where it does now. */
  const was = (g: TargetGun) => {
    const old = before?.guns.filter((x) => x.gun.turret === g.gun.turret);
    if (!old?.length || old.some((x) => x.gun.item === g.gun.item)) return null;
    return old.length === 1 ? old[0].hurts : null;
  };

  const found = $derived(all.targets.filter((t) => holds(`${t.ship.name} ${t.ship.manufacturer ?? ""} ${t.ship.role ?? ""}`, v.q)));
  const shown = $derived(v.kind ? found.filter((t) => t.kind === v.kind) : found);
  const kinds = $derived(LIST_KINDS.filter((k) => all.targets.some((t) => t.kind === k)));
  const groups = $derived(groupTargets(shown, all.guns));
  type Line = Target & { key: string; title: string; group: number };
  const lines = $derived(groups.flatMap((g, group) => g.list.map((t): Line => ({ ...t, key: t.ship.guid, title: t.ship.name, group }))));
  const descriptor = $derived({
    sources: () => lines,
    derive: (list: Line[]) => list,
    groupBy: [{ key: (r: Line) => String(r.group), label: (k: string) => groups[Number(k)]?.label ?? "", compare: (a: string, b: string) => Number(a) - Number(b) }],
  });
  const scroller = createScroller();

  let beside = $state(true);
  const chosen = $derived(all.targets.find((t) => t.ship.guid === v.sel) ?? null);
  const picked = $derived(chosen ?? (beside ? (lines[0] ?? null) : null));
  const pick = (sel: string) => browse.set("sel", sel);
</script>

{#snippet rail(close: () => void)}
  <div class="rail">
    <SearchField placeholder="Find a ship" value={v.q} onsearch={(q) => browse.set("q", q)} />
    <div class="kinds">
      <RailEntry icon={Rocket} hue="var(--primary)" name="All ships" n={found.length} on={!v.kind} onclick={() => (close(), browse.set("kind", ""))} />
      {#each kinds as k (k)}
        <RailEntry {...shipLook(k)} name={k} n={found.filter((t) => t.kind === k).length} on={v.kind === k} onclick={() => (close(), browse.set("kind", v.kind === k ? "" : k))} />
      {/each}
    </div>
  </div>
{/snippet}

{#snippet none()}{/snippet}
{#snippet section(h: GroupHeader<Line>)}<GroupHead label={h.label} count={h.rows.length} />{/snippet}

{#snippet head(menu: Snippet | undefined)}
  {#if menu}{@render menu()}{/if}
  <TargetStrips guns={all.guns} targets={all.targets} {picked} {was} />
{/snippet}

<div class="targets" style:--guns={all.guns.length}>
  {#if guns.length}
    <BrowseColumns --browse-pane="clamp(400px, 29.5%, 500px)" --browse-rail-width="236px" bind:beside {rail} railLabel="Kinds of ships" heading={v.kind || "All ships"} listLabel="Targets" {head} {pane} picked={!!chosen} onback={() => pick("")}>
      {#snippet list()}
        {#if lines.length}
          <div class="col">
            <div class="row caps">
              <span class="armour">Armour</span>
              <span></span><span></span>
              <span class="a1">Ballistic</span><span class="a2">Energy</span>
              {#each all.guns as g (g.gun.item + g.gun.turret)}<span class="g" data-tip={g.gun.name}>{g.short}</span>{/each}
              <span class="num">Shields down</span><span class="num">Destroyed</span>
            </div>
            <Surface.Root {descriptor} {browse} selected={picked?.ship.guid ?? null} class="min-h-0 flex-1">
              <Surface.List status="ready" scroll={scroller} header={none} group={section}>
                {#snippet row(r: Line)}
                  <button type="button" class="row" class:on={r.ship.guid === picked?.ship.guid} onclick={() => pick(r.ship.guid)}>
                    <span class="pic"><ShipPicture ship={r.ship} /></span>
                    <span class="what"><b data-tip={r.ship.name}>{bareName(r.ship)}</b><small>{r.ship.role ?? r.kind}</small></span>
                    <span class="num a1">{Math.round(armourOf(r.figures, "physical"))}</span>
                    <span class="num a2">{Math.round(armourOf(r.figures, "energy"))}</span>
                    {#each r.by as hit, i (i)}<span class="g" class:hit>{#if hit}<Check size={16} aria-label="Damages it" />{:else}<X size={16} aria-label="No damage" />{/if}</span>{/each}
                    <span class="num">{timeText(r.shields)}</span>
                    <span class="num">{timeText(r.hull)}</span>
                  </button>
                {/snippet}
              </Surface.List>
            </Surface.Root>
          </div>
        {:else}<p class="nothing">No ship matches.</p>{/if}
      {/snippet}
    </BrowseColumns>
  {:else}
    <Placeholder>This loadout has no guns.</Placeholder>
  {/if}
</div>

{#snippet pane()}
  {#if picked}
    <TargetPane t={picked} guns={all.guns} {onswap} back={beside ? undefined : { label: "Targets", press: () => pick("") }} />
  {:else}<div></div>{/if}
{/snippet}

<style>
  .targets {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .rail {
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
  }
  .kinds {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
  }
  .col {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .col :global([data-rows]) {
    scrollbar-gutter: stable;
  }
  .row {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) 3.5rem 3.5rem repeat(var(--guns), 4.5rem) 5rem 5rem;
    column-gap: 12px;
    align-items: center;
    width: 100%;
    height: 42px;
    padding-right: 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  button.row:hover {
    background: var(--secondary);
  }
  button.row.on {
    background: color-mix(in oklab, var(--hue-apricot) 15%, var(--background));
  }
  button.row:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .caps {
    height: auto;
    padding: 0 10px 2px 0;
    /* As wide as the rows, which their scrollbar makes narrower. */
    overflow: hidden;
    scrollbar-gutter: stable;
    scrollbar-width: thin;
    font-size: 0.75rem;
    color: var(--text-dim);
    cursor: default;
  }
  .caps span {
    grid-row: 2;
    text-align: right;
    white-space: nowrap;
  }
  .caps .armour {
    grid-row: 1;
    grid-column: 3 / 5;
    text-align: center;
  }
  .caps .g {
    text-align: center;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pic {
    width: 44px;
    height: 27px;
    border-radius: 5px;
  }
  .what > * {
    display: block;
    line-height: 1.3;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .what {
    min-width: 0;
  }
  .what b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .num {
    font-weight: var(--weight-semibold);
    text-align: right;
  }
  .caps .num {
    font-weight: 400;
  }
  .g {
    display: grid;
    justify-items: center;
    color: var(--text-dim);
  }
  .caps .g {
    display: block;
  }
  .hit {
    color: var(--success-text);
  }
  .nothing {
    margin: 24px 10px;
    color: var(--text-dim);
  }
  /* The armour stands in the strips and the pane; the names stay whole. */
  @container rows (max-width: 760px) {
    .row {
      grid-template-columns: 44px minmax(0, 1fr) repeat(var(--guns), 3.25rem) 5rem 4.25rem;
      column-gap: 8px;
    }
    .a1,
    .a2,
    .armour {
      display: none;
    }
    .caps span {
      grid-row: 1;
    }
  }
</style>
