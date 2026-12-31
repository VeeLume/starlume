<script lang="ts">
  // A pill whose words are worked out on the spot ("LIVE", "3 off saved"), on
  // the kit's StatusBadge. A tone is a status or one of the category hues
  // (app.css): `hue-live`, `hue-thread`. With `dot` it says how something stands
  // now ("Game data ready"), without what kind it is ("Reply").
  import { StatusBadge, type Tone } from "@veelume/ui";

  let {
    label,
    tone = "neutral",
    tip,
    dot = false,
    class: klass = "",
  }: { label: string; tone?: Tone; tip?: string; dot?: boolean; class?: string } = $props();
  const map = $derived({ [label]: { label: () => label, tone, dot } });
</script>

<span class="inline-flex shrink-0 {klass}" data-tip={tip}><StatusBadge status={label} {map} /></span>
