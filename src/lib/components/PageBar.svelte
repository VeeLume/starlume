<script lang="ts">
  // The one row at the top of a page, level with the app's name in the sidebar
  // (both are as high as the kit's bar): the page's views, its search, and at
  // the end what holds for all of it. The sidebar names the page, so the title
  // is there for screen readers only, and a page with nothing to put here has
  // no row at all. Its look is `.page-bar` in app.css.
  import type { Snippet } from "svelte";
  import { barLead } from "$lib/state/pageBar.svelte";

  let {
    title,
    start,
    lead,
    children,
  }: {
    title: string;
    /** The page's views, before the search. */
    start?: Snippet;
    /** What takes the free width, the search as a rule. A page whose bar is
     *  its section's layout's uses `BarLead`. */
    lead?: Snippet;
    children?: Snippet;
  } = $props();

  const first = $derived(lead ?? barLead.current);
</script>

<h1 class="sr-only">{title}</h1>
{#if start || first || children}
  <header class="page-bar">
    {@render start?.()}
    <div class="lead" class:filled={!!first}>{@render first?.()}</div>
    {@render children?.()}
  </header>
{/if}
