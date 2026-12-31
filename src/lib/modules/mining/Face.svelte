<script lang="ts">
  // Someone in a mining group: a crew mate's initials in their colour, or a
  // mark for you.
  import { User } from "lucide-svelte";
  import Monogram from "$lib/components/Monogram.svelte";

  let { name, hue = undefined, size = 34 }: { /** Null: you. */ name: string | null; hue?: string; size?: number } = $props();
</script>

{#if name === null}
  <span style:--size="{size}px" aria-hidden="true"><User size={size * 0.5} /></span>
{:else}
  <Monogram {name} {size} {hue} />
{/if}

<style>
  span {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--size);
    height: var(--size);
    border-radius: 50%;
    color: var(--primary-text);
    background: color-mix(in srgb, var(--primary) 20%, var(--bg-raised));
    border: 1px solid color-mix(in srgb, var(--primary) 40%, transparent);
  }
</style>
