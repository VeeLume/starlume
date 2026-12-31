<script lang="ts">
  // Your ship on the rock, and the place to change it: which loadout, its heads
  // (a laser or a module opens the part picker), and what would make the rock
  // easier. A change is a try-out: the saved loadout it came from changes on
  // Save only. A head switched off (a MOLE seat nobody is in) is not a change,
  // it is today's crew.
  import { Select, Switch } from "@veelume/ui";
  import { ChevronRight } from "lucide-svelte";
  import type { EvalView, LaserInputView, LoadoutView, MiningCatalogView, MiningReportView } from "$lib/bindings";
  import { dataStore } from "$lib/state/data.svelte";
  import {
    changesFrom,
    compareOnRock,
    craftedLasers,
    loadCraftedLaser,
    miningStore,
    onCalculator,
    revertTryOut,
    saveTryOut,
    saveTryOutAs,
    setHeadOff,
    setOwnLasers,
    useLoadout,
  } from "$lib/state/mining.svelte";
  import Helps from "./Helps.svelte";
  import TryOut from "./TryOut.svelte";
  import PartTip from "./PartTip.svelte";
  import { fxOf, int, laserShort, moduleHue, moduleShort, ownLasers } from "./format";
  import { createPartTip, type TipPart } from "./hovercard.svelte";

  let {
    catalog,
    channel,
    loadout,
    report,
    open,
    onopen,
  }: {
    catalog: MiningCatalogView;
    channel: string;
    loadout: LoadoutView;
    report: MiningReportView | null;
    /** The open part picker's key. */
    open: string;
    onopen: (key: string) => void;
  } = $props();

  const laserById = $derived(new Map(catalog.lasers.map((l) => [l.id, l])));
  const moduleById = $derived(new Map(catalog.modules.map((m) => [m.id, m])));
  const yours = $derived(report?.yours ?? null);
  const own = $derived(ownLasers(loadout));
  const saved = $derived(miningStore.state?.saved ?? []);
  const mine = $derived(saved.filter((s) => s.owner === null));
  const based = $derived(mine.find((s) => s.id === miningStore.state?.basedOn) ?? null);
  const changes = $derived(based ? changesFrom(based.loadout.lasers, own) : 0);
  const trying = $derived(based ? changes > 0 : own.length > 0);

  // Each saved loadout on this rock: the menu's figures, and the one behind a
  // try-out. One comparison for all, since a newer one takes an older one's
  // place; the open picker has the word until it closes.
  const RETRY_MS = 700;
  let fares = $state.raw(new Map<string, EvalView | null>());
  $effect(() => {
    const list = mine;
    if (!yours || !list.length || open) return;
    const all = list.map((s) => onCalculator(s.loadout.lasers, true));
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ask = (left: number) =>
      void compareOnRock(channel, all).then((evals) => {
        if (!live) return;
        if (evals) fares = new Map(list.map((s, i) => [s.id, evals[i] ?? null]));
        else if (left) timer = setTimeout(() => ask(left - 1), RETRY_MS);
      });
    ask(2);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  });
  const was = $derived(based ? fares.get(based.id) : undefined);

  const share = (v: EvalView | null | undefined) => (v?.difficulty ? Math.round(v.difficulty.controlled * 100) : 0);
  const clean = (v: EvalView | null | undefined) => (v?.difficulty ? `${share(v)}%` : "None");

  // ── Heads ────────────────────────────────────────────────────────────────
  // A head tried as crafted shows the power its recipe gives it.
  $effect(() => {
    const c = dataStore.channel;
    if (!c) return;
    for (const l of own) if (l.quality != null && l.laser) void loadCraftedLaser(c, l.laser, l.quality);
  });
  const NOT_SAVED = "Not as saved";
  const seated = $derived(own.length > 1);
  const firing = $derived(own.filter((l) => !l.off).length);
  const base = $derived(based?.loadout.lasers ?? null);
  const heads = $derived(
    own.map((l, i) => {
      const laser = laserById.get(l.laser) ?? null;
      const power = laser ? (l.quality != null ? (craftedLasers.of(l.laser, l.quality)?.power ?? laser.power) : laser.power) : 0;
      const changed = base !== null && (base[i]?.laser !== l.laser || (base[i]?.quality ?? null) !== (l.quality ?? null));
      return {
        l,
        i,
        laser,
        name: laser ? laserShort(laser.name) : "Unknown laser",
        tip: laser
          ? ({
              title: laserShort(laser.name),
              detail: `Size ${laser.size}`,
              facts: [
                { label: "Power", value: int(power) },
                ...(laser.optimalRangeM !== null ? [{ label: "Full power to", value: `${laser.optimalRangeM.toFixed(0)} m` }] : []),
              ],
              fx: fxOf(laser.modifiers),
              note: changed ? NOT_SAVED : undefined,
            } satisfies TipPart)
          : null,
        changed,
        slots: Array.from({ length: laser?.moduleSlots ?? 0 }, (_, s) => {
          const m = l.modules[s] ? (moduleById.get(l.modules[s]) ?? null) : null;
          const fx = m ? fxOf(m.modifiers, m.powerMultiplier) : null;
          const changed = base !== null && (base[i]?.modules[s] ?? null) !== (l.modules[s] ?? null);
          return {
            key: `S${i}:${s}`,
            name: m ? moduleShort(m.name) : "Empty",
            empty: !m,
            hue: fx ? moduleHue(fx) : "",
            tip:
              m && fx
                ? ({
                    title: moduleShort(m.name),
                    detail: m.active ? "Switched on by hand" : "Always on",
                    facts: m.active && m.uses !== null && m.durationS !== null ? [{ label: "Uses", value: `${m.uses} × ${Math.round(m.durationS)} s` }] : [],
                    fx,
                    note: changed ? NOT_SAVED : undefined,
                  } satisfies TipPart)
                : null,
            changed,
          };
        }),
      };
    }),
  );
  const tip = createPartTip();
  const seat = (l: LaserInputView, i: number) => l.who ?? (i === 0 ? "You" : `Head ${i + 1}`);
  function rename(i: number, who: string) {
    void setOwnLasers(own.map((l, j) => (j === i ? { ...l, who: who.trim() || null } : l)));
  }

</script>

<article aria-label="Your ship">
  {#if mine.length}
    <div class="ship">
      <Select
        label="Your loadout"
        options={mine.map((s) => ({ value: s.id, label: s.name, detail: fares.has(s.id) ? clean(fares.get(s.id)) : "" }))}
        value={based?.id ?? ""}
        placeholder="Not saved"
        onchange={(id) => void useLoadout(id)}
      />
    </div>
  {/if}
  {#if trying}
    <TryOut
      {was}
      now={yours?.eval}
      {changes}
      saved={based !== null}
      name={based ? `${based.name} 2` : (heads[0]?.name ?? "")}
      onrevert={() => void revertTryOut()}
      onsave={() => void saveTryOut()}
      onsaveas={saveTryOutAs}
    />
  {/if}

  <div class="heads">
    {#each heads as h (h.i)}
      <div class="head" class:off={h.l.off} data-tip-beside>
        <div class="who">
          <button type="button" class="laser" class:on={open === `L${h.i}`} data-part data-tip={h.tip ? undefined : "Pick another laser"} {@attach tip.for(h.tip)} onclick={() => onopen(`L${h.i}`)}>
            <b>{h.name}</b>{#if h.changed}<i class="dot"></i>{/if}
          </button>
          <small>
            {#if seated}
              <input value={h.l.who ?? ""} placeholder={seat(h.l, h.i)} aria-label="Who works this head" onchange={(e) => rename(h.i, e.currentTarget.value)} />
            {/if}
            {#if h.l.quality != null}<span class="crafted">Crafted, quality {h.l.quality}</span>{/if}
          </small>
        </div>
        <div class="chips">
          {#each h.slots as s (s.key)}
            <button
              type="button"
              class="chip"
              class:empty={s.empty}
              class:on={open === s.key}
              style:--hue={s.hue}
              data-tip={s.tip ? undefined : "Pick a module"}
              {@attach tip.for(s.tip)}
              data-part
              onclick={() => onopen(s.key)}>{s.name}{#if s.changed}<i class="dot"></i>{/if}</button
            >
          {/each}
        </div>
        {#if seated}
          <span
            class="fire"
            data-tip={!h.l.off && firing === 1
              ? "One head stays on"
              : h.l.off
                ? "Not on the rock: nobody in the seat, no power, or the beam off"
                : "On the rock: its beam hits"}
          >
            <Switch checked={!h.l.off} disabled={!h.l.off && firing === 1} label="{seat(h.l, h.i)} fires" onchange={(on) => void setHeadOff(h.i, !on)} />
          </span>
        {/if}
      </div>
    {:else}
      <button type="button" class="none" class:on={open === "L0"} data-part onclick={() => onopen("L0")}>Pick a laser<ChevronRight size={14} /></button>
    {/each}
  </div>

  {#if report && yours && own.length}<Helps {catalog} {loadout} {report} {yours} {tip} />{/if}
  <PartTip {tip} />
</article>

<style>
  article {
    min-width: 0;
    font-size: 0.875rem;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
  }
  .ship {
    margin-bottom: 12px;
  }
  .ship > :global(*) {
    width: 100%;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -1px;
  }
  .heads {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 56px;
  }
  .who {
    flex: 1 1 96px;
    min-width: 0;
  }
  .who small {
    display: flex;
    gap: 8px;
    overflow: hidden;
    white-space: nowrap;
  }
  .crafted {
    color: var(--primary-text);
  }
  input {
    width: 84px;
    padding: 0 6px;
    margin-left: -1px;
    border: 1px solid transparent;
    border-radius: 4px;
    background: none;
    font: inherit;
    color: var(--text-dim);
  }
  input::placeholder {
    color: var(--text-dim);
    opacity: 1;
  }
  input:hover,
  input:focus {
    border-color: var(--border);
    color: var(--text);
    outline: none;
  }
  .laser {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    height: 24px;
    padding: 0 6px;
    border-radius: 4px;
  }
  .laser b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: var(--weight-semibold);
  }
  .laser:hover,
  .laser.on {
    background: var(--secondary);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 9px;
    border-radius: 5px;
    font-size: 0.75rem;
    font-weight: 500;
    white-space: nowrap;
    color: color-mix(in oklab, var(--hue) 70%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .chip:hover {
    background: color-mix(in oklab, var(--hue) 28%, var(--background));
  }
  .chip.empty {
    background: none;
    box-shadow: inset 0 0 0 1px var(--border);
    color: var(--text-dim);
  }
  .chip.empty:hover {
    background: var(--secondary);
  }
  .laser.on,
  .chip.on {
    box-shadow: inset 0 0 0 1px var(--primary);
  }
  .off .who,
  .off .chips {
    opacity: 0.45;
  }
  .fire {
    display: inline-flex;
    flex: none;
  }
  .dot {
    display: inline-block;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--warning);
  }
  .none {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 10px 12px;
    border: 1px dashed var(--border);
    border-radius: var(--radius);
    font-weight: 500;
  }
  .none:hover,
  .none.on {
    background: var(--secondary);
  }
</style>
