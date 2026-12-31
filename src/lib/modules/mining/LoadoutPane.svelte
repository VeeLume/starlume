<script lang="ts" module>
  import type { LaserInputView } from "$lib/bindings";
  import type { Best, Figures } from "./swaps";

  export interface Try {
    lasers: LaserInputView[];
    name: string;
    detail: string;
    to: Figures | null | undefined;
    on: boolean;
  }
  /** A list of best swaps: what it is by, and how far measuring has come. */
  export interface SwapList {
    title: string;
    by: keyof Figures;
    swaps: Best[];
  }
</script>

<script lang="ts">
  // The parts of a loadout and what they are worth: every head as a card with
  // what each module adds, the swaps that would do more, and this session's
  // try-outs. A laser or a module opens every option in the middle.
  import { Pickaxe, Plus, X, Zap } from "lucide-svelte";
  import { Button } from "@veelume/ui";
  import type { MiningCatalogView } from "$lib/bindings";
  import { dataStore } from "$lib/state/data.svelte";
  import { craftedLasers, loadCraftedLaser } from "$lib/state/mining.svelte";
  import { fxOf, laserShort, moduleHue, moduleShort, signed } from "./format";
  import { createPartTip } from "./hovercard.svelte";
  import PartTip from "./PartTip.svelte";
  import Pending from "./Pending.svelte";
  import { changedSlots } from "./swaps";
  import { laserTip, moduleTip } from "./tips";

  let {
    catalog,
    lasers,
    saved,
    open,
    words,
    fewer,
    now,
    adds,
    lists = [],
    most = 0,
    measured = { done: 0, of: 0 },
    tries = [],
    first = "You",
    name,
    trying,
    onCalculator = false,
    error,
    onopen,
    onchange,
    onswap = () => {},
    ontry = () => {},
    onrevert,
    onsave,
    onsaveas,
    ondelete,
    onduplicate,
    onuse = () => {},
    onleave = undefined,
  }: {
    catalog: MiningCatalogView;
    /** The heads as they are tried. */
    lasers: LaserInputView[];
    /** As saved; null: a loadout that is not saved yet. */
    saved: LaserInputView[] | null;
    /** The part whose options are open. */
    open: string;
    words: { main: string; second: string };
    /** Less of the second figure is better. */
    fewer: boolean;
    /** What the saved loadout comes to. */
    now: Figures | null | undefined;
    /** What the module at a head's slot adds; undefined while it is measured. */
    adds: (head: number, slot: number) => Figures | null | undefined;
    lists?: SwapList[];
    /** Places kept for a list while it is measured. */
    most?: number;
    /** The swaps measured, of all. */
    measured?: { done: number; of: number };
    tries?: Try[];
    /** Who works the first head. */
    first?: string;
    name: string;
    trying: boolean;
    onCalculator?: boolean;
    error: string;
    onopen: (key: string) => void;
    onchange: (next: LaserInputView[]) => void;
    /** Try a swap, or go back when it is the one on now. */
    onswap?: (s: Best) => void;
    ontry?: (lasers: LaserInputView[]) => void;
    onrevert: () => void;
    onsave: () => void;
    onsaveas: (name: string) => Promise<string | null>;
    ondelete: () => void;
    onduplicate: () => void;
    onuse?: () => void;
    /** Back to the page; in place of the calculator's button. */
    onleave?: () => void;
  } = $props();

  /** A change of the other figure worth a word on a swap. */
  const WORTH = 2;

  const laserById = $derived(new Map(catalog.lasers.map((l) => [l.id, l])));
  const moduleById = $derived(new Map(catalog.modules.map((m) => [m.id, m])));
  const several = $derived(lasers.length > 1);
  const seat = (l: LaserInputView | undefined, i: number) => l?.who ?? (i === 0 ? first : `Head ${i + 1}`);

  // A head tried as crafted shows the power its recipe gives it.
  $effect(() => {
    const c = dataStore.channel;
    if (!c) return;
    for (const l of lasers) if (l.quality != null && l.laser) void loadCraftedLaser(c, l.laser, l.quality);
  });
  const tip = createPartTip();
  const heads = $derived(
    lasers.map((l, i) => {
      const laser = laserById.get(l.laser) ?? null;
      const was = saved?.[i];
      const changed = saved !== null && (was?.laser !== l.laser || (was?.quality ?? null) !== (l.quality ?? null));
      const slots = laser?.moduleSlots ?? 0;
      const fresh = saved ? changedSlots(was, l, slots) : [];
      return {
        i,
        l,
        name: laser ? laserShort(laser.name) : "Unknown laser",
        changed,
        tip: laser ? laserTip(laser, l.quality != null ? (craftedLasers.of(l.laser, l.quality)?.power ?? laser.power) : laser.power, changed) : null,
        slots: Array.from({ length: slots }, (_, s) => {
          const m = l.modules[s] ? (moduleById.get(l.modules[s]) ?? null) : null;
          return {
            s,
            key: `S${i}:${s}`,
            name: m ? moduleShort(m.name) : "Empty",
            empty: !m,
            hue: m ? moduleHue(fxOf(m.modifiers, m.powerMultiplier)) : "",
            changed: fresh[s] ?? false,
            tip: m ? moduleTip(m, fresh[s]) : null,
          };
        }),
      };
    }),
  );

  const rename = (i: number, who: string) => onchange(lasers.map((l, j) => (j === i ? { ...l, who: who.trim() || null } : l)));
  function addHead() {
    const last = lasers.at(-1);
    if (last) onchange([...lasers, { laser: last.laser, modules: [], owner: last.owner, who: null, crew: null, distanceM: null, off: false }]);
  }

  const where = (i: number) => saved?.[i]?.who ?? (i === 0 ? "yours" : `head ${i + 1}`);
  const card = (s: Best, by: keyof Figures) => {
    const laser = s.target.startsWith("L");
    const m = laser ? null : moduleById.get(s.id);
    const l = laser ? laserById.get(s.id) : null;
    const was = s.was === null ? "" : laser ? laserShort(laserById.get(s.was)?.name ?? "") : moduleShort(moduleById.get(s.was)?.name ?? "");
    const other = by === "main" ? "second" : "main";
    const from = now?.[by] ?? 0;
    const change = s.to[other] - (now?.[other] ?? 0);
    return {
      laser,
      name: l ? laserShort(l.name) : m ? moduleShort(m.name) : "Unknown part",
      what: `${s.was === null ? "In an empty slot" : `Instead of ${was}`}${several ? `, ${where(s.head)}` : ""}`,
      hue: m ? moduleHue(fxOf(m.modifiers, m.powerMultiplier)) : "var(--hue-sand)",
      tip: l ? laserTip(l) : m ? moduleTip(m) : null,
      from,
      gain: s.to[by] - from,
      other: Math.abs(change) > WORTH ? `${words[other][0].toUpperCase()}${words[other].slice(1)} ${s.to[other]}%, now ${now?.[other] ?? 0}%` : "",
      worse: other === "second" && fewer ? change > 0 : change < 0,
      on: JSON.stringify(s.lasers) === JSON.stringify(lasers),
    };
  };
  const measuring = $derived(measured.done < measured.of);
  const nothing = $derived(!measuring && measured.of > 0 && lists.every((l) => !l.swaps.length));

  let naming = $state(false);
  let newName = $state("");
  let nameError = $state("");
  function startNaming() {
    newName = `${name} 2`;
    nameError = "";
    naming = true;
  }
  async function saveAs() {
    nameError = (await onsaveas(newName)) ?? "";
    if (!nameError) naming = false;
  }
</script>

{#snippet figs(to: Figures | null | undefined)}
  <b>{to ? `${to.main}%` : ""}</b><b>{to ? `${to.second}%` : ""}</b>
{/snippet}
{#snippet plus(v: number | undefined, up: boolean)}
  <b class:up={v !== undefined && (up ? v > 0 : v < 0)} class:dn={v !== undefined && (up ? v < 0 : v > 0)}>{v === undefined ? "…" : v ? signed(v) : "0"}</b>
{/snippet}

<article aria-label="Lasers and modules">
  <div class="in">
    <div class="cap"><h3>Lasers and modules</h3><small>{words.main}</small><small>{words.second}</small></div>
    {#each heads as h (h.i)}
      <div class="head" data-tip-beside>
        <div class="top">
          <button
            type="button"
            class="laser"
            class:on={open === `L${h.i}`}
            data-tip={h.tip ? undefined : "Pick another laser"}
            {@attach tip.for(h.tip)}
            onclick={() => onopen(`L${h.i}`)}><b>{h.name}</b>{#if h.changed}<i class="dot"></i>{/if}</button
          >
          {#if several}
            <input value={h.l.who ?? ""} placeholder={seat(h.l, h.i)} aria-label="Who works this head" onchange={(e) => rename(h.i, e.currentTarget.value)} />
          {/if}
          {#if h.l.quality != null}<small class="crafted">Crafted, quality {h.l.quality}</small>{/if}
          {#if several}
            <button type="button" class="x" data-tip="Take this head off" aria-label="Take this head off" onclick={() => onchange(lasers.filter((_, j) => j !== h.i))}
              ><X size={14} /></button
            >
          {/if}
        </div>
        {#each h.slots as s (s.key)}
          {@const a = s.empty ? null : adds(h.i, s.s)}
          <button type="button" class="mod" class:on={open === s.key} data-tip={s.tip ? undefined : "Pick a module"} {@attach tip.for(s.tip)} onclick={() => onopen(s.key)}>
            <span><span class="chip" class:empty={s.empty} style:--hue={s.hue}>{s.name}</span>{#if s.changed}<i class="dot"></i>{/if}</span>
            {#if !s.empty && a !== null}{@render plus(a?.main, true)}{@render plus(a?.second, !fewer)}{/if}
          </button>
        {/each}
      </div>
    {:else}
      <button type="button" class="none" class:on={open === "L0"} onclick={() => onopen("L0")}>Pick a laser</button>
    {/each}
    {#if lasers.length}<button type="button" class="link" onclick={addHead}><Plus size={14} />Another head on this ship</button>{/if}

    {#each lists as list, k (list.title)}
      {#if list.swaps.length || measuring}
        <section>
          <div class="cap wide"><h3>{list.title}</h3>{#if k === 0 && measuring}<small role="status">{measured.done} of {measured.of} swaps measured</small>{/if}</div>
          {#each list.swaps as s (s.target)}
            {@const c = card(s, list.by)}
            <button type="button" class="card" class:on={c.on} aria-pressed={c.on} {@attach tip.for(c.tip)} onclick={() => onswap(s)}>
              <i class="tile" style:--hue={c.hue}>{#if c.laser}<Pickaxe size={18} />{:else}<Zap size={18} />{/if}</i>
              <span class="n"><b>{c.name}</b><small>{c.what}</small></span>
              <strong>{s.to[list.by]}%</strong>
              <span class="to"><u style:width="{c.from}%"></u><s style:width="{c.gain}%"></s></span>
              {#if c.other}<small class="other" class:up={!c.worse} class:dn={c.worse}>{c.other}</small>{/if}
            </button>
          {/each}
          {#if measuring}
            {#each Array.from({ length: Math.max(0, most - list.swaps.length) }, (_, i) => i) as i (i)}<div class="wait"><Pending height={84} /></div>{/each}
          {/if}
        </section>
      {/if}
    {/each}
    {#if nothing}<p>No single part does clearly better.</p>{/if}

    {#if tries.length > 1}
      <section>
        <div class="cap"><h3>Tried this session</h3><small>{words.main}</small><small>{words.second}</small></div>
        {#each tries as t, i (i)}
          <button type="button" class="try" class:on={t.on} aria-pressed={t.on} onclick={() => ontry(t.lasers)}>
            <span><b>{t.name}</b>{#if t.detail}<small>{t.detail}</small>{/if}</span>
            {@render figs(t.to)}
          </button>
        {/each}
      </section>
    {/if}
  </div>

  {#if error || nameError}<p class="error">{error || nameError}</p>{/if}
  <footer>
    {#if naming}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="input" bind:value={newName} aria-label="Name of the new loadout" autofocus onkeydown={(e) => (e.key === "Enter" ? void saveAs() : e.key === "Escape" && (naming = false))} />
      <Button variant="secondary" onclick={() => (naming = false)}>Cancel</Button>
      <Button disabled={!newName.trim()} onclick={() => void saveAs()}>Save</Button>
    {:else if saved === null}
      <Button variant="secondary" onclick={onrevert}>Cancel</Button>
      <span class="grow"></span>
      <Button disabled={!name.trim() || !lasers.length} onclick={onsave}>Save</Button>
    {:else if trying}
      <Button variant="secondary" onclick={onrevert}>Revert</Button>
      <span class="grow"></span>
      <Button variant="secondary" onclick={startNaming}>Save as new</Button>
      <Button disabled={!name.trim() || !lasers.length} onclick={onsave}>Save</Button>
    {:else}
      <Button variant="ghost" class="text-destructive! hover:text-destructive!" onclick={ondelete}>Delete</Button>
      <Button variant="secondary" onclick={onduplicate}>Duplicate</Button>
      <span class="grow"></span>
      {#if onleave}<Button onclick={onleave}>Done</Button>{:else if onCalculator}<Button variant="secondary" href="/mining">Open Calculator</Button>{:else}<Button onclick={onuse}>Use in Calculator</Button>{/if}
    {/if}
  </footer>
  <PartTip {tip} />
</article>

<style>
  article {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    min-height: 0;
    font-size: 0.875rem;
    line-height: 1.4;
    font-variant-numeric: tabular-nums;
  }
  .in {
    flex: 1;
    min-height: 0;
    /* The scroll bar stands in the gap, where its room is always kept, so the
       column keeps its edge. */
    margin-right: -14px;
    padding-right: 4px;
    scrollbar-gutter: stable;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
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
  h3,
  p {
    margin: 0;
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  b {
    font-weight: var(--weight-semibold);
  }
  .cap,
  .mod,
  .try {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 70px 78px;
    align-items: center;
  }
  .cap {
    align-items: baseline;
    padding: 0 12px 8px 0;
  }
  .cap.wide {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .cap small {
    text-align: right;
    white-space: nowrap;
  }
  .head {
    margin-bottom: 8px;
    padding: 4px;
    border-radius: 10px;
    background: var(--card);
  }
  .top {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 38px;
    padding-right: 4px;
  }
  .laser {
    display: inline-flex;
    align-items: center;
    height: 30px;
    padding: 0 8px;
    border-radius: 6px;
    font-size: 0.9375rem;
    white-space: nowrap;
  }
  .laser:hover,
  .mod:hover,
  .try:hover {
    background: var(--secondary-hover);
  }
  .laser.on,
  .mod.on,
  .try.on {
    background: var(--accent);
  }
  .top input {
    flex: 1 1 60px;
    width: 0;
    min-width: 0;
    height: 24px;
    padding: 0 6px;
    border: 1px solid transparent;
    border-radius: 4px;
    background: none;
    font: inherit;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .top input::placeholder {
    color: var(--text-dim);
    opacity: 1;
  }
  .top input:hover,
  .top input:focus {
    border-color: var(--border);
    color: var(--text);
    outline: none;
  }
  .crafted {
    color: var(--primary-text);
    white-space: nowrap;
  }
  .x {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    margin-left: auto;
    border-radius: 4px;
    color: var(--text-dim);
    opacity: 0;
  }
  .head:hover .x,
  .x:focus-visible {
    opacity: 1;
  }
  .x:hover {
    background: var(--secondary-hover);
    color: var(--text);
  }
  .mod,
  .try {
    width: 100%;
    height: 34px;
    padding: 0 8px;
    border-radius: 6px;
  }
  .mod > b,
  .try > b {
    text-align: right;
  }
  .mod > b {
    color: var(--text-dim);
  }
  .mod > b.up,
  .other.up {
    color: var(--success-text);
  }
  .mod > b.dn,
  .other.dn {
    color: var(--destructive-text);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    height: 26px;
    padding: 0 9px;
    border-radius: 5px;
    font-size: 0.75rem;
    font-weight: 500;
    white-space: nowrap;
    color: color-mix(in oklab, var(--hue) 70%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  .chip.empty {
    background: none;
    box-shadow: inset 0 0 0 1px var(--border);
    color: var(--text-dim);
  }
  .dot {
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-left: 7px;
    border-radius: 50%;
    vertical-align: middle;
    background: var(--warning);
  }
  .none {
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
  .link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 8px;
    border-radius: 6px;
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .link:hover {
    background: var(--secondary);
    color: var(--text);
  }
  section {
    padding-top: 20px;
  }
  .card {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto;
    gap: 0 12px;
    align-items: center;
    width: 100%;
    margin-bottom: 8px;
    padding: 12px;
    border-radius: 10px;
    background: var(--card);
  }
  .card:hover {
    background: var(--secondary-hover);
  }
  .card.on {
    background: var(--accent);
  }
  .wait {
    margin-bottom: 8px;
  }
  .wait > :global(*) {
    border-radius: 10px;
  }
  .tile {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: var(--radius);
    color: var(--hue);
    background: color-mix(in srgb, var(--hue) 12%, transparent);
  }
  .n {
    min-width: 0;
    line-height: 1.35;
  }
  .n b,
  .n small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  strong {
    font-size: 1.25rem;
    font-weight: var(--weight-semibold);
    color: var(--success-text);
  }
  .to {
    grid-column: 1 / -1;
    display: flex;
    height: 6px;
    margin-top: 10px;
    border-radius: 3px;
    overflow: hidden;
    background: var(--muted);
  }
  .to u {
    background: color-mix(in srgb, var(--success) 45%, transparent);
  }
  .to s {
    background: var(--success);
  }
  .other {
    grid-column: 1 / -1;
    margin-top: 6px;
  }
  .try {
    height: 36px;
    padding: 0 12px;
  }
  .try span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .try span b {
    font-weight: 500;
  }
  .try span small {
    margin-left: 8px;
  }
  .in > p {
    padding-top: 20px;
    color: var(--text-dim);
  }
  footer {
    display: flex;
    flex: none;
    gap: 8px;
    padding: 14px 0 24px;
  }
  footer .input {
    flex: 1;
    min-width: 0;
  }
  .grow {
    flex: 1;
  }
  /* Where the page scrolls as a whole, the buttons stay in view. */
  @media (max-width: 1500px) {
    .in {
      margin-right: 0;
      padding-right: 0;
      scrollbar-gutter: auto;
    }
    footer {
      position: sticky;
      bottom: calc(-1 * var(--content-pad));
      padding-bottom: 14px;
      background: var(--bg);
    }
  }
</style>
