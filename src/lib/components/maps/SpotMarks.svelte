<script lang="ts">
  // The marks of a place in 3D: where one lands and the ways in, as buttons
  // over the picture.
  import { named, type OutsideMark } from "$lib/maps/outside/model";
  import { LAYER } from "$lib/maps/star/layers";
  import type { Vec } from "$lib/maps/star/vec";
  import SpotMark from "./SpotMark.svelte";

  let {
    marks,
    seen,
    sel,
    over,
    room,
    shows = 1,
    at,
    onpick,
  }: {
    marks: OutsideMark[];
    /** Whether each is in sight, not behind the place. */
    seen: boolean[];
    /** The picked row of the panel, and the one pointed at. */
    sel: string;
    over: string;
    /** The free part of the picture, px. */
    room: [number, number];
    /** How far they have faded in. */
    shows?: number;
    /** Where a point of the place is in the picture, px; `null`: nowhere. */
    at: (p: Vec) => { x: number; y: number } | null;
    onpick: (m: OutsideMark) => void;
  } = $props();

  let hovered = $state("");
  const placed = $derived.by(() => {
    const out = marks.flatMap((m, i) => {
      const p = at(m.at);
      if (!p || p.x < 4 || p.y < 4 || p.x > room[0] || p.y > room[1] - 4) return [];
      const on = m.row === sel || m.row === over || m.id === hovered;
      return [{ m, ...p, on, hidden: seen[i] === false && !on && !m.site }];
    });
    const names = named(out.filter((p) => p.m.site || p.m.id === hovered).map((p) => ({ id: p.m.id, x: p.x, y: p.y, w: p.m.name.length * 7, rank: p.m.id === hovered ? 0 : 1 })));
    return out.map((p) => ({ ...p, named: names.has(p.m.id) }));
  });
  const dim = $derived(!!(over || sel) && marks.some((m) => m.row === (over || sel)));
</script>

<div class="spots" style="opacity: {shows}">
  {#each placed as p (p.m.id)}
    <button
      type="button"
      class="spot"
      class:way={p.m.site}
      class:hidden={p.hidden}
      class:dim={dim && !p.on}
      class:on={p.on}
      data-id={p.m.id}
      style="left: {p.x.toFixed(1)}px; top: {p.y.toFixed(1)}px"
      aria-label={p.m.name}
      onclick={() => onpick(p.m)}
      onpointerenter={() => (hovered = p.m.id)}
      onpointerleave={() => (hovered = "")}
    >
      {#if p.m.site}<svg viewBox="0 0 24 24" aria-hidden="true"><path d={LAYER.floors.icon} /></svg>{:else}<SpotMark kind={p.m.kind} short={p.m.short} />{/if}
      {#if p.named}<span class="name">{p.m.name}</span>{/if}
    </button>
  {/each}
</div>

<style>
  /* No box of its own: only its marks take the pointer. */
  .spots {
    position: absolute;
    left: 0;
    top: 0;
    z-index: 5;
  }
  .spot {
    all: unset;
    position: absolute;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    margin: -13px 0 0 -13px;
    cursor: pointer;
    transition: opacity 0.12s;
  }
  .spot:hover,
  .spot.on {
    z-index: 3;
  }
  .spot.dim {
    opacity: 0.45;
  }
  /* Behind the place: it is there, but not to fly to from this side. */
  .spot.hidden {
    opacity: 0.18;
  }
  .spot:hover {
    opacity: 1;
  }
  .spot:focus-visible {
    outline: 2px solid var(--primary);
    border-radius: var(--radius);
  }
  .spot.on > :global(.mark) {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .way {
    z-index: 2;
    border-radius: 999px;
    background: var(--primary);
    color: var(--on-accent);
    box-shadow: 0 0 0 1px var(--bg-sunk);
  }
  svg {
    width: 15px;
    height: 15px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .name {
    position: absolute;
    left: calc(100% + 5px);
    width: max-content;
    font-size: 0.8rem;
    line-height: 18px;
    color: var(--text-strong);
    text-shadow:
      0 0 3px var(--bg-sunk),
      0 0 3px var(--bg-sunk),
      0 1px 2px var(--bg-sunk);
    pointer-events: none;
  }
</style>
