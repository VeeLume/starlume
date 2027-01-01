<script lang="ts">
  // The frame of My Items' three pages: the search over them, the place and
  // the kinds on the left, the list, and the picked thing beside it. A place
  // and a kind hold together, and each counts within the other.
  import type { Snippet } from "svelte";
  import { Placeholder, Surface, createScroller, type GroupHeader } from "@veelume/ui";
  import BarLead from "$lib/components/BarLead.svelte";
  import BrowseBar, { type Filter } from "$lib/components/browse/BrowseBar.svelte";
  import BrowseColumns from "$lib/components/browse/BrowseColumns.svelte";
  import BrowseRail from "$lib/components/browse/BrowseRail.svelte";
  import GroupHead from "$lib/components/browse/GroupHead.svelte";
  import ListHead from "$lib/components/browse/ListHead.svelte";
  import PartBar, { type Part } from "$lib/components/browse/PartBar.svelte";
  import { MapPin } from "lucide-svelte";
  import { itemsStore, refreshItems } from "$lib/state/items.svelte";
  import { findSpots, type Heavens, type Spot } from "./model/places";
  import OwnedPane from "./OwnedPane.svelte";
  import OwnedRow from "./OwnedRow.svelte";
  import PlaceField from "./PlaceField.svelte";
  import type { OwnedBrowse } from "./browse";
  import type { GroupView, PaneView, RowView } from "./view";

  let {
    browse,
    title,
    icon,
    hue,
    figures,
    placeholder,
    noun,
    railLabel,
    kinds,
    spots,
    sky,
    count,
    filters = [],
    offers,
    shown,
    sorts,
    parts = [],
    partsLabel = "",
    groups,
    selected,
    paneOf,
    empty,
    onfilter = undefined,
  }: {
    browse: OwnedBrowse;
    title: string;
    icon: unknown;
    hue: string;
    figures: { value: string; label: string }[];
    placeholder: string;
    /** What the list is of: "Items". */
    noun: string;
    railLabel: string;
    /** The left column under the place. It calls what it is given once
     *  something is picked. */
    kinds: Snippet<[close: () => void]>;
    /** Every place with something of yours, whatever is picked. */
    spots: Spot[];
    sky: Heavens;
    /** How many of what the list shows are at a place, or an area of it. */
    count: (at: string) => number;
    filters?: Filter[];
    /** What typing finds beside the rows and the places. */
    offers: { title: string; rows: { key: string; label: string; n: number; icon: unknown; pick: () => void }[] }[];
    /** "36 things". */
    shown: string;
    sorts: { value: string; label: string }[];
    parts?: Part[];
    partsLabel?: string;
    groups: GroupView[];
    /** The key of the picked row, "" for none of them. */
    selected: string;
    paneOf: (key: string) => PaneView | null;
    /** In place of a list without rows. */
    empty: { text: string; label: string; press: () => void };
    /** Another list than the one above: its filters as the page has them. */
    onfilter?: (id: string, value: string) => void;
  } = $props();

  type Patch = Partial<Record<keyof typeof browse.values, string>>;
  const v = $derived(browse.values);
  /** Another list: what was picked in the old one goes, and the first of the
   *  new one is shown. */
  const show = (patch: Patch) => browse.setMany({ sel: "", ...patch });

  // ── The list ──────────────────────────────────────────────────────────────
  type Line = RowView & { group: number };
  const lines = $derived(groups.flatMap((g, group) => g.rows.map((r): Line => ({ ...r, group }))));
  const descriptor = $derived({
    sources: () => lines,
    derive: (list: Line[]) => list,
    groupBy: [{ key: (r: Line) => String(r.group), label: (k: string) => groups[Number(k)]?.label || noun, compare: (a: string, b: string) => Number(a) - Number(b) }],
  });
  /** How wide a row's pills may be. */
  let room = $state(0);

  // A list of other things begins at its top. Its filters as one word: the
  // address also changes with a pick, which must leave the list where it is.
  const scroller = createScroller();
  const listed = $derived(JSON.stringify([v.kind, v.part, v.at, v.show, v.min, v.sort]));
  $effect(() => {
    void listed;
    scroller.toStart({ move: "jump" });
  });

  let beside = $state(true);
  let wide = $state(true);
  const opened = $derived(selected || (beside ? (lines[0]?.key ?? "") : ""));
  const view = $derived(opened ? paneOf(opened) : null);

  // ── The places ────────────────────────────────────────────────────────────
  const offered = $derived([
    ...offers,
    {
      title: "Places",
      rows: (v.q.trim().length > 1 ? findSpots(spots, v.q) : []).map((s) => ({ key: s.id, label: s.rest ? `${s.name} ${s.rest}` : s.name, n: count(s.id), icon: MapPin, pick: () => show({ q: "", at: s.id }) })),
    },
  ]);

  // ── How old it is ─────────────────────────────────────────────────────────
  const at = $derived(itemsStore.summary?.fetched_at ?? null);
  const read = $derived(at ? `Read ${new Date(at * 1000).toLocaleString([], { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}` : "Not read yet");
  const failed = $derived(itemsStore.summary?.failed.length ?? 0);
  const error = $derived(itemsStore.error || (failed ? `${failed === 1 ? "One place" : `${failed} places`} could not be read, what is there is missing here.` : ""));
</script>

{#snippet place()}<PlaceField {spots} {sky} at={v.at} {count} onpick={(at) => show({ at })} />{/snippet}

{#snippet rail(close: () => void)}
  <BrowseRail label={railLabel} top={wide ? place : undefined} note={read} read busy={itemsStore.refreshing} onread={() => void refreshItems()} {error}>{@render kinds(close)}</BrowseRail>
{/snippet}

{#snippet narrowPlace()}<span class="beside">{@render place()}</span>{/snippet}

{#snippet head(menu: Snippet | undefined)}
  <ListHead {icon} {hue} title={menu ?? title} beside={menu ? narrowPlace : undefined} {figures} />
  {#if parts.length > 1}
    <PartBar label={partsLabel} {parts} picked={v.part} {hue} onpick={(part) => show({ part })} />
  {/if}
{/snippet}

{#snippet section(h: GroupHeader<Line>)}
  {@const g = groups[h.rows[0].group]}
  <GroupHead label={h.label} count={g.count} more={g.more} />
{/snippet}

{#snippet none()}{/snippet}

<BarLead>
  <BrowseBar
    q={v.q}
    {placeholder}
    {sorts}
    offers={offered}
    {filters}
    count={shown}
    sort={sorts.some((s) => s.value === v.sort) ? v.sort : sorts[0].value}
    onq={(q) => show({ q })}
    onfilter={(id, value) => (id === "sort" ? browse.set("sort", value) : onfilter?.(id, value))}
  />
</BarLead>

<BrowseColumns --browse-pane="clamp(420px, 29.5%, 500px)" bind:beside bind:wide {rail} {railLabel} heading={title} listLabel={noun} {head} picked={!!selected} onback={() => browse.set("sel", "")}>
  {#snippet list()}
    {#if lines.length}
      <Surface.Root {descriptor} {browse} selected={opened || null} class="min-h-0 flex-1">
        <Surface.List status="ready" scroll={scroller} header={none} group={section}>
          {#snippet row(r: Line)}<OwnedRow bind:room row={r} selected={r.key === opened} onclick={() => browse.set("sel", r.key)} />{/snippet}
        </Surface.List>
      </Surface.Root>
    {:else}
      <div class="none">
        <p>{empty.text}</p>
        <button type="button" onclick={empty.press}>{empty.label}</button>
      </div>
    {/if}
  {/snippet}
  {#snippet pane()}
    {#if view}
      <OwnedPane {view} back={beside ? undefined : { label: noun, press: () => browse.set("sel", "") }} />
    {:else}
      <div>{#if lines.length}<Placeholder>Pick one to see what it is and where.</Placeholder>{/if}</div>
    {/if}
  {/snippet}
</BrowseColumns>

<style>
  .beside {
    width: 230px;
  }
  .beside > :global(.field) {
    margin: 0;
  }
  .none {
    padding: 32px 10px;
  }
  .none p {
    margin: 0 0 8px;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .none button {
    all: unset;
    font-size: 0.875rem;
    color: var(--primary-text);
    cursor: pointer;
  }
  .none button:hover {
    text-decoration: underline;
  }
  .none button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 2px;
  }
</style>
