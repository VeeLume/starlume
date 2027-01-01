<script lang="ts">
  // The calculator's row on top: which rock (this session's, to go back to, and
  // the ones the overlay read over the game),
  // whether its figures are with the beam on or without, and the ways to get
  // another one. Read scan takes the game window as it is; its menu has the
  // rest. The one filled button of the page.
  import { goto } from "$app/navigation";
  import { open as pickFile } from "@tauri-apps/plugin-dialog";
  import { Button, Popup, Select } from "@veelume/ui";
  import Chevron from "$lib/components/Chevron.svelte";
  import type { MiningCatalogView } from "$lib/bindings";
  import { dataStore } from "$lib/state/data.svelte";
  import { captureScan, miningStore, parseNumber, pickRock, readScreenshot, type RockRow, type RockSource, useOverlayRock } from "$lib/state/mining.svelte";
  import { followOverlayReads, overlayTabStore } from "$lib/state/overlay.svelte";
  import Choice from "$lib/components/Choice.svelte";
  import { int, namesOf, rockName } from "./format";
  import { titleOre } from "./plates";

  let {
    catalog,
    beam,
    onbeam,
    onedit,
  }: {
    catalog: MiningCatalogView;
    beam: "on" | "off";
    onbeam: (beam: "on" | "off") => void;
    onedit: () => void;
  } = $props();

  const names = $derived(namesOf(catalog));
  const option = (id: number, mass: string, rows: RockRow[], source: RockSource | null) => {
    const list = rows.flatMap((r) => (r.element ? [{ name: names.get(r.element) ?? "Unknown", percent: parseNumber(r.percent) ?? 0 }] : []));
    const t = parseNumber(mass, true);
    return { value: String(id), label: `${rockName(list, source?.rockType)}${t ? `, ${int(t)} t` : ""}`, detail: source?.place.split(",")[0] ?? "" };
  };
  const has = $derived(miningStore.rock.rows.some((r) => r.element) || !!miningStore.rock.mass.trim());
  $effect(() => {
    const reads = followOverlayReads();
    return () => void reads.then((stop) => stop());
  });
  const here = $derived([miningStore.source, ...miningStore.recent.map((r) => r.source)].map((s) => s?.overlay));
  /** The overlay's, but for those that came onto the calculator already. */
  const over = $derived((overlayTabStore.status?.rocks ?? []).filter((r) => !here.includes(r.at)));
  const rocks = $derived([
    ...(has ? [option(miningStore.rockId, miningStore.rock.mass, miningStore.rock.rows, miningStore.source)] : []),
    ...miningStore.recent.filter((r) => r.id !== miningStore.rockId).map((r) => option(r.id, r.mass, r.rows, r.source)),
    ...over.map(({ at, view: { reading: r } }) => ({
      value: `o:${at}`,
      label: `${titleOre(r.rockName ?? "") || "Unknown rock"}${r.mass === null ? "" : `, ${int(r.mass)} t`}`,
      detail: new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }),
      group: "Read over the game",
    })),
  ]);
  function pick(id: string) {
    const rock = over.find((r) => `o:${r.at}` === id);
    if (rock) useOverlayRock(rock);
    else pickRock(Number(id));
  }

  const busy = $derived(miningStore.capturing !== null);
  let menu = $state(false);

  function read() {
    const c = dataStore.channel;
    if (c) void captureScan(c, "rock");
  }
  async function fromFile() {
    menu = false;
    const c = dataStore.channel;
    const path = await pickFile({ multiple: false, filters: [{ name: "Screenshots", extensions: ["png", "jpg", "jpeg"] }] });
    if (c && typeof path === "string") void readScreenshot(c, "rock", path);
  }
</script>

<div class="bar">
  <div class="rock">
    <Select label="Rock" options={rocks} value={has ? String(miningStore.rockId) : ""} placeholder="No rock yet" disabled={!rocks.length} onchange={pick} />
  </div>
  <Choice
    label="The rock's figures"
    options={[
      { value: "on", label: "Laser on rock" },
      { value: "off", label: "Bare rock" },
    ]}
    value={beam}
    onchange={(v) => onbeam(v as "on" | "off")}
  />
  <span class="grow"></span>
  <Button variant="secondary" onclick={onedit}>{has ? "Edit the rock" : "Type it in"}</Button>
  <span class="read">
    <Button class="rounded-r-none" disabled={busy} onclick={read} title="Reads the SCAN RESULTS panel in the game window">{busy ? "Reading…" : "Read scan"}</Button>
    <Button size="icon" class="more rounded-l-none" title="More ways to get a rock" onclick={() => (menu = !menu)}><Chevron open={menu} /></Button>
    <Popup open={menu} align="end" onclose={() => (menu = false)} label="More ways to get a rock" class="read-menu">
      <button type="button" onclick={() => void fromFile()}>From a screenshot<small>A PNG or JPG with the scan panel</small></button>
      <button type="button" onclick={() => ((menu = false), void goto("/mining/rocks"))}>Roll a rock<small>In the Rock finder</small></button>
    </Popup>
  </span>
</div>

<style>
  .bar {
    flex: 1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    min-width: 0;
  }
  .rock {
    width: 340px;
    max-width: 100%;
  }
  .rock > :global(*) {
    width: 100%;
  }
  .grow {
    flex: 1;
  }
  .read {
    position: relative;
    display: inline-flex;
  }
  .read > :global(.more) {
    border-left: 1px solid color-mix(in srgb, var(--text-on-accent) 30%, transparent);
  }
  .read :global(.read-menu) {
    width: 240px;
    padding: 4px;
  }
  .read :global(.read-menu button) {
    all: unset;
    box-sizing: border-box;
    display: block;
    width: 100%;
    padding: 7px 10px;
    border-radius: var(--radius);
    font-size: 0.875rem;
    cursor: pointer;
  }
  .read :global(.read-menu button:hover),
  .read :global(.read-menu button:focus-visible) {
    background: var(--secondary);
  }
  .read :global(.read-menu small) {
    display: block;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
