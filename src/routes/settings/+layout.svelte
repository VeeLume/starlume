<script lang="ts">
  // The settings section on the kit scaffold — the kit owns the three-state
  // responsive list-detail layout; this file owns only the category data.
  import { Settings } from "@veelume/ui";
  import { settingsCategories } from "$lib/settingsNav";

  let { children } = $props();
</script>

<!-- The kit's bars, right under the window's title bar like every page's. -->
<div class="edge">
  <Settings.Root categories={settingsCategories}>
    {@render children()}
  </Settings.Root>
</div>

<style>
  .edge {
    height: calc(100% + var(--content-top));
    margin-top: calc(-1 * var(--content-top));
  }
</style>
