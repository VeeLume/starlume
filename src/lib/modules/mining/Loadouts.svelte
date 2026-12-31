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
  import { Button, Placeholder, Select, type SelectOption } from "@veelume/ui";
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
  import { BIN_HUES, STACK, binsOf, comfortRows, scoresOf, topOf, type ComfortFilter, type Scores } from "./comfort";
  import ComfortZone from "./ComfortZone.svelte";
  import CraftStrip from "./CraftStrip.svelte";
  import { CLASSES, int, laserShort, moduleShort, namesOf, oreName, ownLasers, signed } from "./format";
  import LoadoutPane, { type SwapList, type Try } from "./LoadoutPane.svelte";
  import OreCube from "./OreCube.svelte";
  import { oreHue } from "./ores";
  import OutcomeBar from "./OutcomeBar.svelte";
  import PartOptions, { type PartRow } from "./PartOptions.svelte";
  import { target, withPart } from "./parts";
  import Pending from "./Pending.svelte";
  import { bestSwaps, crackingModules, plain, swapsOf, tryWords, withSpares, type Figures } from "./swaps";
  import { laserTip, moduleTip } from "./tips";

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
  /** The part whose options are open: the heads as they were then, so each pick
   *  goes in the same place, and the one picked last. */
  let open = $state.raw<{ key: string; from: LaserInputView[]; picked: string | null } | null>(null);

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
  function change(next: LaserInputView[]) {
    draft = next;
    open = null;
  }

  const partAt = (lasers: LaserInputView[], key: string): string | null => {
    const t = target(key);
    const l = lasers[t.head];
    return (t.laser ? l?.laser : l?.modules[t.slot]) || null;
  };
  const fromOf = (key: string) => {
    const t = target(key);
    return t.laser ? withSpares(catalog, savedLasers, draft, t.head) : draft;
  };
  const opened = (key: string) => ({ key, from: fromOf(key), picked: partAt(draft, key) });
  function pick(id: string | null) {
    if (!part) return;
    draft = withPart(catalog, part.from, part.key, id);
    open = { ...part, picked: id };
  }
  function craft(quality: number | null) {
    if (!part) return;
    const { head } = target(part.key);
    draft = draft.map((l, i) => (i === head ? { ...l, quality } : l));
    open = { ...part, from: fromOf(part.key) };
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
  const cracking = $derived(crackingModules(catalog));
  const cracks = $derived(new Set(cracking.map((m) => m.id)));
  const options = $derived.by(() => {
    if (!part) return [];
    const at = part;
    const t = target(at.key);
    const fitted = savedLasers?.[t.head] ? partAt(savedLasers, at.key) : undefined;
    const make = (id: string | null, name: string, what: string, tip: PartRow["tip"]) => {
      const lasers = withPart(catalog, at.from, at.key, id);
      const quality = t.laser ? (lasers[t.head]?.quality ?? null) : null;
      return { id, name, what: quality !== null ? `Crafted at ${quality}` : id === fitted ? "Fitted" : what, tip, lasers };
    };
    if (t.laser) {
      const size = catalog.lasers.find((l) => l.id === at.from[t.head]?.laser)?.size;
      return catalog.lasers
        .filter((l) => size === undefined || l.size === size)
        .map((l) =>
          make(l.id, laserShort(l.name), size === undefined ? `Size ${l.size}` : `${l.moduleSlots || "No"} module slot${l.moduleSlots === 1 ? "" : "s"}`, laserTip(l)),
        );
    }
    return [
      make(null, "Empty", "", null),
      ...[...cracking, ...catalog.modules.filter((m) => !cracks.has(m.id))].map((m) =>
        make(m.id, moduleShort(m.name), !cracks.has(m.id) ? "No effect on the crack" : m.active ? "Switched on by hand" : "", moduleTip(m)),
      ),
    ];
  });
  const optionRows = $derived(options.map((o) => ({ ...o, to: figuresOf(o.lasers) })));
  /** The heads with the part that is fitted there, which the options are read
   *  against; null on a head that is not saved. */
  const fittedHeads = $derived.by(() => {
    if (!part) return null;
    const { laser, head } = target(part.key);
    const was = savedLasers?.[head];
    if (!savedLasers || !was) return null;
    const fitted = withPart(catalog, part.from, part.key, partAt(savedLasers, part.key));
    return laser ? fitted.map((l, i) => (i === head ? { ...l, quality: was.quality ?? null } : l)) : fitted;
  });
  const instead = $derived.by(() => {
    if (!part || !savedLasers?.[target(part.key).head]) return "";
    const id = partAt(savedLasers, part.key);
    return id === null ? "an empty slot" : laserShort(moduleShort(names.get(id) ?? "Unknown part"));
  });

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
  const tone = (v: number) => (v >= 65 ? "good" : v >= 40 ? "warn" : "bad");
  const key = $derived.by(() => {
    if (onRock) {
      const d = outcome?.difficulty;
      if (!d) return [];
      return [
        { label: "Clean", hue: "var(--success)", share: d.controlled, grey: false },
        { label: "Overcharged", hue: "var(--destructive)", share: d.overcharged, grey: false },
        { label: "Out of time", hue: "var(--text-faint)", share: d.timedOut, grey: true },
      ];
    }
    return STACK.map((c) => {
      const { label } = CLASSES[c];
      return { label: label[0].toUpperCase() + label.slice(1), hue: BIN_HUES[c], share: scores?.mix[c] ?? 0, grey: c === 4 };
    });
  });
  const keyShown = $derived(key.filter((k) => p100(k.share)));
  /** Why the rock does not break. */
  const tooWeak = $derived.by(() => {
    if (!outcome || outcome.difficulty) return "";
    const m = outcome.margin;
    return m > 0 && m < 1 ? `Can't break it, that takes ${(1 / m).toFixed(1)} times the power` : "Can't break it";
  });

  const ores = $derived(
    [
      ...new Set(
        (miningStore.areas?.areas ?? []).flatMap((a) => a.rocks.filter((r) => r.rollable).flatMap((r) => r.ores.map((o) => o.element))),
      ),
    ]
      .map((id) => ({ id, name: oreName(names.get(id) ?? "?") }))
      .sort((a, b) => a.name.localeCompare(b.name)),
  );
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

  // ── The bar ──────────────────────────────────────────────────────────────
  const TONES = { good: "success", warn: "warning", bad: "destructive" } as const;
  /** How the picked loadout does there, so the menu says where it is worth a look. */
  const figureFor = (ore: string) => {
    const v = savedLasers && !onRock ? onOre(savedLasers, ore) : null;
    return v === null ? {} : { meter: v / 100, detail: `${v}%`, tone: TONES[tone(v)] };
  };
  const rockName = $derived.by(() => {
    const r = miningStore.report?.rock;
    const src = miningStore.source;
    return r ? `${src ? `${oreName(src.rockType)}, ` : ""}${int(r.mass)} t` : "";
  });
  const measureOptions = $derived<SelectOption[]>([
    { value: "all", label: "Every rock", ...figureFor("") },
    { value: "rock", label: "The calculator's rock", ...(rockName ? { detail: rockName } : {}) },
    ...ores.map((o) => ({ value: o.id, label: o.name, group: "One ore", ...figureFor(o.id) })),
  ]);
  function setMeasure(v: string) {
    open = null;
    miningUi.measure = v === "rock" ? "rock" : "all";
    miningUi.measureOre = v === "rock" || v === "all" ? "" : v;
  }
  const systemOptions = $derived([
    { value: "all", label: "All systems" },
    ...(miningStore.places ?? []).map((s) => ({ value: s.name, label: s.name })),
  ]);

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
  <Select label="Measured on" options={measureOptions} value={onRock ? "rock" : miningUi.measureOre || "all"} onchange={setMeasure} />
  {#if !onRock}
    <Select label="System" options={systemOptions} value={miningUi.measureSys} onchange={(v) => (miningUi.measureSys = v)} />
  {/if}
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
{#snippet diff(by: keyof Figures)}
  {@const d = partsChanged && cur && now ? cur[by] - now[by] : 0}
  {@const good = by === "second" && onRock ? d < 0 : d > 0}
  {#if d}<em class:good class:bad={!good}>{signed(d)}</em>{/if}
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
          <strong class={to ? tone(to.main) : ""}>{to ? `${to.main}%` : ""}</strong>
          <span class="fig">{@render small(s.loadout.lasers, SMALL)}</span>
        </button>
      {/each}
    </nav>

    <section class="mid" aria-label={draftName || "New loadout"}>
      <header>
        <input class="name" bind:value={draftName} placeholder="Name it" aria-label="Loadout name" />
        <div class="big">
          <span><b class={cur ? tone(cur.main) : ""}>{cur ? `${cur.main}%` : ""}</b>{@render diff("main")}</span>
          <small>{onRock ? "clean cracks" : `of ${oreLabel || "rocks"} you crack`}</small>
        </div>
        <div class="big two">
          <span><b>{cur ? `${cur.second}%` : ""}</b>{@render diff("second")}</span>
          <small>{onRock ? "of tries overcharge" : "you can break at all"}</small>
        </div>
      </header>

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
      <p class="key">
        {#if tooWeak}<span>{tooWeak}</span>{/if}
        {#each keyShown as k (k.label)}<span><i class:grey={k.grey} style:--hue={k.hue}></i>{k.label}<b>{p100(k.share)}%</b></span>{/each}
      </p>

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
          <div class="ores">
            {#each tiles as o (o.id)}
              <button
                type="button"
                class="ore"
                class:on={o.id === miningUi.measureOre}
                aria-pressed={o.id === miningUi.measureOre}
                style:--share="{(o.v ?? 0) * 0.42}%"
                onclick={() => (miningUi.measureOre = o.id === miningUi.measureOre ? "" : o.id)}
              >
                <OreCube hue={oreHue(o.name)} size={18} />
                <span>{o.name}</span>
                {#if o.diff}<small class:good={o.diff > 0} class:bad={o.diff < 0}>{signed(o.diff)}</small>{/if}
                <b>{o.v === null ? "" : `${o.v}%`}</b>
              </button>
            {/each}
          </div>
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
          onchange={change}
          onswap={(s) => savedLasers && change(changesFrom(s.lasers, draft) === 0 ? savedLasers : s.lasers)}
          ontry={change}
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

  header {
    display: flex;
    align-items: flex-end;
    gap: 36px;
    flex: none;
    padding: 8px 0 22px;
  }
  .name {
    flex: 1;
    min-width: 0;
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
  .big {
    flex: none;
    white-space: nowrap;
  }
  .big span {
    display: flex;
    align-items: baseline;
    min-height: 46px;
  }
  .big b {
    font-size: 2.875rem;
    line-height: 46px;
    letter-spacing: -0.02em;
  }
  .big.two span {
    align-items: flex-end;
  }
  .big.two b {
    font-size: 1.625rem;
    line-height: 34px;
    letter-spacing: 0;
  }
  .big.two em {
    line-height: 30px;
  }
  .big em {
    margin-left: 8px;
    font-style: normal;
    font-weight: var(--weight-semibold);
  }
  .big small {
    display: block;
    margin-top: 6px;
    font-size: 0.8125rem;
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
  .key {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    flex: none;
    min-height: 32px;
    margin: 0;
    padding-top: 12px;
    font-size: 0.8125rem;
    color: var(--text-dim);
  }
  .key span {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .key b {
    color: var(--text);
  }
  .key i {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--hue) 78%, transparent);
  }
  .key i.grey {
    background: color-mix(in srgb, var(--hue) 45%, transparent);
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
  .ores {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(186px, 1fr));
    gap: 8px;
    padding-bottom: 20px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  .lo .ore {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 46px;
    padding: 0 10px;
    border-radius: 8px;
    background: color-mix(in oklab, var(--success) var(--share), var(--card));
  }
  .lo .ore:hover {
    box-shadow: inset 0 0 0 1px var(--ring);
  }
  .lo .ore.on {
    box-shadow: inset 0 0 0 2px var(--primary);
  }
  .ore span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }
  .ore small {
    font-weight: var(--weight-semibold);
  }
  .ore small.good {
    color: var(--success-text);
  }
  .ore small.bad {
    color: var(--destructive-text);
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
    header {
      gap: 24px;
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
    header {
      flex-wrap: wrap;
    }
    .name {
      flex-basis: 100%;
    }
  }
</style>
