<script lang="ts">
  // The ships picked to compare, under the list while there are any.
  import { Button } from "@veelume/ui";
  import { X } from "lucide-svelte";
  import type { ShipRowView } from "$lib/bindings";
  import { bareName } from "./model/list";
  import ShipPicture from "./ShipPicture.svelte";

  let { ships, onremove, onclear }: { ships: ShipRowView[]; onremove: (guid: string) => void; onclear: () => void } = $props();
</script>

<div class="tray" role="group" aria-label="To compare">
  <div class="picked">
    {#each ships as s (s.guid)}
      <button type="button" aria-label="Leave out {s.name}" data-tip={s.name} onclick={() => onremove(s.guid)}>
        <span class="pic"><ShipPicture ship={s} /></span><b>{bareName(s)}</b><X size={13} />
      </button>
    {/each}
  </div>
  <Button variant="secondary" onclick={onclear}>Clear</Button>
  <Button variant="primary" href="/ships/compare" disabled={ships.length < 2}>{ships.length < 2 ? "Pick one more" : `Compare ${ships.length}`}</Button>
</div>

<style>
  .tray {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
    padding: 8px;
    border-radius: 12px;
    background: var(--popover);
  }
  .picked {
    flex: 1;
    display: flex;
    gap: 8px;
    min-width: 0;
  }
  button {
    all: unset;
    box-sizing: border-box;
    flex: 0 1 auto;
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
    height: 36px;
    padding: 0 10px 0 5px;
    border-radius: var(--radius);
    background: var(--secondary);
    font-size: 0.875rem;
    color: var(--text);
    cursor: pointer;
  }
  button:hover {
    background: color-mix(in oklab, var(--foreground) 14%, var(--background));
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  button > :global(svg) {
    flex: none;
    color: var(--text-dim);
  }
  .pic {
    flex: none;
    width: 44px;
    height: 26px;
    border-radius: 5px;
  }
  b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  @container rows (max-width: 639px) {
    .pic {
      display: none;
    }
    button {
      padding-left: 10px;
    }
  }
</style>
