<script lang="ts">
  // The frame of Contracts' two pages, which the sidebar lists. Contracts
  // shows only its own concern: next steps and plan content belong to Plans,
  // which links here.
  import type { Snippet } from "svelte";
  import { page } from "$app/state";
  import PageBar from "$lib/components/PageBar.svelte";
  import { keepSearch } from "$lib/keepSearch";

  let { children }: { children: Snippet } = $props();
  keepSearch();
</script>

<div class="contracts">
  <PageBar title={page.url.pathname === "/contracts" ? "Contracts" : "Standing"} />
  {@render children()}
</div>

<style>
  .contracts {
    display: flex;
    flex-direction: column;
    --page-gap: 12px;
    gap: var(--page-gap);
    height: 100%;
    min-height: 0;
  }
</style>
