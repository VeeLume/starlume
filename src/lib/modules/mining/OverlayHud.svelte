<script lang="ts">
  // The mining layer over the game (decision 01a21715, board
  // Overlay2Panels): two plates at fixed spots on the screen, never moving
  // with the HUD (the laser shakes it: following it was jumpy, 2026-11-25).
  // The rock plate right of the game's SCAN RESULTS: what the layer waits
  // for, the rock, its verdict and figures, the steps. The live plate under
  // the game's LASER readout, where the eye is while breaking: what to do
  // now, the charge it reads, the steps as a thin bar, what changes next.
  //
  // Spots and sizes are the board's, in px of a 2560x1440 screen, scaled by
  // the screen's height and centred as the game's HUD is (overlay.rs keeps
  // the same area clear of other windows: LAYER_AREA_REF).
  import type {
    OverlayMiningArc,
    OverlayMiningLive,
    OverlayMiningPhase,
    OverlayMiningView,
  } from "$lib/bindings";
  import { difficulty, int, oreName, secs, steps as stepsOf, TONE_HUE } from "./format";
  import { type Instruction, instruction, nextChange, overchargeAt, stepRows } from "./overlayHud";

  let {
    phase,
    view,
    arc,
    live,
  }: {
    phase: OverlayMiningPhase;
    view: OverlayMiningView | null;
    arc: OverlayMiningArc | null;
    live: OverlayMiningLive | null;
  } = $props();

  /** The board's spots (left, top, width) at 2560x1440. */
  const ROCK = { x: 2160, y: 470, w: 340 };
  const LIVE = { x: 1712, y: 990, w: 196 };
  const REF_W = 2560;
  const REF_H = 1440;

  let width = $state(REF_W);
  let height = $state(REF_H);
  const s = $derived(height / REF_H);
  const left = (x: number) => width / 2 + (x - REF_W / 2) * s;

  const shown = $derived(phase.kind === "shown" ? view : null);
  const report = $derived(shown?.report ?? null);
  const yours = $derived(report?.yours ?? null);
  const guide = $derived(yours?.guide ?? null);
  const verdict = $derived(yours ? difficulty(yours.eval, guide) : { word: "No laser", tone: "faint" as const });
  const breaks = $derived(!!guide && guide.balance !== null && !!yours?.eval.difficulty);

  const steps = $derived(guide ? stepsOf(guide) : []);
  const rows = $derived(guide ? stepRows(steps, guide) : []);
  const over = $derived(overchargeAt(steps));

  /** "COPPER (ORE)" as the app writes ores: "Copper". */
  const ore = $derived.by(() => {
    const n = oreName(shown?.reading.rockName ?? "");
    return n ? n.toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase()) : "Unknown rock";
  });
  const time = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

  const lost = $derived(!arc || !live);
  const nowTodo = $derived(live && guide ? instruction(steps, guide, live.charge, live.throttle) : null);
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
  const charge = $derived(live?.charge ?? null);
  const next = $derived(charge === null ? null : nextChange(rows, over, charge));
  const pct = (v: number) => Math.round(v * 100);
  const row = (r: { from: number; to: number }) => `${pct(r.from)} – ${pct(r.to)}`;
  const nowRow = $derived(charge === null ? -1 : rows.findIndex((r) => charge < r.to));
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

<div class="hud" style:--s={s}>
  <section class="plate rock" style:left="{left(ROCK.x)}px" style:top="{ROCK.y * s}px" style:width="{ROCK.w * s}px">
    <div class="status">
      {#if phase.kind === "look"}
        <span class="dot wait" aria-hidden="true"></span>Scan the rock
      {:else if phase.kind === "reading"}
        <span class="dot wait" aria-hidden="true"></span>Reading{#if phase.agreed > 0}<em>1 of 2</em>{/if}
      {:else if phase.kind === "unreadable"}
        <span class="dot warn" aria-hidden="true"></span>Can't read the scan
      {:else}
        <span class="dot" aria-hidden="true"></span>Checked<em>{time(phase.at)}</em>
      {/if}
    </div>
    {#if shown}
      <div class="name">
        <b>{ore}</b>
        <span>{int(shown.reading.mass ?? 0)} t</span>
        <span class="chip" style:--hue={TONE_HUE[verdict.tone]}>{verdict.word}</span>
      </div>
      {#if report && yours}
        {@const e = yours.eval}
        {@const d = e.difficulty}
        <div class="tiles">
          {#if d && breaks}
            <div class="tile"><b>{Math.round(d.controlled * 100)}</b><span>of 100 crack</span></div>
            <div class="tile"><b>{secs(d.medianTimeS)}</b><span>time</span></div>
            <div class="tile"><b>{report.rock.scu.toFixed(1)}</b><span>SCU</span></div>
          {:else}
            <div class="tile"><b>{int(Math.max(0, e.need - e.power))}</b><span>power short</span></div>
          {/if}
          <div class="tile"><b>{int(e.margin * report.rock.mass)} t</b><span>heaviest you break</span></div>
        </div>
        {#if rows.length}
          <div class="steps">
            <div class="step head"><span></span><span>charge</span><span>laser</span></div>
            {#each rows as r, i (r.from)}
              <div class="step t-{r.tone}" class:now={i === nowRow}>
                <i></i><small>{row(r)}</small><span>{r.value}{#if r.word}&nbsp;{r.word}{/if}</span>
              </div>
            {/each}
          </div>
        {/if}
      {:else if shown.error}
        <p class="why">{shown.error}</p>
      {/if}
    {/if}
  </section>

  {#if shown && breaks && todo}
    <section
      class="plate live"
      class:lost
      style:left="{left(LIVE.x)}px"
      style:top="{LIVE.y * s}px"
      style:width="{LIVE.w * s}px"
    >
      <div class="now">
        <span class="do h-{todo.hue}">
          {#if todo.dir === "up"}<svg viewBox="0 0 18 14" aria-hidden="true"><path d="M9 0 18 14H0z" /></svg>{/if}
          {todo.value}
          {#if todo.dir === "down"}<svg viewBox="0 0 18 14" aria-hidden="true"><path d="M9 14 0 0h18z" /></svg>{/if}
          {#if todo.word}<small>{todo.word}</small>{/if}
        </span>
        <span class="charge"><b>{charge === null ? "–" : pct(charge)}</b><span>charge</span></span>
      </div>
      {#if !lost}
        <div class="bar">
          {#each rows as r (r.from)}
            <i class="t-{r.tone}" style:left="{r.from * 100}%" style:width="{(r.to - r.from) * 100}%"></i>
          {/each}
          {#if over < 1}<i class="t-bad" style:left="{over * 100}%" style:width="{(1 - over) * 100}%"></i>{/if}
          {#if charge !== null}<span class="ptr" style:left="{charge * 100}%"></span>{/if}
        </div>
      {/if}
      <div class="next">
        {#if lost}
          charge not read
        {:else if next && "overcharge" in next}
          overcharge at charge <b>{pct(next.overcharge)}</b>
        {:else if next}
          next <b>{next.value}</b> at charge <b>{pct(next.at)}</b>
        {/if}
      </div>
    </section>
  {/if}
</div>

<style>
  /* --s: CSS px per px of the board's 2560x1440 screen. */
  .hud {
    position: fixed;
    inset: 0;
    pointer-events: none;
  }
  .plate {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    background: color-mix(in srgb, var(--bg) 84%, transparent);
    border: 1px solid color-mix(in srgb, var(--text) 16%, transparent);
    border-radius: calc(var(--s) * 9px);
    color: var(--text);
    font-family: var(--font-body);
  }
  .rock {
    padding: calc(var(--s) * 14px) calc(var(--s) * 16px);
    gap: calc(var(--s) * 12px);
  }
  .status {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 8px);
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 14px);
    color: var(--text-dim);
  }
  .status em {
    font-style: normal;
    margin-left: auto;
  }
  .dot {
    width: calc(var(--s) * 8px);
    height: calc(var(--s) * 8px);
    border-radius: 50%;
    background: var(--good);
    box-shadow: 0 0 calc(var(--s) * 6px) var(--good);
  }
  .dot.wait {
    background: var(--text-dim);
    box-shadow: none;
  }
  .dot.warn {
    background: var(--warn);
    box-shadow: 0 0 calc(var(--s) * 6px) var(--warn);
  }
  .name {
    display: flex;
    align-items: baseline;
    gap: calc(var(--s) * 10px);
  }
  .name b {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 24px);
    color: var(--text-strong);
  }
  .name span {
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 16px);
    color: var(--text-dim);
  }
  .name .chip {
    margin-left: auto;
    font-size: calc(var(--s) * 14px);
    font-weight: 500;
    padding: calc(var(--s) * 3px) calc(var(--s) * 10px);
    border-radius: 999px;
    color: var(--hue);
    background: color-mix(in srgb, var(--hue) 16%, transparent);
    white-space: nowrap;
  }
  .tiles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: calc(var(--s) * 8px);
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: calc(var(--s) * 2px);
    padding: calc(var(--s) * 6px) calc(var(--s) * 10px);
    border-radius: calc(var(--s) * 7px);
    background: color-mix(in srgb, var(--bg-sunk) 80%, transparent);
  }
  .tile b {
    font-family: var(--font-mono);
    font-weight: 500;
    font-size: calc(var(--s) * 19px);
    color: var(--text-strong);
  }
  .tile span {
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  .steps {
    display: flex;
    flex-direction: column;
    gap: calc(var(--s) * 4px);
  }
  .step {
    display: grid;
    grid-template-columns: calc(var(--s) * 12px) calc(var(--s) * 84px) 1fr;
    align-items: center;
    gap: calc(var(--s) * 8px);
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 15px);
    border-radius: calc(var(--s) * 4px);
  }
  .step.head {
    font-size: calc(var(--s) * 12px);
    color: var(--text-dim);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .step i {
    width: calc(var(--s) * 12px);
    height: calc(var(--s) * 12px);
    border-radius: calc(var(--s) * 3px);
  }
  .step small {
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  .step.now {
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .step.t-good span {
    color: var(--good);
  }
  .why {
    margin: 0;
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  /* the steps' tones, as the Calculator's charge bar draws them */
  .t-climb {
    --tone: color-mix(in srgb, var(--text) 22%, transparent);
  }
  .t-good {
    --tone: color-mix(in srgb, var(--good) 75%, transparent);
  }
  .t-warn1 {
    --tone: color-mix(in srgb, var(--bad) 40%, transparent);
  }
  .t-warn2 {
    --tone: color-mix(in srgb, var(--bad) 70%, transparent);
  }
  .t-bad {
    --tone: color-mix(in srgb, var(--bad) 90%, transparent);
  }
  .step i,
  .bar i {
    background: var(--tone);
  }

  .live {
    padding: calc(var(--s) * 10px) calc(var(--s) * 12px);
    gap: calc(var(--s) * 6px);
  }
  .live.lost {
    opacity: 0.55;
  }
  .now {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 10px);
  }
  .do {
    display: flex;
    align-items: center;
    gap: calc(var(--s) * 8px);
    font-family: var(--font-display);
    font-weight: 700;
    font-size: calc(var(--s) * 34px);
    line-height: 1;
    color: var(--h);
  }
  .do small {
    font-size: calc(var(--s) * 16px);
  }
  .do svg {
    width: calc(var(--s) * 18px);
    height: calc(var(--s) * 14px);
    fill: currentColor;
  }
  .h-up {
    --h: color-mix(in srgb, var(--text-strong) 90%, var(--warn) 10%);
  }
  .h-good {
    --h: var(--good);
  }
  .h-warn {
    --h: color-mix(in srgb, var(--bad) 60%, var(--hue-apricot));
  }
  .charge {
    margin-left: auto;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-family: var(--font-mono);
    line-height: 1.1;
  }
  .charge b {
    font-size: calc(var(--s) * 18px);
    font-weight: 500;
    color: var(--text-strong);
  }
  .charge span {
    font-size: calc(var(--s) * 11px);
    color: var(--text-dim);
  }
  .bar {
    position: relative;
    height: calc(var(--s) * 8px);
    margin-top: calc(var(--s) * 3px);
  }
  .bar i {
    position: absolute;
    top: 0;
    height: 100%;
    box-shadow: inset calc(var(--s) * -1px) 0 0 color-mix(in srgb, var(--bg) 84%, transparent);
  }
  .bar .ptr {
    position: absolute;
    top: calc(var(--s) * -3px);
    width: calc(var(--s) * 2px);
    height: calc(var(--s) * 14px);
    background: var(--text-strong);
    box-shadow: 0 0 calc(var(--s) * 4px) var(--text-strong);
  }
  .next {
    font-family: var(--font-mono);
    font-size: calc(var(--s) * 13px);
    color: var(--text-dim);
  }
  .next b {
    font-weight: 500;
    color: var(--text);
  }
</style>
