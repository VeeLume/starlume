<script lang="ts">
  // A faction's ladder as a row of steps, each as full as you are on it.
  import { rankFill, type FactionEntry } from "./model";

  let { faction, large = false }: { faction: FactionEntry; large?: boolean } = $props();
</script>

<span class="steps" class:large aria-hidden="true">
  {#each faction.ladder?.ranks ?? [] as _, i (i)}<i><u style:width="{rankFill(faction, i)}%"></u></i>{/each}
</span>

<style>
  .steps {
    display: flex;
    flex: none;
    gap: 2px;
    width: 64px;
  }
  i {
    flex: 1;
    height: 5px;
    border-radius: 2px;
    overflow: hidden;
    background: color-mix(in oklab, var(--foreground) 15%, transparent);
  }
  u {
    display: block;
    height: 100%;
    background: color-mix(in oklab, var(--hue) 88%, var(--foreground));
  }
  .large {
    gap: 3px;
    width: 100%;
    margin: 3px 0 7px;
  }
  .large i {
    height: 7px;
    border-radius: 3px;
  }
</style>
