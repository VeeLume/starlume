<script lang="ts">
  // A quality chip: the quality hue from the stock line (Q500) up, neutral
  // below. Data, not a control — so not violet (design pass).
  import Pill from "$lib/components/Pill.svelte";
  import { STOCK_QUALITY } from "../model/resources";

  let { q, prefix = "Q", title = "Quality (0–1000; 500 = stock)" }: { q: number; prefix?: string; title?: string } =
    $props();
</script>

<Pill label="{prefix} {q}" tone={q >= STOCK_QUALITY ? "hue-quality" : "neutral"} tip={title} />
