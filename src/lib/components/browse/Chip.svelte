<script lang="ts">
  // What else narrows the list, beside its name in the head (`ListHead`): a
  // place, a part, a faction. A press leaves it.
  import type { Component } from "svelte";
  import { X } from "lucide-svelte";

  let { icon, hue, name, tip = undefined, onclick }: { icon: unknown; hue: string; name: string; tip?: string; onclick: () => void } = $props();

  const Icon = $derived(icon as Component<{ size?: number }>);
</script>

<button type="button" style:--hue={hue} aria-label="Leave {name}" data-tip={tip} {onclick}><Icon size={15} />{name}<X size={13} /></button>

<style>
  button {
    all: unset;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    padding: 0 10px;
    border-radius: 7px;
    background: color-mix(in oklab, var(--hue) 24%, var(--background));
    font-size: 0.875rem;
    font-weight: var(--weight-semibold);
    white-space: nowrap;
    cursor: pointer;
  }
  button:hover {
    background: color-mix(in oklab, var(--hue) 34%, var(--background));
  }
  button > :global(svg:first-child) {
    color: color-mix(in oklab, var(--hue) 75%, var(--foreground));
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
</style>
