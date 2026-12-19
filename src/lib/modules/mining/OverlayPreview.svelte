<script lang="ts">
  // The Overlay page's preview of the mining layer (board OverlayPage): an
  // example frame of the game (the Golem's 13,481 t copper rock; the chat
  // and the ship's name blurred) with the plates the player's settings
  // draw, at their spots. The whole screen, or a close-up of the plates.
  import type { OverlayMiningSettings } from "$lib/bindings";
  import LivePlate from "./LivePlate.svelte";
  import Plate from "./Plate.svelte";
  import { EXAMPLE, EXAMPLE_OVER, EXAMPLE_ROWS, REF, SPOTS } from "./plates";
  import RockPlate from "./RockPlate.svelte";

  let {
    settings,
    on,
    zoom,
  }: { settings: OverlayMiningSettings; on: boolean; zoom: "whole" | "close" } = $props();

  /** The close-up: the plates and the HUD they sit by. */
  const CLOSE = { x: 1440, y: 380, w: 1120, h: 780 };

  let width = $state(880);
  const view = $derived(zoom === "whole" ? { x: 0, y: 0, w: REF.w, h: REF.h } : CLOSE);
  const k = $derived(width / view.w);
  const at = (x: number) => (x - view.x) * k;
  const top = (y: number) => (y - view.y) * k;

  const facts = $derived(new Set(settings.rock_facts));
  const rock = $derived(EXAMPLE.rock(facts));
  const live = $derived({
    todo: EXAMPLE.todo,
    charge: EXAMPLE.charge,
    rows: EXAMPLE_ROWS,
    over: EXAMPLE_OVER,
    lost: false,
    show: {
      charge: settings.live_facts.includes("charge"),
      bar: settings.live_facts.includes("bar"),
      next: settings.live_facts.includes("next"),
    },
  });
  const nothing = $derived(!on || (!settings.rock && !settings.live));
</script>

<div class="game" bind:clientWidth={width} style:height="{view.h * k}px" style:--s={k}>
  <img
    src="/overlay/mining-example.jpg"
    alt="Star Citizen's mining HUD: a Golem on a 13,481 t copper rock"
    style:left="{-view.x * k}px"
    style:top="{-view.y * k}px"
    style:width="{REF.w * k}px"
    style:height="{REF.h * k}px"
  />
  {#if on && settings.rock}
    <Plate kind="rock" left={at(SPOTS.rock.x)} top={top(SPOTS.rock.y)} width={SPOTS.rock.w * k}>
      <RockPlate status={EXAMPLE.status} {rock} charge={EXAMPLE.charge} />
    </Plate>
  {/if}
  {#if on && settings.live}
    <Plate kind="live" left={at(SPOTS.live.x)} top={top(SPOTS.live.y)} width={SPOTS.live.w * k}>
      <LivePlate data={live} />
    </Plate>
  {/if}
  {#if nothing}<span class="off">Nothing over the game</span>{/if}
</div>

<style>
  .game {
    position: relative;
    width: 100%;
    overflow: hidden;
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
    background: var(--bg-sunk);
  }
  img {
    position: absolute;
    display: block;
    max-width: none;
  }
  .off {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    padding: 8px 12px;
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--bg) 84%, transparent);
    font-family: var(--font-mono);
    font-size: var(--text-small);
    color: var(--text-dim);
  }
</style>
