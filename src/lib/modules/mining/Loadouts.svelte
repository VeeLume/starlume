<script lang="ts">
  // Your saved loadouts and the picked one, to improve it: on the left all of
  // them, in the middle how the picked one does, by weight and by ore, on the
  // right its parts and what they are worth. A laser or a module opens every
  // option in place of the ores, each measured. Whatever one picks is a
  // try-out, drawn against the saved loadout, which changes on Save only.
  //
  // Measured on every rock that spawns, or one ore's, or one system's: what you
  // crack is the share of the rocks you'd meet that go easy or manageable, what
  // you can break is how much of all that spawns breaks at all (comfort.ts). Or
  // measured on the calculator's rock, by its simulated tries. A solve takes
  // about a second, and what each swap would do takes a hundred and more: they
  // fill in, the ones on show first.
  import { onDestroy, untrack } from "svelte";
  import { Button, Placeholder } from "@veelume/ui";
  import { Pickaxe } from "lucide-svelte";
  import type { EvalView, LaserInputView, LoadoutView, MiningCatalogView } from "$lib/bindings";
  import BarLead from "$lib/components/BarLead.svelte";
  import {
    changesFrom,
    comfortOf,
    compareOnRock,
    deleteLoadout,
    miningStore,
    miningUi,
    saveLoadout,
    savedForm,
    sharesOf,
    useLoadout,
    wantComfort,
  } from "$lib/state/mining.svelte";
  import { BIN_FILLS, STACK, binsOf, comfortRows, scoresOf, toneOf, topOf, type ComfortFilter, type Scores } from "./comfort";
  import { choicesOf, craftPart, fittedWith, insteadOf, openPart, pickPart, type OpenPart } from "./choices";
  import ClassKey, { type KeyPart } from "./ClassKey.svelte";
  import ComfortZone from "./ComfortZone.svelte";
  import CraftStrip from "./CraftStrip.svelte";
  import { oreName } from "$lib/ores";
  import { CLASSES, namesOf, ownLasers } from "./format";
  import Headline from "./Headline.svelte";
  import LoadoutPane, { type SwapList, type Try } from "./LoadoutPane.svelte";
  import MeasureBar from "./MeasureBar.svelte";
  import OreTiles from "./OreTiles.svelte";
  import { spawningOres } from "./ores";
  import OutcomeBar from "./OutcomeBar.svelte";
  import PartOptions, { type PartRow } from "./PartOptions.svelte";
  import { target, withPart } from "./parts";
  import Pending from "./Pending.svelte";
  import { bestSwaps, plain, swapsOf, tryWords, type Figures } from "./swaps";

  let { catalog, channel, loadout }: { catalog: MiningCatalogView; channel: string; loadout: LoadoutView } = $props();

  const NEW = "new";
  /** The big chart, and a row's. */
  const BIG = 236;
  const SMALL = 30;
  const TRIES_KEEP = 8;
  /** Points a swap has to gain to be worth a card. */
  const CRACKS_MORE = 2;
  const BREAKS_MORE = 3;

  const names = $derived(namesOf(catalog));
  const mstate = $derived(miningStore.state);
  const mine = $derived((mstate?.saved ?? []).filter((s) => s.owner === null));
  const own = $derived(ownLasers(loadout));

  // ── The picked loadout and its try-out (page-local) ──────────────────────
  let selected = $state("");
  let draft = $state.raw<LaserInputView[]>([]);
  let draftName = $state("");
  let error = $state("");
  /** The part whose options are open. */
  let open = $state.raw<OpenPart | null>(null);

  const sel = $derived(mine.find((s) => s.id === selected) ?? null);
  const isNew = $derived(selected === NEW);
  const savedLasers = $derived(sel?.loadout.lasers ?? null);
  const partsChanged = $derived(savedLasers !== null && changesFrom(savedLasers, draft) > 0);
  /** Its name or who sits where changed: nothing to measure, but to save. */
  const renamed = $derived(sel !== null && (draftName.trim() !== sel.name || sel.loadout.lasers.some((l, i) => l.who !== (draft[i]?.who ?? null))));
  const trying = $derived(partsChanged || renamed);

  function select(id: string) {
    selected = id;
    open = null;
    error = "";
    const s = mine.find((x) => x.id === id);
    draft = s?.loadout.lasers ?? [];
    draftName = s?.name ?? "";
  }
  // Open on the loadout on the calculator, else the first one.
  $effect(() => {
    if (selected && (isNew || sel)) return;
    const first = mine.find((s) => s.id === mstate?.basedOn)?.id ?? mine[0]?.id ?? "";
    if (first) untrack(() => select(first));
  });
  function setHeads(next: LaserInputView[]) {
    draft = next;
    open = null;
  }

  const opened = (key: string) => openPart(catalog, savedLasers, draft, key);
  function pick(id: string | null) {
    if (!part) return;
    draft = pickPart(catalog, part, id);
    open = { ...part, picked: id };
  }
  function craft(quality: number | null) {
    if (part) ({ lasers: draft, open } = craftPart(catalog, savedLasers, draft, part, quality));
  }

  // ── What it is measured on ───────────────────────────────────────────────
  const onRock = $derived(miningUi.measure === "rock");
  const filter = $derived<ComfortFilter>({ ore: miningUi.measureOre, sys: miningUi.measureSys });
  const rows = $derived(miningStore.areas && miningStore.places ? comfortRows(miningStore.areas.areas, miningStore.places) : []);
  const oreLabel = $derived(miningUi.measureOre ? oreName(names.get(miningUi.measureOre) ?? "?") : "");
  const words = $derived(onRock ? { main: "clean cracks", second: "overcharged" } : { main: "you crack", second: "can break" });

  /** The part whose options stand in the middle. On one rock there are no ores
   *  to show there, so it is the first laser's until one opens another. */
  const part = $derived(open ?? (onRock && draft.length ? opened("L0") : null));

  /** The ship on its own: no gadget, no distance, no crew. */
  const shipOf = (lasers: LaserInputView[]): LoadoutView => ({ lasers: plain(lasers), gadget: null, lead: null });

  // Kept per solve, as every figure on the page is asked again when one lands.
  const scored = $derived.by(() => {
    const all = rows;
    const memo = new WeakMap<object, Map<string, Scores>>();
    return (shares: NonNullable<ReturnType<typeof sharesOf>>, f: ComfortFilter): Scores => {
      let by = memo.get(shares);
      if (!by) memo.set(shares, (by = new Map()));
      const key = `${f.ore}|${f.sys}`;
      let s = by.get(key);
      if (!s) by.set(key, (s = scoresOf(shares, all, f)));
      return s;
    };
  });
  const p100 = (v: number) => Math.round(v * 100);
  function scoresFor(lasers: LaserInputView[], f = filter): Scores | null | undefined {
    if (!lasers.length) return null;
    const shares = sharesOf(channel, shipOf(lasers));
    return shares && rows.length ? scored(shares, f) : shares === null ? null : undefined;
  }
  const zoneOf = (lasers: LaserInputView[]): number[][] | null => {
    const c = lasers.length ? comfortOf(channel, shipOf(lasers)) : null;
    return c ? binsOf(c, rows, filter) : null;
  };

  // ── On the calculator's rock ─────────────────────────────────────────────
  const distance = $derived(own.find((l) => l.distanceM !== null)?.distanceM ?? null);
  const setupOf = (lasers: LaserInputView[]): LoadoutView => ({
    lasers: plain(lasers).map((l) => ({ ...l, distanceM: distance })),
    gadget: loadout.gadget,
    lead: null,
  });
  const rockAt = $derived(miningStore.rockKey ? JSON.stringify([channel, miningStore.rockKey, loadout.gadget, distance]) : "");
  const headsKey = (lasers: LaserInputView[]) => JSON.stringify(plain(lasers).map((l) => [l.laser, l.modules, l.owner, l.quality ?? null]));
  let outcomes = $state.raw<{ at: string; by: Map<string, EvalView | null> }>({ at: "", by: new Map() });
  const outcomeOf = (lasers: LaserInputView[]): EvalView | null | undefined =>
    outcomes.at === rockAt ? outcomes.by.get(headsKey(lasers)) : undefined;

  /** What some heads come to; undefined while it is measured, null when there
   *  is nothing to say. */
  function figuresOf(lasers: LaserInputView[]): Figures | null | undefined {
    if (onRock) {
      const e = outcomeOf(lasers);
      return e ? { main: p100(e.difficulty?.controlled ?? 0), second: p100(e.difficulty?.overcharged ?? 0) } : e;
    }
    const s = scoresFor(lasers);
    return s ? (s.n ? { main: p100(s.everyday), second: p100(s.reach) } : null) : s;
  }

  // ── The options of the open part ─────────────────────────────────────────
  const options = $derived(part ? choicesOf(catalog, savedLasers, part) : []);
  const optionRows = $derived(options.map((o) => ({ ...o, to: figuresOf(o.lasers) })));
  const fittedHeads = $derived(part ? fittedWith(catalog, savedLasers, part) : null);
  const instead = $derived(part ? insteadOf(names, savedLasers, part) : "");

  // ── What the parts are worth ─────────────────────────────────────────────
  const less = (i: number, s: number) => withPart(catalog, draft, `S${i}:${s}`, null);
  function adds(i: number, s: number): Figures | null | undefined {
    const [full, bare] = [figuresOf(draft), figuresOf(less(i, s))];
    if (!full || !bare) return full === null || bare === null ? null : undefined;
    return { main: full.main - bare.main, second: full.second - bare.second };
  }
  const swaps = $derived(savedLasers ? swapsOf(catalog, savedLasers) : []);
  const measuredSwaps = $derived(swaps.map((swap) => ({ swap, to: figuresOf(swap.lasers) })));
  const now = $derived(savedLasers ? figuresOf(savedLasers) : null);
  const several = $derived((savedLasers?.length ?? 0) > 1);
  const lists = $derived.by<SwapList[]>(() => {
    if (!now) return [];
    const more = bestSwaps(measuredSwaps, now, "main", { least: CRACKS_MORE, most: several ? 2 : 3 });
    if (onRock) return [{ title: "Would crack it cleaner", by: "main", swaps: more }];
    return [
      { title: "Would crack more", by: "main", swaps: more },
      { title: "Would break more", by: "second", swaps: bestSwaps(measuredSwaps, now, "second", { least: BREAKS_MORE, most: several ? 1 : 2, skip: more }) },
    ];
  });

  // This session's try-outs of the picked loadout.
  $effect(() => {
    if (!sel || !partsChanged) return;
    const lasers = draft;
    const id = sel.id;
    untrack(() => {
      const list = miningUi.tries[id] ?? [];
      const key = headsKey(lasers);
      if (!list.some((l) => headsKey(l) === key)) miningUi.tries[id] = [...list, lasers].slice(-TRIES_KEEP);
    });
  });
  const tried = $derived(sel ? ($state.snapshot(miningUi.tries[sel.id] ?? []) as LaserInputView[][]) : []);
  const tries = $derived<Try[]>(
    savedLasers
      ? [savedLasers, ...tried.filter((t) => changesFrom(savedLasers, t) > 0)].map((lasers) => ({
          lasers,
          ...tryWords(catalog, savedLasers, lasers),
          to: figuresOf(lasers),
          on: changesFrom(lasers, draft) === 0,
        }))
      : [],
  );

  // ── Measuring, what is on show first ─────────────────────────────────────
  const wanted = $derived.by(() => {
    const zones = [savedLasers ?? [], draft, ...options.map((o) => o.lasers), ...mine.map((s) => s.loadout.lasers)];
    const figures = [
      ...draft.flatMap((l, i) => l.modules.map((_, s) => less(i, s))),
      ...(fittedHeads ? [fittedHeads] : []),
      ...tried,
      ...swaps.map((s) => s.lasers),
    ];
    return { zones: zones.filter((l) => l.length), figures: figures.filter((l) => l.length) };
  });
  $effect(() => {
    const { zones, figures } = onRock ? { zones: [], figures: [] } : wanted;
    const list = [...zones.map((l) => ({ loadout: shipOf(l), masses: true })), ...figures.map((l) => ({ loadout: shipOf(l), masses: false }))];
    const c = channel;
    untrack(() => wantComfort(c, list));
  });
  onDestroy(() => wantComfort(channel, []));
  $effect(() => {
    if (!onRock || !rockAt) return;
    const at = rockAt;
    const c = channel;
    const { zones, figures } = wanted;
    let live = true;
    untrack(async () => {
      if (outcomes.at !== at) outcomes = { at, by: new Map() };
      for (const group of [zones, figures]) {
        const asked = new Map(group.filter((l) => !outcomes.by.has(headsKey(l))).map((l) => [headsKey(l), l]));
        if (!asked.size) continue;
        const got = await compareOnRock(c, [...asked.values()].map(setupOf));
        if (!live) return;
        const by = new Map(outcomes.by);
        [...asked.keys()].forEach((k, i) => by.set(k, got?.[i] ?? null));
        outcomes = { at, by };
      }
    });
    return () => (live = false);
  });

  // ── The middle ───────────────────────────────────────────────────────────
  const cur = $derived(figuresOf(draft));
  /** What the try-out changed. */
  const change = (by: keyof Figures) => (partsChanged && cur && now ? cur[by] - now[by] : 0);
  const scores = $derived(onRock ? null : scoresFor(draft));
  const zone = $derived(onRock ? null : zoneOf(draft));
  const savedZone = $derived(!onRock && partsChanged && savedLasers ? zoneOf(savedLasers) : null);
  const outcome = $derived(onRock ? outcomeOf(draft) : null);
  const savedOutcome = $derived(onRock && partsChanged && savedLasers ? outcomeOf(savedLasers) : null);
  /** One scale for every chart on the page: they are the same rocks. */
  const top = $derived.by(() => {
    for (const s of mine) {
      const z = zoneOf(s.loadout.lasers);
      if (z) return topOf(z);
    }
    return zone ? topOf(zone) : 1;
  });
  const nothing = $derived(!onRock && scores?.n === 0);
  const key = $derived.by<KeyPart[]>(() => {
    if (onRock) {
      const d = outcome?.difficulty;
      if (!d) return [];
      return [
        { label: "Clean", fill: BIN_FILLS[1], share: d.controlled },
        { label: "Overcharged", fill: BIN_FILLS[3], share: d.overcharged },
        { label: "Out of time", fill: BIN_FILLS[4], share: d.timedOut },
      ];
    }
    return STACK.map((c) => {
      const { label } = CLASSES[c];
      return { label: label[0].toUpperCase() + label.slice(1), fill: BIN_FILLS[c], share: scores?.mix[c] ?? 0 };
    });
  });
  /** Why the rock does not break. */
  const tooWeak = $derived.by(() => {
    if (!outcome || outcome.difficulty) return "";
    const m = outcome.margin;
    return m > 0 && m < 1 ? `Can't break it, that takes ${(1 / m).toFixed(1)} times the power` : "Can't break it";
  });

  const ores = $derived(spawningOres(miningStore.areas?.areas ?? [], names));
  const onOre = (lasers: LaserInputView[], ore: string): number | null => {
    const s = scoresFor(lasers, { ore, sys: miningUi.measureSys });
    return s?.n ? p100(s.everyday) : null;
  };
  // In the saved loadout's order, so a try-out moves none of them.
  const tiles = $derived(
    onRock
      ? []
      : ores
          .map((o) => {
            const v = onOre(draft, o.id);
            const was = savedLasers ? onOre(savedLasers, o.id) : null;
            return { ...o, v, was, diff: v !== null && was !== null ? v - was : 0 };
          })
          .sort((a, b) => (b.was ?? -1) - (a.was ?? -1)),
  );

  // ── The list ─────────────────────────────────────────────────────────────
  const list = $derived(
    mine
      .map((s) => ({ s, to: figuresOf(s.loadout.lasers) }))
      .sort((a, b) => (a.to && b.to ? b.to.main - a.to.main || (b.to.second - a.to.second) * (onRock ? -1 : 1) : Number(!!b.to) - Number(!!a.to))),
  );
  const onCalc = (id: string) => id === mstate?.basedOn;

  // ── Actions ──────────────────────────────────────────────────────────────
  async function save(id: string | null, name: string) {
    // The calculator follows a save of its loadout, unless it has a try-out of its own.
    const follow = sel !== null && id === sel.id && onCalc(id) && changesFrom(sel.loadout.lasers, own) === 0;
    error = (await saveLoadout(id, name, null, savedForm(draft))) ?? "";
    if (error) return error;
    const made = miningStore.state?.saved.find((s) => s.owner === null && s.name.toLowerCase() === name.trim().toLowerCase());
    if (made && follow) void useLoadout(made.id);
    if (made) select(made.id);
    return null;
  }
  function startNew() {
    selected = NEW;
    draft = [];
    draftName = "";
    error = "";
    open = opened("L0");
  }
  async function duplicate() {
    if (!sel) return;
    const name = `${sel.name} copy`;
    error = (await saveLoadout(null, name, null, sel.loadout)) ?? "";
    const made = miningStore.state?.saved.find((s) => s.owner === null && s.name === name);
    if (made) select(made.id);
  }
  async function remove() {
    if (!sel) return;
    await deleteLoadout(sel.id);
    selected = "";
  }
  function revert() {
    if (sel) select(sel.id);
    else selected = "";
  }
</script>

<BarLead>
  <MeasureBar {catalog} cracks={(ore) => (savedLasers ? onOre(savedLasers, ore) : null)} onchange={() => (open = null)} />
  <span class="grow"></span>
  <Button variant="secondary" onclick={startNew}>New loadout</Button>
</BarLead>

{#snippet small(lasers: LaserInputView[], height: number)}
  {@const z = onRock ? null : zoneOf(lasers)}
  {@const e = onRock ? outcomeOf(lasers) : null}
  {#if z}
    <ComfortZone bins={z} {top} {height} />
  {:else if e}
    <OutcomeBar d={e.difficulty} height={10} />
  {:else if figuresOf(lasers) !== null}
    <Pending {height} />
  {/if}
{/snippet}
{#snippet optionFigure(r: PartRow)}
  {@render small(options.find((o) => o.id === r.id)?.lasers ?? [], 40)}
{/snippet}
{#snippet craftStrip()}
  {#if part && target(part.key).laser}<div class="craft"><CraftStrip {catalog} head={draft[target(part.key).head] ?? null} onchange={craft} /></div>{/if}
{/snippet}

{#if onRock && !miningStore.rockKey}
  <Placeholder>There is no rock on the calculator. Read, type or roll one to measure on it.</Placeholder>
{:else if !sel && !isNew}
  <Placeholder>No loadouts yet. A new one starts with its laser.</Placeholder>
{:else}
  <div class="lo">
    <nav aria-label="Your loadouts">
      {#each list as { s, to } (s.id)}
        <button type="button" class="ship" class:on={s.id === selected} aria-pressed={s.id === selected} onclick={() => select(s.id)}>
          <b>{s.name}{#if onCalc(s.id)}<i data-tip="On the calculator"><Pickaxe size={14} /></i>{/if}</b>
          <strong class={to ? toneOf(to.main) : ""}>{to ? `${to.main}%` : ""}</strong>
          <span class="fig">{@render small(s.loadout.lasers, SMALL)}</span>
        </button>
      {/each}
    </nav>

    <section class="mid" aria-label={draftName || "New loadout"}>
      <Headline
        main={{ value: cur ? `${cur.main}%` : "", tone: cur ? toneOf(cur.main) : "", diff: change("main"), better: change("main") > 0, label: onRock ? "clean cracks" : `of ${oreLabel || "rocks"} you crack` }}
        second={{ value: cur ? `${cur.second}%` : "", diff: change("second"), better: change("second") > 0 !== onRock, label: onRock ? "of tries overcharge" : "you can break at all" }}
      >
        <input class="name" bind:value={draftName} placeholder="Name it" aria-label="Loadout name" />
      </Headline>

      {#if !draft.length}
        <div class="blank"><Placeholder>Pick a laser to see what it cracks.</Placeholder></div>
      {:else if nothing}
        <div class="blank"><Placeholder>No {oreLabel} in {miningUi.measureSys}.</Placeholder></div>
      {:else if onRock}
        <div class="tries">
          <span class="bar"><OutcomeBar d={outcome?.difficulty ?? null} height={partsChanged ? 26 : 56} />{#if partsChanged}<small>Try-out</small>{/if}</span>
          {#if partsChanged}<span class="bar"><OutcomeBar d={savedOutcome?.difficulty ?? null} height={26} /><small>Saved</small></span>{/if}
        </div>
      {:else if zone && (!partsChanged || savedZone)}
        <ComfortZone bins={zone} mirror={savedZone} {top} height={BIG} axis />
      {:else}
        <div class="waiting"><Pending height={BIG} label="Measuring" /></div>
      {/if}
      {#if tooWeak}<p class="weak">{tooWeak}</p>{:else}<ClassKey parts={key} />{/if}

      <div class="under">
        {#if part}
          {#key part.key}
            <PartOptions
              title={target(part.key).laser ? "Laser" : "Module"}
              {instead}
              rows={optionRows}
              now={fittedHeads ? (figuresOf(fittedHeads) ?? null) : null}
              picked={part.picked}
              {words}
              fewer={onRock}
              figure={optionFigure}
              extra={craftStrip}
              onpick={pick}
              onclose={open ? () => (open = null) : undefined}
            />
          {/key}
        {:else}
          <OreTiles {tiles} />
        {/if}
      </div>
    </section>

    <div class="pane">
      {#key selected}
        <LoadoutPane
          {catalog}
          lasers={draft}
          saved={savedLasers}
          open={open?.key ?? ""}
          {words}
          fewer={onRock}
          {now}
          {adds}
          {lists}
          most={several ? 1 : 2}
          measured={{ done: measuredSwaps.filter((s) => s.to !== undefined).length, of: swaps.length }}
          {tries}
          name={draftName}
          {trying}
          onCalculator={sel !== null && onCalc(sel.id)}
          {error}
          onopen={(k) => (open = open?.key === k ? null : opened(k))}
          onchange={setHeads}
          onswap={(s) => savedLasers && setHeads(changesFrom(s.lasers, draft) === 0 ? savedLasers : s.lasers)}
          ontry={setHeads}
          onrevert={revert}
          onsave={() => void save(sel?.id ?? null, draftName)}
          onsaveas={(n) => save(null, n)}
          ondelete={() => void remove()}
          onduplicate={() => void duplicate()}
          onuse={() => sel && void useLoadout(sel.id)}
        />
      {/key}
    </div>
  </div>
{/if}

<style>
  /* Wide: three columns, each scrolling for itself and ending at the window's
     edge. Narrower: the loadouts and the parts under each other beside it. */
  .lo {
    flex: 1;
    display: grid;
    grid-template: minmax(0, 1fr) / 330px minmax(0, 1fr) 360px;
    gap: 0 32px;
    min-height: 0;
    margin-bottom: calc(-1 * var(--content-pad));
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  nav,
  .mid,
  .pane {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .grow {
    flex: 1;
  }
  .lo button {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
  }
  .lo button:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: -2px;
  }
  b,
  strong {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  .good {
    color: var(--success-text);
  }
  .warn {
    color: var(--warning-text);
  }
  .bad {
    color: var(--destructive-text);
  }

  nav {
    gap: 2px;
    padding-bottom: 20px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  .lo .ship {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px 10px;
    align-items: center;
    flex: none;
    padding: 12px 14px 10px;
    border-radius: 10px;
  }
  .lo .ship:hover {
    background: var(--secondary);
  }
  .lo .ship.on {
    background: var(--accent);
  }
  .ship > b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ship i {
    display: inline-flex;
    margin-left: 8px;
    vertical-align: -2px;
    color: var(--primary-text);
  }
  strong {
    min-height: 1.4em;
    font-size: 1.25rem;
    line-height: 1.4;
  }
  .fig {
    grid-column: 1 / -1;
    min-width: 0;
    min-height: 10px;
  }

  .name {
    width: calc(100% + 9px);
    margin-left: -9px;
    padding: 2px 8px;
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: none;
    font: 700 2.375rem / 1.1 var(--font-display);
    color: var(--text);
    text-overflow: ellipsis;
  }
  .name::placeholder {
    color: var(--text-faint);
  }
  .name:hover,
  .name:focus {
    border-color: var(--border);
    outline: none;
  }
  .waiting {
    padding-bottom: 22px;
  }
  /* As high as the chart and its scale, so a first laser moves nothing. */
  .blank {
    display: grid;
    place-content: center;
    flex: none;
    min-height: 258px;
  }
  /* Kept for a laser no blueprint makes, too. */
  .craft {
    flex: none;
    min-height: 55px;
  }
  .tries {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: none;
    height: 56px;
  }
  .bar {
    position: relative;
  }
  .bar small {
    position: absolute;
    inset: 0 auto 0 10px;
    line-height: 26px;
    color: var(--text-strong);
  }
  .weak {
    flex: none;
    min-height: 32px;
    margin: 0;
    padding-top: 12px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .under {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    padding-top: 26px;
  }
  .under > :global(section) {
    flex: 1;
  }
  @media (max-width: 1500px) {
    .lo {
      flex: none;
      grid-template: auto 1fr / 320px minmax(0, 1fr);
      gap: 20px 28px;
      margin-bottom: 0;
    }
    nav {
      grid-area: 1 / 1;
      max-height: 420px;
      padding: 0;
    }
    .pane {
      grid-area: 2 / 1;
      align-self: start;
    }
    .mid {
      grid-area: 1 / 2 / span 2;
    }
    .name {
      font-size: 1.75rem;
    }
  }
  @media (max-width: 900px) {
    .lo {
      grid-template: none / minmax(0, 1fr);
    }
    nav,
    .mid,
    .pane {
      grid-area: auto;
    }
  }
</style>
