<script lang="ts">
  // The head of an opened item or ship: its tile, name, kind and actions.
  import type { Snippet } from "svelte";
  import type { Look } from "$lib/catalog/look";

  let { look, title, sub, children }: { look: Look; title: string; sub: string; children?: Snippet } = $props();
  const Icon = $derived(look.icon);
</script>

<header style="--hue: {look.hue}">
  <span class="tile"><Icon size={16} /></span>
  <div>
    <h2>{title}</h2>
    {#if sub}<p>{sub}</p>{/if}
  </div>
  {@render children?.()}
</header>

<style>
  header {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: center;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--border);
  }
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.2rem;
    line-height: 1.2;
    color: var(--text-strong);
  }
  p {
    margin: 2px 0 0;
    font-size: 0.78rem;
    color: var(--text-dim);
  }
  .tile {
    display: grid;
    place-items: center;
    box-sizing: border-box;
    width: 32px;
    height: 32px;
    border: 1px solid color-mix(in srgb, var(--hue) 26%, var(--border));
    border-radius: var(--radius);
    color: color-mix(in srgb, var(--hue) 85%, var(--text));
    background: color-mix(in srgb, var(--hue) 12%, var(--bg-raised));
  }
</style>
