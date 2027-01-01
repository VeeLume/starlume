<script lang="ts">
  // One rating in a list's row: its points in its class on ground that is the
  // stronger the more they are, and a thin bar for where it stands among all
  // ships.
  import type { Rating } from "./model/fleet";

  let { r }: { r: Rating } = $props();
</script>

<span class="chip" class:size={r.id === "size"} style:--hue={r.hue} style:--on="{r.strength * 100}%" data-tip="{r.label}: {r.raw}">
  <b>{r.text}</b><i><u style:width="{(r.among ?? 0) * 100}%"></u></i>
</span>

<style>
  .chip {
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 3px;
    box-sizing: border-box;
    height: 30px;
    padding: 0 5px;
    border-radius: 6px;
    background: color-mix(in oklab, var(--hue) var(--on), var(--sunk));
    line-height: 1.1;
  }
  b {
    font-size: 0.875rem;
    font-weight: 700;
    color: var(--foreground);
  }
  .size b {
    font-size: 0.75rem;
    font-weight: var(--weight-semibold);
  }
  i {
    width: 100%;
    height: 3px;
    border-radius: 2px;
    background: color-mix(in oklab, var(--foreground) 16%, transparent);
  }
  u {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: color-mix(in oklab, var(--foreground) 80%, transparent);
  }
</style>
