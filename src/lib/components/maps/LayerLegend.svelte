<script lang="ts">
  // The star map's legend: what each mark on it means, and whether it shows.
  import { Select } from "@veelume/ui";
  import { Eye, EyeOff } from "lucide-svelte";
  import type { LayerId } from "$lib/maps/star/layers";
  import type { Service } from "$lib/bindings";
  import { service } from "$lib/maps/star/services";
  import LayerTag from "./LayerTag.svelte";
  import ServicePicker from "./ServicePicker.svelte";

  let {
    layers,
    shown,
    ores,
    ore,
    services,
    picked,
    height = $bindable(0),
    ontoggle,
    onore,
    onservices,
    since,
    onsince,
  }: {
    layers: { id: LayerId; name: string }[];
    shown: LayerId[];
    ores: { id: string; name: string }[];
    /** The one the ore layer shows. */
    ore: string;
    services: Service[];
    /** The ones the services layer shows. */
    picked: Service[];
    height?: number;
    ontoggle: (id: LayerId) => void;
    onore: (id: string) => void;
    onservices: (picked: Service[]) => void;
    /** How many days back the trail goes; 0 is the last session. */
    since: number;
    onsince: (days: number) => void;
  } = $props();
  const SINCE = [
    { value: "0", label: "Last session" },
    { value: "7", label: "7 days" },
    { value: "30", label: "30 days" },
  ];

  let picking = $state(false);
  /** Turned on with none picked, it asks which. */
  function flip(id: LayerId) {
    if (id === "service" && !picked.length) picking = true;
    else ontoggle(id);
  }
</script>

<div class="legend" data-panel role="group" aria-label="Show on the map" bind:offsetHeight={height}>
  <h3>Show</h3>
  {#each layers as l (l.id)}
    {@const on = shown.includes(l.id) && (l.id !== "service" || picked.length > 0)}
    <button type="button" class="row" role="switch" aria-checked={on} aria-label={l.name} onclick={() => flip(l.id)}>
      <span class="mark"><LayerTag layer={l.id} text={l.id === "trip" ? "1" : ""} icon={l.id !== "trip"} paths={l.id === "service" && picked.length === 1 ? [service(picked[0]).icon] : undefined} /></span>
      <span class="name">{l.name}</span>
      {#if on}<Eye size={15} />{:else}<EyeOff size={15} />{/if}
    </button>
    {#if l.id === "service"}
      <div class="which">
        <ServicePicker {services} {picked} bind:open={picking} onpick={onservices} />
      </div>
    {:else if l.id === "ore"}
      <div class="which"><Select label="Which ore" options={ores.map((o) => ({ value: o.id, label: o.name }))} value={ore} onchange={onore} /></div>
    {:else if l.id === "trail"}
      <div class="which"><Select label="How far back" options={SINCE} value={String(since)} onchange={(v) => onsince(Number(v))} /></div>
    {/if}
  {/each}
</div>

<style>
  .legend {
    position: absolute;
    left: 12px;
    top: 12px;
    z-index: 7;
    display: flex;
    flex-direction: column;
    width: 172px;
    max-height: calc(100% - 76px);
    box-sizing: border-box;
    padding: 7px 5px 5px;
    overflow-y: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-raised);
    cursor: auto;
  }
  h3 {
    margin: 0 8px 3px;
    font-family: var(--font-body);
    font-size: 0.75rem;
    font-weight: normal;
    letter-spacing: 0;
    text-transform: none;
    color: var(--text-dim);
  }
  .row {
    all: unset;
    box-sizing: border-box;
    display: flex;
    flex: none;
    align-items: center;
    gap: 9px;
    height: 30px;
    padding: 0 8px;
    border-radius: var(--radius);
    font-size: 0.84rem;
    color: var(--text);
    cursor: pointer;
  }
  .row:hover {
    background: color-mix(in srgb, var(--text) 5%, transparent);
  }
  .row:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  .mark {
    display: flex;
    justify-content: center;
    width: 20px;
  }
  .name {
    flex: 1;
  }
  .row[aria-checked="false"] {
    color: var(--text-dim);
  }
  .row[aria-checked="false"] .mark {
    filter: grayscale(1);
    opacity: 0.55;
  }
  .row > :global(svg) {
    color: var(--text-dim);
  }
  .row[aria-checked="false"] > :global(svg) {
    color: var(--text-faint);
  }
  .which {
    flex: none;
    display: grid;
    margin: 3px;
  }
  .which :global([aria-haspopup="listbox"]) {
    flex: 1;
  }
</style>
