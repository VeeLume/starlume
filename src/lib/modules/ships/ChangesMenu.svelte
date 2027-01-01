<script lang="ts">
  // What is fitted differently from the loadout compared with: each part with
  // what was there, its ratings then and now, and a way to put it back.
  import { Popup } from "@veelume/ui";
  import { ChevronDown, Undo2 } from "lucide-svelte";
  import { plural } from "$lib/catalog/model";
  import type { PartChange } from "./model/changes";
  import type { RatePart } from "./model/partRating";
  import { SYSTEMS } from "./SlotCards.svelte";

  let { changes, name, rate, onundo }: { changes: PartChange[]; /** The loadout compared with. */ name: string; rate: RatePart; onundo: (paths: string[][]) => void } = $props();

  let open = $state(false);
  const count = $derived(changes.reduce((n, c) => n + c.paths.length, 0));
  const look = (c: PartChange) => SYSTEMS.find((s) => s.id === c.now.system);
  const rows = $derived(
    changes.map((c) => {
      const now = c.now.item ? rate(c.now.itemType, c.now.size, c.now.stats) : [];
      const was = c.was && c.was.itemType === c.now.itemType ? rate(c.was.itemType, c.was.size, c.was.stats) : [];
      return { c, ratings: now.map((r, i) => ({ ...r, was: was[i]?.points ?? null })).filter((r) => r.points && r.was && r.points !== r.was) };
    }),
  );
</script>

<div class="changes">
  <button type="button" class="trigger" disabled={!count} aria-haspopup="true" aria-expanded={open} onclick={() => (open = !open)}>{count ? plural(count, "change") : "No changes"}<ChevronDown size={15} /></button>
  <Popup open={open && count > 0} onclose={() => (open = false)} align="end" label="Changes">
    <div class="list">
      <p>Changed from {name}<button type="button" class="all" onclick={() => onundo(changes.flatMap((c) => c.paths))}>Put all back</button></p>
      {#each rows as { c, ratings } (c.paths[0].join("/"))}
        {@const l = look(c)}
        <div class="row" style:--hue={l?.hue ?? "var(--muted-foreground)"}>
          <span class="sz">S{c.now.size || c.was?.size || ""}</span>
          <span class="what">
            <b>{c.paths.length > 1 ? `${c.paths.length}× ` : ""}{c.now.name ?? "Empty"}</b>
            <small>{c.was ? `was ${c.was.name}` : "was empty"}</small>
          </span>
          <span class="rs">{#each ratings as r (r.key)}<span><small>{r.label}</small><i>{r.was}</i><b class:up={r.points! > r.was!}>{r.points}</b></span>{/each}</span>
          <button type="button" class="undo" aria-label="Put back {c.was?.name ?? 'the empty port'}" data-tip="Put back" onclick={() => onundo(c.paths)}><Undo2 size={15} /></button>
        </div>
      {/each}
    </div>
  </Popup>
</div>

<style>
  .changes {
    position: relative;
  }
  button {
    all: unset;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .trigger {
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-width: 8.25rem;
    height: var(--control);
    padding: 0 12px;
    border-radius: var(--radius);
    background: var(--secondary);
    font-size: 0.875rem;
    color: var(--text);
  }
  .trigger:disabled {
    color: var(--text-dim);
    cursor: default;
  }
  .list {
    width: 27rem;
    max-width: 88vw;
    padding: 10px;
  }
  p {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    margin: 0 4px 6px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .all {
    color: var(--primary-text);
  }
  .all:hover {
    text-decoration: underline;
  }
  .row {
    display: grid;
    grid-template-columns: 26px minmax(0, 1fr) auto 28px;
    gap: 10px;
    align-items: center;
    min-height: 44px;
    padding: 0 4px;
  }
  .sz {
    display: grid;
    place-items: center;
    height: 26px;
    border-radius: 6px;
    font-size: 0.75rem;
    font-weight: 700;
    color: color-mix(in oklab, var(--hue) 70%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 22%, var(--background));
  }
  .what > * {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .what b {
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .rs {
    display: flex;
    gap: 14px;
    font-size: 0.875rem;
  }
  .rs > span {
    display: flex;
    align-items: baseline;
    gap: 5px;
  }
  .rs i {
    font-style: normal;
    color: var(--text-dim);
  }
  .rs b {
    color: var(--destructive-text);
  }
  .rs b.up {
    color: var(--success-text);
  }
  .undo {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 7px;
    color: var(--text-dim);
  }
  .undo:hover {
    background: var(--secondary);
    color: var(--text);
  }
</style>
