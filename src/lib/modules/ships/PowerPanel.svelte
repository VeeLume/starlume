<script lang="ts">
  // The power network as the ship's power screen shows it: free pips, the
  // signatures, the cooling bar, then one column per pool and per item
  // outside a pool, in the screen's order. A pip sets its column; the icon
  // switches the column's items off and on again, as in game; a shield
  // generator's minimum is the numbered block at the bottom of its column.
  // Every change is computed Rust-side (sc-vehicles' network), never here.
  import { Button, Segmented } from "@veelume/ui";
  import { Atom, Box, ChevronsRight, Crosshair, Fan, Flame, HeartPulse, Rss, Shield, Zap } from "lucide-svelte";
  import type { ColumnView, ModeView, PowerView } from "$lib/bindings";

  let {
    power,
    aimAssist = null,
    crossSection = null,
    resist = [],
    onlevel,
    ontoggle,
    onmode,
    onreset,
  }: {
    power: PowerView;
    /** The radar's aim assist, m: [now, at full power]. */
    aimAssist?: [number, number] | null;
    /** The radar cross-section seen from the side, the front and above. */
    crossSection?: [number, number, number] | null;
    /** Shield resistance at the shields' power now, per damage type. */
    resist?: [string, number][];
    onlevel: (column: string, pips: number) => void;
    ontoggle: (paths: string[]) => void;
    onmode: (mode: ModeView) => void;
    onreset: () => void;
  } = $props();

  const ICONS: Record<string, typeof Zap> = {
    WeaponGun: Crosshair,
    FlightController: ChevronsRight,
    Shield,
    QuantumDrive: Atom,
    Radar: Rss,
    LifeSupportGenerator: HeartPulse,
    Cooler: Fan,
  };
  const LABELS: Record<string, string> = {
    WeaponGun: "Weapons",
    FlightController: "Thrusters",
    Shield: "Shields",
    QuantumDrive: "Quantum drive",
    Radar: "Radar",
    LifeSupportGenerator: "Life support",
    Cooler: "Cooler",
  };

  const free = $derived(power.supply - power.used);
  const coolPct = $derived(power.cooling === null ? null : Math.round(power.cooling * 100));
  // Cut to 0.1k, not rounded, as the ship's screen does (5,067 reads 5.0K).
  const k = (v: number) => (v >= 1000 ? `${(Math.floor(v / 100) / 10).toFixed(1)}k` : Math.round(v).toLocaleString("en-US"));

  /** `set`: the column's level reaches into it; `powered`: its parts run
   *  on it (a pip can be set and power nothing, as in game: a member's
   *  minimum that does not fit). */
  type Block = { kind: "min" | "pip" | "hollow"; size: number; set: boolean; powered: boolean; level: number };

  /** A column's blocks, bottom up: the minimum blocks (each a member's
   *  minimum, drawn as one), one per remaining pip, then the hollow slots
   *  the members ask for over what the pool holds (never filled). */
  function blocks(c: ColumnView): Block[] {
    const out: Block[] = [];
    let at = 0;
    for (const m of c.minimums) {
      at += m;
      out.push({ kind: "min", size: m, set: c.level > at - m, powered: c.powered >= at, level: at });
    }
    for (let p = at; p < c.max; p++) out.push({ kind: "pip", size: 1, set: c.level > p, powered: c.powered > p, level: p + 1 });
    for (let p = Math.max(at, c.max); p < c.slots; p++) out.push({ kind: "hollow", size: 1, set: false, powered: false, level: p + 1 });
    return out;
  }

  function label(c: ColumnView, i: number): string {
    const base = LABELS[c.itemType] ?? c.itemType;
    if (c.itemType !== "Cooler") return base;
    const n = power.columns.slice(0, i + 1).filter((x) => x.itemType === "Cooler").length;
    return `${base} ${n}`;
  }

  function pct(c: ColumnView): string {
    if (c.excluded) return "–";
    if (c.off) return "off";
    return c.max > 0 ? `${Math.round((c.level / c.max) * 100)}%` : "";
  }
</script>

<section class="mfd" aria-label="Power management">
  <header>
    <h2>Power</h2>
    <span class="free"><b class:over={free < 0}>{free}</b>of {power.supply} pips free</span>
    <Segmented
      options={[
        { value: "scm", label: "SCM" },
        { value: "nav", label: "NAV" },
      ]}
      value={power.mode}
      onchange={(v) => onmode(v as ModeView)}
    />
    <Button variant="secondary" onclick={onreset}>Power on</Button>
  </header>
  <div class="cols">
    {#each power.columns as c, i (c.id)}
      {@const name = label(c, i)}
      <div class="col">
        <span class="n">{c.level > 0 && !c.excluded ? c.level : ""}</span>
        <div class="stack">
          {#each blocks(c) as b (b.level)}
            {#if b.kind === "hollow"}
              <span class="blk hollow" class:dead={c.excluded || c.off} data-tip="{name}: the parts ask for more than the pool holds" role="img" aria-label="{name}: the parts ask for more than the pool holds"></span>
            {:else}
            <button
              type="button"
              class="blk"
              class:min={b.kind === "min"}
              class:on={b.set && !c.excluded && !c.off}
              class:idle={b.set && !b.powered && !c.excluded && !c.off}
              class:dead={c.excluded || c.off}
              style:height="{b.size * 11 + (b.size - 1) * 3}px"
              disabled={c.excluded || c.off}
              data-tip={b.set && !b.powered && !c.excluded && !c.off ? `${name}: set, but powers nothing (a part's minimum does not fit)` : undefined}
              aria-label="{name}: {b.level} pips"
              onclick={() => onlevel(c.id, b.set && c.level === b.level ? b.level - b.size : b.level)}
              >{b.kind === "min" ? b.size : ""}</button
            >
            {/if}
          {/each}
        </div>
        <button
          type="button"
          class="ico"
          class:off={c.off}
          data-tip="{c.off ? 'Switch on' : 'Switch off'} {name.toLowerCase()}"
          aria-label="{c.off ? 'Switch on' : 'Switch off'} {name}"
          onclick={() => ontoggle(c.items)}
        >
          {#if ICONS[c.itemType]}{@const Icon = ICONS[c.itemType]}<Icon size={18} />{:else}<Zap size={18} />{/if}
        </button>
        <small>{pct(c)}</small>
      </div>
    {/each}
  </div>
  <div class="sig">
    <p data-tip="IR signature"><span><Flame size={15} />IR</span><b>{k(power.ir)}</b></p>
    <p data-tip="EM signature"><span><Zap size={15} />EM</span><b>{k(power.em)}</b></p>
    <div data-tip="Coolant asked for over coolant made">
      <p><span><Fan size={15} />Cooling in use</span><b>{coolPct === null ? "–" : `${coolPct}%`}</b></p>
      <span class="tr"><i class:hot={coolPct === null || coolPct > 85} style:width="{Math.min(coolPct ?? 100, 100)}%"></i></span>
    </div>
    {#if aimAssist}
      <div data-tip="How far the radar's aim assist reaches at its power. At full power: {Math.round(aimAssist[1]).toLocaleString('en-US')} m">
        <p><span><Rss size={15} />Aim assist</span><b>{Math.round(aimAssist[0]).toLocaleString("en-US")} m</b></p>
        <span class="tr"><i style:width="{Math.min((aimAssist[0] / aimAssist[1]) * 100, 100)}%"></i></span>
      </div>
    {/if}
    {#if crossSection}
      <p class="wide" data-tip="How big the radar sees it">
        <span><Box size={15} />Cross-section</span>
        {#each [["nose", crossSection[1]], ["flank", crossSection[0]], ["top", crossSection[2]]] as const as [side, v] (side)}<em><b>{k(v)}</b>{side}</em>{/each}
      </p>
    {/if}
    {#if resist.length}
      <!-- Follows the shields' pips, set right above. -->
      <p class="wide" data-tip="What the shields cancel at their power now">
        <span><Shield size={15} />Shields cancel</span>
        {#each resist as [type, v] (type)}<em><b>{Math.round(v * 100)}%</b>{type.toLowerCase()}</em>{/each}
      </p>
    {/if}
  </div>
</section>

<style>
  .mfd {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px 14px;
    border-radius: 12px;
    background: color-mix(in oklab, var(--primary) 9%, var(--background));
    font-variant-numeric: tabular-nums;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
  }
  h2 {
    margin: 0;
    font-family: var(--font-display);
    font-size: 1.125rem;
    font-weight: 700;
    color: color-mix(in oklab, var(--primary) 62%, var(--foreground));
  }
  .free {
    margin-left: auto;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .free b {
    margin-right: 6px;
    font-size: 1.125rem;
    color: var(--foreground);
  }
  .free b.over {
    color: var(--destructive-text);
  }
  .sig {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px 28px;
    font-size: 0.875rem;
  }
  .sig p {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    margin: 0;
  }
  .sig p > span {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .sig p > span > :global(svg) {
    color: color-mix(in oklab, var(--primary) 70%, var(--foreground));
  }
  .sig .wide {
    grid-column: 1 / -1;
  }
  .wide > span {
    flex: 1;
  }
  em {
    min-width: 5.5rem;
    font-size: 0.75rem;
    font-style: normal;
    text-align: right;
    color: var(--text-dim);
  }
  em b {
    margin-right: 5px;
    font-size: 0.875rem;
    color: var(--text);
  }
  .tr {
    display: block;
    height: 5px;
    margin-top: 5px;
    border-radius: 3px;
    background: color-mix(in oklab, var(--foreground) 14%, transparent);
    overflow: hidden;
  }
  .tr i {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--primary);
  }
  .tr i.hot {
    background: var(--warning);
  }
  .cols {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    gap: 8px;
    align-items: end;
  }
  .col {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }
  .n {
    min-height: 18px;
    font-size: 0.875rem;
    font-weight: 700;
    color: var(--foreground);
  }
  .stack {
    display: flex;
    flex-direction: column-reverse;
    gap: 3px;
    width: 100%;
  }
  .blk {
    all: unset;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 3px;
    background: color-mix(in oklab, var(--primary) 20%, var(--background));
    font-size: 0.6875rem;
    font-weight: 700;
    color: var(--text-dim);
    cursor: pointer;
  }
  .blk:hover:not(:disabled) {
    background: color-mix(in oklab, var(--primary) 42%, var(--background));
  }
  .blk.on {
    background: var(--primary);
    color: var(--background);
  }
  .blk.on:hover:not(:disabled) {
    background: color-mix(in oklab, var(--primary) 84%, var(--foreground));
  }
  .blk.min.on {
    background: color-mix(in oklab, var(--primary) 76%, var(--background));
  }
  .blk.hollow {
    height: 11px;
    border: 1px dashed color-mix(in oklab, var(--foreground) 24%, transparent);
    background: transparent;
    cursor: default;
  }
  /* Set but powering nothing: lit, at the switched-off columns' strength. */
  .blk.dead,
  .blk.idle {
    opacity: 0.35;
  }
  .blk.dead {
    cursor: default;
  }
  .ico {
    all: unset;
    display: grid;
    place-items: center;
    width: 34px;
    height: 28px;
    border-radius: var(--radius);
    color: var(--text);
    cursor: pointer;
  }
  .ico:hover {
    background: color-mix(in oklab, var(--foreground) 12%, transparent);
  }
  .ico.off {
    color: var(--text-faint);
    opacity: 0.5;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .col small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
</style>
