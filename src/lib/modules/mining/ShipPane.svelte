<script lang="ts">
  // Your ship on the rock, and the place to change it: which loadout, what it
  // puts on the rock, its heads (a laser or a module opens the part picker),
  // the gadget and the crew, each with how the rock would go with it. A
  // change is a try-out: the saved loadout it came from changes on Save only.
  // A head switched off (a MOLE seat nobody is in) is not a change, it is
  // today's crew.
  import { Button, Select, Switch } from "@veelume/ui";
  import { ChevronRight } from "lucide-svelte";
  import type { EvalView, LaserInputView, LoadoutView, MiningCatalogView, MiningReportView } from "$lib/bindings";
  import { dataStore } from "$lib/state/data.svelte";
  import {
    addSupport,
    changesFrom,
    compareOnRock,
    craftedLasers,
    loadCraftedLaser,
    miningStore,
    onCalculator,
    removeSupport,
    revertTryOut,
    saveTryOut,
    saveTryOutAs,
    setHeadOff,
    setLoadout,
    setOwnLasers,
    useLoadout,
  } from "$lib/state/mining.svelte";
  import Facts, { type Fact } from "./Facts.svelte";
  import FxLines from "./FxLines.svelte";
  import OutcomeBar from "./OutcomeBar.svelte";
  import TryOut from "./TryOut.svelte";
  import { FX_COLUMNS, fxOf, int, laserShort, lasersLine, namesOf, ownLasers, signed, signedPct } from "./format";
  import { TIPS } from "./words";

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

  const names = $derived(namesOf(catalog));
  const laserById = $derived(new Map(catalog.lasers.map((l) => [l.id, l])));
  const moduleById = $derived(new Map(catalog.modules.map((m) => [m.id, m])));
  const gadgetById = $derived(new Map(catalog.gadgets.map((g) => [g.id, g])));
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

  // Instability is the lasers' modifiers times the wave's split: owners over
  // the product of lasers per owner (three heads on one ship: a third). Tools
  // that stack only the modifiers show the first part, so the figure says both.
  const onRock = $derived(yours?.effect ?? null);
  const split = $derived.by(() => {
    const per = new Map<number, number>();
    for (const l of loadout.lasers) if (!l.off) per.set(l.owner, (per.get(l.owner) ?? 0) + 1);
    return per.size ? per.size / [...per.values()].reduce((a, n) => a * n, 1) : 1;
  });
  const change = (v: number | undefined) => (v === undefined ? "–" : Math.round(v * 100) === 0 ? "0%" : signedPct(v));
  const good = (on: boolean): Fact["tone"] => (on ? "good" : undefined);
  const facts = $derived<Fact[]>([
    { label: "Power", value: onRock ? int(onRock.power) : "–", tip: TIPS.power },
    { label: "Resistance", value: change(onRock?.resistance), tip: TIPS.resistance, tone: good((onRock?.resistance ?? 0) < -0.005) },
    {
      label: "Instability",
      value: change(onRock?.instability),
      tip:
        onRock && split !== 1
          ? `${TIPS.instability} The lasers' modifiers alone make ${change((1 + onRock.instability) / split - 1)}; the heads share the wave.`
          : TIPS.instability,
      tone: good((onRock?.instability ?? 0) < -0.005),
    },
    { label: "Window", value: change(onRock?.window), tip: TIPS.window, tone: good((onRock?.window ?? 0) > 0.005) },
  ]);

  // ── Heads ────────────────────────────────────────────────────────────────
  // A head tried as crafted shows the power its recipe gives it.
  $effect(() => {
    const c = dataStore.channel;
    if (!c) return;
    for (const l of own) if (l.quality != null && l.laser) void loadCraftedLaser(c, l.laser, l.quality);
  });
  const seated = $derived(own.length > 1);
  const firing = $derived(own.filter((l) => !l.off).length);
  const base = $derived(based?.loadout.lasers ?? null);
  const heads = $derived(
    own.map((l, i) => {
      const laser = laserById.get(l.laser) ?? null;
      const power = laser ? (l.quality != null ? (craftedLasers.of(l.laser, l.quality)?.power ?? laser.power) : laser.power) : 0;
      return {
        l,
        i,
        laser,
        name: laser ? laserShort(laser.name) : "Unknown laser",
        sub: laser
          ? [`Size ${laser.size}`, `${int(power)} power`, laser.optimalRangeM !== null ? `full to ${laser.optimalRangeM.toFixed(0)} m` : ""].filter(Boolean)
          : [],
        changed: base !== null && (base[i]?.laser !== l.laser || (base[i]?.quality ?? null) !== (l.quality ?? null)),
        slots: Array.from({ length: laser?.moduleSlots ?? 0 }, (_, s) => {
          const m = l.modules[s] ? (moduleById.get(l.modules[s]) ?? null) : null;
          return {
            key: `S${i}:${s}`,
            name: m ? m.name.replace(/\s+Module$/i, "") : "Empty",
            empty: !m,
            tip: m ? said(fxOf(m.modifiers, m.powerMultiplier)) + (m.active ? ". Switched on by hand" : "") : "Pick a module",
            changed: base !== null && (base[i]?.modules[s] ?? null) !== (l.modules[s] ?? null),
          };
        }),
      };
    }),
  );
  function said(fx: ReturnType<typeof fxOf>): string {
    return FX_COLUMNS.filter((c) => fx[c.key] !== 0).map((c) => `${c.word} ${signed(fx[c.key])}%`).join(", ") || "Does not change the crack";
  }
  const seat = (l: LaserInputView, i: number) => l.who ?? (i === 0 ? "You" : `Head ${i + 1}`);
  function rename(i: number, who: string) {
    void setOwnLasers(own.map((l, j) => (j === i ? { ...l, who: who.trim() || null } : l)));
  }

  // ── Gadget and crew ──────────────────────────────────────────────────────
  const now = $derived(share(yours?.eval));
  const gadgets = $derived((report?.gadgets ?? []).map((g) => ({ ...g, info: g.gadget ? (gadgetById.get(g.gadget) ?? null) : null })));
  const aboard = $derived([...new Set(loadout.lasers.flatMap((l) => (l.crew ? [l.crew] : [])))]);
  const line = (lasers: LaserInputView[]) => lasersLine({ lasers, gadget: null, lead: null }, names);
  const crew = $derived([
    ...aboard.map((id) => {
      const s = saved.find((x) => x.id === id);
      const lasers = loadout.lasers.filter((l) => l.crew === id);
      return { id, who: s?.owner ?? lasers[0]?.who ?? "Crew", ship: s?.name ?? "", gear: line(lasers), on: true, eval: yours?.eval ?? null };
    }),
    ...saved
      .filter((s) => s.owner !== null && !aboard.includes(s.id))
      .map((s) => ({
        id: s.id,
        who: s.owner ?? "",
        ship: s.name,
        gear: line(s.loadout.lasers),
        on: false,
        eval: report?.crew.find((c) => c.id === s.id)?.eval ?? null,
      }))
      .sort((a, b) => share(b.eval) - share(a.eval)),
  ]);
</script>

{#snippet outcome(e: EvalView | null, on: boolean)}
  {@const diff = share(e) - now}
  <OutcomeBar d={e?.difficulty ?? null} height={6} />
  <span class="v">{e ? clean(e) : ""}</span>
  <span class="d" class:up={diff > 0} class:dn={diff < 0}>{on || !e || !diff ? "" : signed(diff)}</span>
{/snippet}

<article aria-label="Your ship">
  <header>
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
    {:else}
      <h2>{heads[0]?.name ?? "No ship yet"}</h2>
    {/if}
    <Button variant="secondary" href="/mining/loadouts">All loadouts</Button>
  </header>

  <div class="in">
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
    {#if own.length}<Facts {facts} />{/if}

    <section>
      <h3>{own.length > 1 ? (firing < own.length ? `${firing} of ${own.length} heads` : `${own.length} heads`) : "Laser"}</h3>
      {#each heads as h (h.i)}
        <div class="head" class:off={h.l.off}>
          <div class="line" class:seated>
            <button type="button" class="laser" class:on={open === `L${h.i}`} data-part onclick={() => onopen(`L${h.i}`)}>
              <b>{h.name}</b>{#if h.changed}<i class="dot" data-tip="Not as saved"></i>{/if}<ChevronRight size={14} />
            </button>
            {#each h.slots as s (s.key)}
              <button type="button" class="chip" class:empty={s.empty} class:on={open === s.key} data-tip={s.tip} data-part onclick={() => onopen(s.key)}
                >{s.name}{#if s.changed}<i class="dot"></i>{/if}</button
              >
            {/each}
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
          <small class="sub">
            {#if seated}
              <input value={h.l.who ?? ""} placeholder={seat(h.l, h.i)} aria-label="Who works this head" onchange={(e) => rename(h.i, e.currentTarget.value)} />
            {/if}
            {#each h.sub as s (s)}<span>{s}</span>{/each}
            {#if h.l.quality != null}<span class="crafted">Crafted, quality {h.l.quality}</span>{/if}
          </small>
          {#if h.laser}<div class="fx"><FxLines fx={fxOf(h.laser.modifiers)} /></div>{/if}
        </div>
      {:else}
        <button type="button" class="none" class:on={open === "L0"} data-part onclick={() => onopen("L0")}>Pick a laser<ChevronRight size={14} /></button>
      {/each}
    </section>

    {#if yours && gadgets.length}
      <section>
        <h3>Gadget<span class="cap">clean cracks</span></h3>
        {#each gadgets as g (g.gadget ?? "")}
          {@const on = g.gadget === loadout.gadget}
          <button type="button" class="row" class:on aria-pressed={on} onclick={() => void setLoadout({ ...loadout, gadget: g.gadget })}>
            <span class="n">
              <b>{g.info?.name ?? "No gadget"}</b>
              {#if g.info}<small><FxLines fx={fxOf(g.info.modifiers)} /></small>{/if}
            </span>
            {@render outcome(g.eval, on)}
          </button>
        {/each}
      </section>
    {/if}

    {#if own.length && crew.length}
      <section>
        <h3>Crew</h3>
        {#each crew as c (c.id)}
          <button
            type="button"
            class="row"
            class:on={c.on}
            aria-pressed={c.on}
            data-tip={c.on ? `Take ${c.who} off the rock` : `Bring ${c.who} along`}
            onclick={() => void (c.on ? removeSupport(c.id, c.who) : addSupport(c.id))}
          >
            <span class="n"><b>{c.who}</b><small>{#if c.ship}<span>{c.ship}</span>{/if}<span>{c.gear}</span></small></span>
            {@render outcome(c.eval, c.on)}
          </button>
        {/each}
      </section>
    {/if}
  </div>
</article>

<style>
  article {
    --facts-bg: var(--card);
    min-width: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--card);
    font-size: 0.875rem;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 18px;
  }
  .ship {
    flex: 0 1 250px;
    min-width: 0;
  }
  .ship > :global(*) {
    width: 100%;
  }
  h2 {
    margin: 0;
  }
  .in {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 0 18px 20px;
  }
  .in > :global(*) {
    flex: none;
  }
  section {
    padding-top: 4px;
  }
  h3 {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin: 0 0 6px;
  }
  .cap {
    margin-right: 44px;
    font-size: 0.75rem;
    font-weight: 400;
    color: var(--text-dim);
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
  .head {
    padding: 6px 10px 7px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  .head + .head {
    margin-top: 6px;
  }
  .sub {
    display: flex;
    align-items: baseline;
    gap: 0 10px;
    overflow: hidden;
    white-space: nowrap;
  }
  .sub .crafted {
    color: var(--primary-text);
  }
  .sub input {
    width: 76px;
    padding: 0 6px;
    margin-left: -7px;
    border: 1px solid transparent;
    border-radius: 4px;
    background: none;
    font: inherit;
    font-weight: 500;
    color: var(--text);
  }
  .sub input::placeholder {
    color: var(--text);
    opacity: 1;
  }
  .sub input:hover,
  .sub input:focus {
    border-color: var(--border);
    outline: none;
  }
  .line {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
  }
  /* The switch keeps its corner when the chips take a second line. */
  .line.seated {
    padding-right: 46px;
  }
  .off .laser,
  .off .chip,
  .off .sub,
  .off .fx {
    opacity: 0.45;
  }
  .laser {
    flex: 1 1 110px;
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    height: 26px;
    padding: 0 6px;
    margin-left: -6px;
    border-radius: 4px;
  }
  .laser :global(svg) {
    color: var(--text-dim);
  }
  .fire {
    position: absolute;
    top: 3px;
    right: 0;
    display: inline-flex;
  }
  .laser:hover,
  .laser.on {
    background: var(--secondary);
  }
  .row small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row small > span + span {
    margin-left: 10px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 9px;
    border-radius: 4px;
    font-size: 0.75rem;
    background: var(--secondary);
    white-space: nowrap;
  }
  .chip:hover {
    background: var(--secondary-hover);
  }
  .chip.empty {
    background: none;
    box-shadow: inset 0 0 0 1px var(--border);
    color: var(--text-dim);
  }
  .laser.on,
  .chip.on {
    box-shadow: inset 0 0 0 1px var(--primary);
  }
  .dot {
    display: inline-block;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--warning);
  }
  .fx {
    font-size: 0.75rem;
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
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 56px 42px 34px;
    gap: 0 10px;
    align-items: center;
    width: calc(100% + 20px);
    height: 40px;
    padding: 0 10px;
    margin: 0 -10px;
    border-radius: var(--radius);
  }
  .row:hover {
    background: var(--secondary);
  }
  .row.on {
    background: var(--accent);
  }
  .n {
    min-width: 0;
    line-height: 1.3;
  }
  b {
    font-weight: var(--weight-semibold);
  }
  .n b {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row small :global(.fx) {
    flex-wrap: nowrap;
  }
  .v,
  .d {
    text-align: right;
  }
  .v {
    font-weight: var(--weight-semibold);
  }
  .d {
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .up {
    color: var(--success-text);
  }
  .dn {
    color: var(--destructive-text);
  }
</style>
