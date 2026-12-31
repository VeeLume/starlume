<script lang="ts">
  // Draws its content first in the page's bar, for a page whose bar stands in
  // its section's layout: `<BarLead>the search</BarLead>`.
  import type { Snippet } from "svelte";
  import { giveLead } from "$lib/state/pageBar.svelte";

  let { children }: { children: Snippet } = $props();

  $effect.pre(() => giveLead(children));
</script>
