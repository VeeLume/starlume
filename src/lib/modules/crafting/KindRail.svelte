<script lang="ts">
  // The kinds, each with how much of it is yours. All of them stand here
  // whatever the filters say, so none moves.
  import { LayoutList } from "lucide-svelte";
  import BrowseRail from "$lib/components/browse/BrowseRail.svelte";
  import { blueprintsStore, refreshOwnedBlueprints } from "$lib/state/blueprints.svelte";
  import { craftingStore } from "$lib/state/crafting.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { ago } from "$lib/text";
  import { KINDS, type PlacedItem } from "./browse";
  import { lookOf } from "./look";

  let {
    items,
    picked,
    onpick,
  }: {
    items: PlacedItem[];
    /** A kind, "" for all. */
    picked: string;
    onpick: (kind: string) => void;
  } = $props();

  const settings = $derived(settingsStore.current);
  const readable = $derived(!!settings?.online_enabled && !!settings.grpc_enabled && settings.grpc_features.includes("blueprints"));
  const fmt = (n: number) => n.toLocaleString("en-US");
  const count = (list: PlacedItem[]) => ({ own: list.filter((i) => i.owned > 0).length, all: list.length });
  const kinds = $derived(KINDS.map((kind) => ({ kind, ...count(items.filter((i) => i.kind === kind)) })).filter((k) => k.all));
</script>

{#snippet entry(id: string, name: string, { own, all }: { own: number; all: number })}
  {@const look = lookOf(id)}
  {@const Icon = id ? look.icon : LayoutList}
  <button type="button" class="kind" class:on={picked === id} aria-pressed={picked === id} style:--hue={id ? look.hue : "var(--muted-foreground)"} onclick={() => onpick(id)}>
    <span class="icon"><Icon size={17} /></span>
    <span class="name">{name}</span>
    <span><b>{fmt(own)}</b> <small>of {fmt(all)}</small></span>
    <i><u style:width="{all ? (own / all) * 100 : 0}%"></u></i>
  </button>
{/snippet}

<BrowseRail
  label="Kinds"
  note={blueprintsStore.fetchedAt != null ? `Blueprints read ${ago(blueprintsStore.fetchedAt, Date.now())}` : "Your blueprints are not read"}
  read={blueprintsStore.fetchedAt != null}
  busy={blueprintsStore.refreshing}
  onread={readable ? () => void refreshOwnedBlueprints() : undefined}
  error={blueprintsStore.error || craftingStore.error}
>
  {@render entry("", "All kinds", count(items))}
  <p class="label"><span>Kinds</span><span>Yours</span></p>
  {#each kinds as k (k.kind)}{@render entry(k.kind, k.kind, k)}{/each}
</BrowseRail>

<style>
  .kind {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) auto;
    gap: 4px 10px;
    align-items: center;
    align-content: center;
    width: 100%;
    height: 44px;
    padding: 0 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    line-height: 1.35;
    color: var(--text);
    font-variant-numeric: tabular-nums;
    cursor: pointer;
  }
  .kind:hover {
    background: var(--secondary);
  }
  .kind.on {
    background: color-mix(in oklab, var(--hue) 15%, var(--background));
  }
  .kind:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .icon {
    display: grid;
    color: color-mix(in oklab, var(--hue) 80%, var(--foreground));
  }
  .name {
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  i {
    grid-column: 2 / -1;
    height: 3px;
    border-radius: 2px;
    overflow: hidden;
    background: var(--muted);
  }
  .on i {
    background: color-mix(in srgb, var(--text) 16%, transparent);
  }
  u {
    display: block;
    height: 100%;
    background: var(--hue);
  }
  .label {
    display: flex;
    justify-content: space-between;
    margin: 0;
    padding: 14px 10px 4px;
  }
</style>
