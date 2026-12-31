<script lang="ts">
  // What the lasers do to the rock together: their power, and what they change
  // about its resistance, its waves and the green part of the bar.
  import type { LoadoutView, YourSetupView } from "$lib/bindings";
  import Facts, { type Fact } from "./Facts.svelte";
  import { int, signedPct } from "./format";
  import { TIPS } from "./words";

  let { yours, loadout }: { yours: YourSetupView; loadout: LoadoutView } = $props();

  // Instability is the lasers' modifiers times the wave's split: owners over
  // the product of lasers per owner (three heads on one ship: a third). Tools
  // that stack only the modifiers show the first part, so the figure says both.
  const split = $derived.by(() => {
    const per = new Map<number, number>();
    for (const l of loadout.lasers) if (!l.off) per.set(l.owner, (per.get(l.owner) ?? 0) + 1);
    return per.size ? per.size / [...per.values()].reduce((a, n) => a * n, 1) : 1;
  });
  const e = $derived(yours.effect);
  const change = (v: number) => (Math.round(v * 100) === 0 ? "0%" : signedPct(v));
  const good = (on: boolean): Fact["tone"] => (on ? "good" : undefined);
  const facts = $derived<Fact[]>([
    { label: "Power", value: int(e.power), tip: TIPS.power },
    { label: "Resistance", value: change(e.resistance), tip: TIPS.resistance, tone: good(e.resistance < -0.005) },
    {
      label: "Instability",
      value: change(e.instability),
      tip:
        split !== 1
          ? `${TIPS.instability} The lasers' modifiers alone make ${change((1 + e.instability) / split - 1)}; the heads share the wave.`
          : TIPS.instability,
      tone: good(e.instability < -0.005),
    },
    { label: "Window", value: change(e.window), tip: TIPS.window, tone: good(e.window > 0.005) },
  ]);
</script>

<Facts {facts} cols={2} />
