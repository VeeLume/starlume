<script lang="ts">
  // The frame of Contracts' two pages, which the sidebar lists. Contracts
  // shows only its own concern: next steps and plan content belong to Plans,
  // which links here.
  import type { Snippet } from "svelte";
  import { page } from "$app/state";
  import SubPageHead from "$lib/components/SubPageHead.svelte";
  import { keepSearch } from "$lib/keepSearch";

  let { children }: { children: Snippet } = $props();
  keepSearch();
</script>

<div class="contracts">
  <SubPageHead title={page.url.pathname === "/contracts" ? "Contracts" : "Standing"} />
  {@render children()}
</div>

<style>
  .contracts {
    display: flex;
    flex-direction: column;
    gap: 16px;
    height: 100%;
    min-height: 0;
  }
</style>
