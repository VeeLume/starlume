<script lang="ts">
  // The mining layer over the game (decision 01a21715, boards Overlay2Panels
  // and OverlayPage): two plates at fixed spots on the screen, never moving
  // with the HUD (the laser shakes it: following it was jumpy, 2026-11-25).
  // The rock plate right of the game's SCAN RESULTS, the live plate under
  // its LASER readout; each on or off, with the facts the player picked on
  // the Overlay page (AppSettings.overlay_mining). The parts are plates.ts;
  // the page's preview draws the same ones.
  import type {
    OverlayMiningArc,
    OverlayMiningLive,
    OverlayMiningPhase,
    OverlayMiningSettings,
    OverlayMiningView,
  } from "$lib/bindings";
  import LivePlate from "./LivePlate.svelte";
  import { type Instruction, instruction } from "./overlayHud";
  import Plate from "./Plate.svelte";
  import { type LivePlateData, liveParts, REF, rockFacts, SPOTS, statusOf } from "./plates";
  import RockPlate from "./RockPlate.svelte";
  import { steps as stepsOf } from "./format";

  let {
    phase,
    view,
    arc,
    live,
    settings,
  }: {
    phase: OverlayMiningPhase;
    view: OverlayMiningView | null;
    arc: OverlayMiningArc | null;
    live: OverlayMiningLive | null;
    settings: OverlayMiningSettings;
  } = $props();

  let width = $state(REF.w);
  let height = $state(REF.h);
  const s = $derived(height / REF.h);
  const left = (x: number) => width / 2 + (x - REF.w / 2) * s;

  const shown = $derived(phase.kind === "shown" ? view : null);
  const facts = $derived(new Set(settings.rock_facts));
  // Extraction mode: the arc is the cargo gauge, nothing is being cracked.
  const extraction = $derived(live?.extraction ?? false);
  const rock = $derived(shown ? rockFacts(shown, facts, extraction) : null);
  const parts = $derived(shown && !extraction ? liveParts(shown) : null);
  const guide = $derived(shown?.report?.yours?.guide ?? null);

  const lost = $derived(!arc || !live);
  const nowTodo = $derived(live && guide ? instruction(stepsOf(guide), guide, live.charge, live.throttle) : null);
  // The arc lost (glare): the last instruction stays, dimmed.
  let lastTodo = $state<Instruction | null>(null);
  $effect(() => {
    if (nowTodo) lastTodo = nowTodo;
  });
  $effect(() => {
    // a new rock starts without one
    void shown;
    lastTodo = null;
  });
  const todo = $derived(nowTodo ?? lastTodo);
  const liveData = $derived<LivePlateData | null>(
    parts && todo
      ? {
          todo,
          charge: live?.charge ?? null,
          rows: parts.rows,
          over: parts.over,
          lost,
          show: {
            charge: settings.live_facts.includes("charge"),
            bar: settings.live_facts.includes("bar"),
            next: settings.live_facts.includes("next"),
          },
        }
      : null,
  );
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

<div class="hud" style:--s={s}>
  {#if settings.rock}
    <Plate kind="rock" left={left(SPOTS.rock.x)} top={SPOTS.rock.y * s} width={SPOTS.rock.w * s}>
      <RockPlate status={statusOf(phase)} {rock} charge={extraction ? null : (live?.charge ?? null)} />
    </Plate>
  {/if}
  {#if settings.live && liveData}
    <Plate kind="live" dim={lost} left={left(SPOTS.live.x)} top={SPOTS.live.y * s} width={SPOTS.live.w * s}>
      <LivePlate data={liveData} />
    </Plate>
  {/if}
</div>

<style>
  .hud {
    position: fixed;
    inset: 0;
    pointer-events: none;
  }
</style>
