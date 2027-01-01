<script lang="ts">
  // Who flies with you: on the left your ship and everyone's, each switched on
  // or off with what they add, in the middle what you crack together, on the
  // right the company that would do the most and what they fly. "Edit" turns
  // the page to one crew mate beside your ship: their parts, what each module
  // adds, and every option measured.
  //
  // Not everybody has to fire: a rock counts by the best any of the ships do on
  // it while the others hold fire (group.ts). Every set of ships that fires is
  // a solve of its own, so a group fills in, the one on show first.
  //
  // A crew loadout is a copy you keep yourself for now.
  import { onDestroy, untrack } from "svelte";
  import { Button, Placeholder, Select, Switch } from "@veelume/ui";
  import type { EvalView, LaserInputView, LoadoutView, MiningCatalogView } from "$lib/bindings";
  import BarLead from "$lib/components/BarLead.svelte";
  import { distinctHues } from "$lib/monogram";
  import {
    changesFrom,
    comfortKey,
    comfortOf,
    compareOnRock,
    cracksFor,
    deleteLoadout,
    flyTogether,
    miningStore,
    miningUi,
    removeSupport,
    saveLoadout,
    savedForm,
    wantComfort,
  } from "$lib/state/mining.svelte";
  import { choicesOf, craftPart, fittedWith, insteadOf, openPart, pickPart, type OpenPart } from "./choices";
  import ClassKey, { type KeyPart } from "./ClassKey.svelte";
  import { binsOf, comfortRows, scoresOf, toneOf, topOf, type ComfortFilter, type Scores } from "./comfort";
  import ComfortZone from "./ComfortZone.svelte";
  import CraftStrip from "./CraftStrip.svelte";
  import Face from "./Face.svelte";
  import { oreName } from "$lib/ores";
  import { fxOf, laserShort, moduleHue, moduleShort, namesOf, ownLasers, signed } from "./format";
  import { GROUP_FILLS, bestCompany, bestVolley, cleanOf, firingSets, groupComfort, listing, named, together, type Volley } from "./group";
  import Headline, { type BigFigure } from "./Headline.svelte";
  import LoadoutPane from "./LoadoutPane.svelte";
  import MeasureBar from "./MeasureBar.svelte";
  import OreTiles from "./OreTiles.svelte";
  import { rockLabel, spawningOres } from "./ores";
  import OutcomeBar from "./OutcomeBar.svelte";
  import PartOptions, { type PartRow } from "./PartOptions.svelte";
  import { target, withPart } from "./parts";
  import Pending from "./Pending.svelte";
  import type { Figures } from "./swaps";

  let { catalog, channel, loadout }: { catalog: MiningCatalogView; channel: string; loadout: LoadoutView } = $props();

  const NEW = "new";
  /** The big chart, and an option's. */
  const BIG = 236;
  const SMALL = 40;
  /** Everyone at once is worth a line up to this many. */
  const EVERYONE = 5;
  /** Rocks are asked in one go for about this many solves. */
  const ASK = 24;

  type Ships = LaserInputView[][];

  const names = $derived(namesOf(catalog));
  const mstate = $derived(miningStore.state);
  const saved = $derived(mstate?.saved ?? []);

  // ── Who flies ────────────────────────────────────────────────────────────
  const mine = $derived(saved.filter((s) => s.owner === null));
  const own = $derived(ownLasers(loadout));
  const based = $derived(mstate?.basedOn ?? null);
  /** Your ship here: the calculator's as it is there, or a saved one. */
  const shipId = $derived(mine.some((s) => s.id === miningUi.crewShip) ? miningUi.crewShip : based);
  const ship = $derived(mine.find((s) => s.id === shipId) ?? null);
  const you = $derived(ship && ship.id !== based ? ship.loadout.lasers : own);
  const shipName = $derived(ship?.name ?? "ship");

  const mates = $derived(
    saved.flatMap((s) => (s.owner === null ? [] : [{ id: s.id, owner: s.owner, name: s.name, lasers: s.loadout.lasers }])).sort((a, b) => a.owner.localeCompare(b.owner) || a.name.localeCompare(b.name)),
  );
  const mateOf = $derived(new Map(mates.map((m) => [m.id, m])));
  const hues = $derived.by(() => {
    const owners = [...new Set(mates.map((m) => m.owner))];
    const all = distinctHues(owners);
    return new Map(owners.map((o, i) => [o, all[i]]));
  });
  const aboard = $derived([...new Set(loadout.lasers.flatMap((l) => (l.crew ? [l.crew] : [])))]);
  const on = $derived.by(() => {
    const ids = new Set(miningUi.crewOn ?? aboard);
    return mates.filter((m) => ids.has(m.id)).map((m) => m.id);
  });
  /** The group with someone more or less; one person flies one ship. */
  const toggled = (id: string) =>
    on.includes(id)
      ? on.filter((x) => x !== id)
      : mates.filter((m) => m.id === id || (on.includes(m.id) && m.owner !== mateOf.get(id)?.owner)).map((m) => m.id);
  const fly = (ids: string[]) => (miningUi.crewOn = ids);
  const group = (ids: string[]): Ships => [you, ...ids.map((id) => mateOf.get(id)?.lasers ?? [])];
  const owners = (ids: string[]) => ids.map((id) => mateOf.get(id)?.owner ?? "?");

  // ── One crew mate and their try-out (page-local) ─────────────────────────
  let edit = $state("");
  let draft = $state.raw<LaserInputView[]>([]);
  let draftName = $state("");
  let draftOwner = $state("");
  let error = $state("");
  let open = $state.raw<OpenPart | null>(null);

  const sel = $derived(mateOf.get(edit) ?? null);
  const savedLasers = $derived(sel?.lasers ?? null);
  const trying = $derived(
    sel !== null && (changesFrom(sel.lasers, draft) > 0 || draftName.trim() !== sel.name || draftOwner.trim() !== sel.owner || sel.lasers.some((l, i) => l.who !== (draft[i]?.who ?? null))),
  );
  function startEdit(id: string) {
    const m = mateOf.get(id);
    edit = m ? id : "";
    open = null;
    error = "";
    draft = m?.lasers ?? [];
    draftName = m?.name ?? "";
    draftOwner = m?.owner ?? "";
  }
  function startNew() {
    startEdit("");
    edit = NEW;
    draftName = "Prospector";
    open = opened("L0");
  }
  // Someone deleted elsewhere is no longer edited.
  $effect(() => {
    if (edit && edit !== NEW && !sel) untrack(() => startEdit(""));
  });
  const opened = (key: string) => openPart(catalog, savedLasers, draft, key);
  function pick(id: string | null) {
    if (!open) return;
    draft = pickPart(catalog, open, id);
    open = { ...open, picked: id };
  }
  function craft(quality: number | null) {
    if (open) ({ lasers: draft, open } = craftPart(catalog, savedLasers, draft, open, quality));
  }
  const beside = (lasers: LaserInputView[]): Ships => (lasers.length ? [you, lasers] : [you]);
  const shown = $derived(edit ? beside(draft) : group(on));

  // ── Every rock that spawns ───────────────────────────────────────────────
  const onRock = $derived(miningUi.measure === "rock");
  const filter = $derived<ComfortFilter>({ ore: miningUi.measureOre, sys: miningUi.measureSys });
  const rows = $derived(miningStore.areas && miningStore.places ? comfortRows(miningStore.areas.areas, miningStore.places) : []);
  const oreLabel = $derived(miningUi.measureOre ? oreName(names.get(miningUi.measureOre) ?? "?") : "");
  const p100 = (v: number) => Math.round(v * 100);

  type Shares = Parameters<typeof scoresOf>[0];
  // Put together once per group, for as long as your ship's solve is the same;
  // the bars are worked out again where a chart is drawn, as they are large.
  const groups = new WeakMap<Uint16Array, Map<string, Shares>>();
  const scored = $derived.by(() => {
    const all = rows;
    const memo = new WeakMap<Shares, Map<string, Scores>>();
    return (shares: Shares, f: ComfortFilter): Scores => {
      let by = memo.get(shares);
      if (!by) memo.set(shares, (by = new Map()));
      const key = `${f.ore}|${f.sys}`;
      let s = by.get(key);
      if (!s) by.set(key, (s = scoresOf(shares, all, f)));
      return s;
    };
  });
  /** A group on every rock; undefined while it is measured, null when that failed. */
  function laid(ships: Ships) {
    const me = together([you]);
    const alone = cracksFor(channel, me);
    const rocks = comfortOf(channel, me);
    if (!alone || !rocks) return alone === null ? null : undefined;
    const sets = firingSets(ships.length).map((set) => cracksFor(channel, together(set.map((i) => ships[i]))));
    return sets.includes(undefined) ? undefined : groupComfort(rocks, alone, sets.filter((s) => !!s));
  }
  function sharesFor(ships: Ships): Shares | null | undefined {
    const alone = cracksFor(channel, together([you]));
    if (!alone) return alone;
    let by = groups.get(alone);
    if (!by) groups.set(alone, (by = new Map()));
    const key = comfortKey(channel, together(ships));
    const had = by.get(key);
    if (had) return had;
    const made = laid(ships);
    const shares = made && made.map(({ dist, classes }) => ({ dist, classes }));
    if (shares) by.set(key, shares);
    return shares;
  }
  function scoresFor(ships: Ships, f = filter): Scores | null | undefined {
    const shares = sharesFor(ships);
    return shares && rows.length ? scored(shares, f) : shares === null ? null : undefined;
  }
  const zoneOf = (ships: Ships): number[][] | null => {
    const c = laid(ships);
    return c ? binsOf(c, rows, filter) : null;
  };

  // ── The calculator's rock ────────────────────────────────────────────────
  const distance = $derived(own.find((l) => l.distanceM !== null)?.distanceM ?? null);
  /** Some of the ships on it, with its gadget and yours at your distance. */
  const setupOf = (ships: Ships, set: number[]): LoadoutView => {
    const all = together(set.map((i) => ships[i]));
    const yours = set[0] === 0 ? ships[0].length : 0;
    return { ...all, gadget: loadout.gadget, lasers: all.lasers.map((l, i) => (i < yours ? { ...l, distanceM: distance } : l)) };
  };
  const rockAt = $derived(miningStore.rockKey ? JSON.stringify([channel, miningStore.rockKey]) : "");
  let outcomes = $state.raw<{ at: string; by: Map<string, EvalView | null> }>({ at: "", by: new Map() });
  const outcomeOf = (setup: LoadoutView) => (outcomes.at === rockAt ? outcomes.by.get(comfortKey("", setup)) : undefined);
  function volleyOf(ships: Ships): Volley | null | undefined {
    const tried = firingSets(ships.length).map((set) => ({ set, eval: outcomeOf(setupOf(ships, set)) }));
    if (tried.some((t) => t.eval === undefined)) return undefined;
    return bestVolley(tried.map((t) => ({ set: t.set, eval: t.eval ?? null })));
  }

  /** What some ships come to; undefined while it is measured, null when there
   *  is nothing to say. */
  function figuresOf(ships: Ships): Figures | null | undefined {
    if (onRock) {
      const v = volleyOf(ships);
      return v && { main: cleanOf(v.eval), second: p100(v.eval.difficulty?.overcharged ?? 0) };
    }
    const s = scoresFor(ships);
    return s ? (s.n ? { main: p100(s.everyday), second: p100(s.reach) } : null) : s;
  }
  /** To rank groups by: on one rock fewer overcharges are better, and where
   *  nobody breaks it, whoever comes closest. */
  function rankOf(ships: Ships): Figures | null | undefined {
    if (!onRock) return figuresOf(ships);
    const v = volleyOf(ships);
    return v && { main: cleanOf(v.eval), second: v.eval.difficulty ? -p100(v.eval.difficulty.overcharged) : v.eval.margin * 100 - 1000 };
  }

  // ── What is worked out ───────────────────────────────────────────────────
  const solo = $derived(figuresOf([you]));
  const cur = $derived(figuresOf(shown));
  const company = $derived(bestCompany(mates, solo?.main ?? 0, (ids) => (solo === undefined ? undefined : rankOf(group(ids)))));
  const everyone = $derived(mates.length > 3 && mates.length <= EVERYONE && hues.size === mates.length ? mates.map((m) => m.id) : null);
  const togetherAll = $derived(everyone ? figuresOf(group(everyone)) : null);

  const singles = $derived(new Map(mates.map((m) => [m.id, figuresOf([you, m.lasers])])));
  // By what they bring to your ship alone, so who is on moves nobody.
  const crew = $derived.by(() => {
    const at = (id: string) => singles.get(id);
    const known = mates.every((m) => at(m.id) !== undefined);
    return known ? [...mates].sort((a, b) => (at(b.id)?.main ?? -1) - (at(a.id)?.main ?? -1)) : mates;
  });
  const adds = (id: string): number | null => {
    const [now, other] = [figuresOf(group(on)), figuresOf(group(toggled(id)))];
    return now && other ? (on.includes(id) ? now.main - other.main : other.main - now.main) : null;
  };

  // The options of the open part, and what a module adds beside your ship.
  const options = $derived(edit && open ? choicesOf(catalog, savedLasers, open) : []);
  const optionRows = $derived(options.map((o) => ({ ...o, to: figuresOf(beside(o.lasers)) })));
  const fittedHeads = $derived(edit && open ? fittedWith(catalog, savedLasers, open) : null);
  const less = (i: number, s: number) => withPart(catalog, draft, `S${i}:${s}`, null);
  function moduleAdds(i: number, s: number): Figures | null | undefined {
    const [full, bare] = [figuresOf(beside(draft)), figuresOf(beside(less(i, s)))];
    if (!full || !bare) return full === null || bare === null ? null : undefined;
    return { main: full.main - bare.main, second: full.second - bare.second };
  }

  // ── Measuring, what is on show first ─────────────────────────────────────
  const asked = $derived.by<Ships[]>(() => {
    const everybody = mates.map((m) => [you, m.lasers]);
    const all = edit
      ? [[you], beside(draft), ...options.map((o) => beside(o.lasers)), ...draft.flatMap((l, i) => l.modules.map((_, s) => beside(less(i, s)))), ...(fittedHeads ? [beside(fittedHeads)] : []), ...everybody]
      : [[you], group(on), ...everybody, ...mates.map((m) => group(toggled(m.id))), ...company.asked.map(group), ...(everyone ? [group(everyone)] : [])];
    return you.length ? all.filter((ships) => ships.every((s) => s.length)) : [];
  });
  /** Every solve they take, once each. */
  const solves = $derived.by(() => {
    const out = new Map<string, LoadoutView>();
    for (const ships of asked)
      for (const set of firingSets(ships.length)) {
        const l = onRock ? setupOf(ships, set) : together(set.map((i) => ships[i]));
        out.set(comfortKey("", l), l);
      }
    return out;
  });
  const done = $derived([...solves.values()].filter((l) => (onRock ? outcomeOf(l) : cracksFor(channel, l)) !== undefined).length);
  $effect(() => {
    // Your ship alone comes first: its rocks are everyone's.
    const list = onRock ? [] : [...solves.values()].map((loadout, i) => ({ loadout, cracks: true, masses: i === 0 }));
    const c = channel;
    untrack(() => wantComfort(c, list));
  });
  onDestroy(() => wantComfort(channel, []));
  $effect(() => {
    if (!onRock || !rockAt) return;
    const at = rockAt;
    const missing = [...solves].filter(([, l]) => outcomeOf(l) === undefined).slice(0, ASK);
    if (!missing.length) return;
    let live = true;
    void compareOnRock(
      channel,
      missing.map(([, l]) => l),
    ).then((got) => {
      if (!live) return;
      const by = new Map(outcomes.at === at ? outcomes.by : []);
      missing.forEach(([key], i) => by.set(key, got?.[i] ?? null));
      outcomes = { at, by };
    });
    return () => (live = false);
  });

  // ── The middle ───────────────────────────────────────────────────────────
  const others = $derived(edit ? (draft.length ? [draftOwner.trim() || "them"] : []) : owners(on));
  const title = $derived(others.length ? named(others) : "You alone");
  const sub = $derived.by(() => {
    if (onRock) return rockLabel(miningStore.report?.rock.mass ?? null, miningStore.source?.rockType ?? null);
    return `Your ${shipName}${on.length ? ` and ${on.length} more ship${on.length === 1 ? "" : "s"}` : ""}`;
  });
  const scores = $derived(onRock ? null : scoresFor(shown));
  const zone = $derived(onRock ? null : zoneOf(shown));
  /** One scale for every chart: they are the same rocks. */
  const top = $derived.by(() => {
    const z = zone ?? (onRock ? null : zoneOf([you]));
    return z ? topOf(z) : 1;
  });
  const nothing = $derived(!onRock && scores?.n === 0);
  const key = $derived<KeyPart[]>(
    [
      { c: 1, label: "You alone" },
      { c: 2, label: others.length > 1 ? "With the others" : `With ${others[0] ?? ""}` },
      { c: 3, label: "Breaks, but not cleanly" },
      { c: 4, label: "Can't break" },
    ].map(({ c, label }) => ({ label, fill: GROUP_FILLS[c], share: scores?.mix[c] ?? 0 })),
  );
  const volley = $derived(onRock ? volleyOf(shown) : null);
  const alone = $derived(onRock ? volleyOf([you]) : null);
  const main = $derived<BigFigure>({
    value: cur ? `${cur.main}%` : "",
    tone: cur ? toneOf(cur.main) : "",
    diff: cur && solo ? cur.main - solo.main : 0,
    better: !!cur && !!solo && cur.main > solo.main,
    label: onRock ? "clean cracks" : `of ${oreLabel || "rocks"} you crack${others.length ? " together" : ""}`,
  });
  const second = $derived.by<BigFigure>(() => {
    if (onRock) {
      const m = volley?.eval.difficulty ? 1 : (volley?.eval.margin ?? 1);
      if (m > 0 && m < 1) return { value: `${(1 / m).toFixed(1)}×`, label: "your power needed" };
      return { value: cur ? `${cur.second}%` : "", label: "of tries overcharge" };
    }
    const diff = cur && solo ? cur.second - solo.second : 0;
    return { value: cur ? `${cur.second}%` : "", diff, better: diff > 0, label: "you can break at all" };
  });
  const cleanWords = (v: Volley | null | undefined) => (v ? (v.eval.difficulty ? `${cleanOf(v.eval)}% clean` : "can't break it") : "");
  const crews = $derived([
    { name: null, label: "You", ship: shipName, hue: undefined },
    ...(edit ? (draft.length ? [{ owner: draftOwner, name: draftName }] : []) : on.flatMap((id) => mateOf.get(id) ?? [])).map((m) => ({
      name: m.owner,
      label: m.owner || "Them",
      ship: m.name,
      hue: hues.get(m.owner),
    })),
  ]);

  const ores = $derived(spawningOres(miningStore.areas?.areas ?? [], names));
  const onOre = (ships: Ships, ore: string): number | null => {
    const s = scoresFor(ships, { ore, sys: miningUi.measureSys });
    return s?.n ? p100(s.everyday) : null;
  };
  // In your ship's order, so switching somebody on moves none of them.
  const tiles = $derived(
    onRock
      ? []
      : ores
          .map((o) => ({ ...o, v: onOre(shown, o.id), was: onOre([you], o.id) }))
          .map((o) => ({ ...o, diff: o.v !== null && o.was !== null ? o.v - o.was : 0 }))
          .sort((a, b) => (b.was ?? -1) - (a.was ?? -1)),
  );

  // ── The right ────────────────────────────────────────────────────────────
  const laserName = (id: string) => laserShort(names.get(id) ?? "Unknown laser");
  const chip = (id: string) => {
    const m = catalog.modules.find((x) => x.id === id);
    return m ? { name: moduleShort(m.name), hue: moduleHue(fxOf(m.modifiers, m.powerMultiplier)) } : { name: "Unknown module", hue: "var(--text-dim)" };
  };
  /** Who holds fire in a group on the rock. */
  const quiet = (ids: string[]) => {
    const v = onRock ? volleyOf(group(ids)) : null;
    const all = ["You", ...owners(ids)].filter((_, i) => v && !v.set.includes(i));
    return !all.length ? "" : `${listing(all)} ${all.length > 1 || all[0] === "You" ? "hold" : "holds"} fire`;
  };
  const sameIds = (a: string[], b: string[]) => a.length === b.length && a.every((x) => b.includes(x));

  // ── Onto the calculator ──────────────────────────────────────────────────
  /** Who holds fire there, as `flyTogether` takes it. */
  const holding = $derived(volley && !edit ? ["", ...on].filter((_, i) => !volley.set.includes(i)) : []);
  const parts = (ls: LaserInputView[]) => ls.map((l) => [l.laser, l.modules, l.quality ?? null]);
  const there = $derived.by(() => {
    if (shipId !== based || !sameIds(on, aboard)) return false;
    return on.every((id) => {
      const flown = loadout.lasers.filter((l) => l.crew === id);
      const quietNow = flown.every((l) => l.off);
      return JSON.stringify(parts(flown)) === JSON.stringify(parts(mateOf.get(id)?.lasers ?? [])) && (!volley || quietNow === holding.includes(id));
    }) && (!volley || !on.length || own.every((l) => l.off) === holding.includes(""));
  });

  // ── Saving a crew mate ───────────────────────────────────────────────────
  async function save(id: string | null, name: string) {
    const owner = draftOwner.trim();
    if (!owner) return (error = "Whose loadout is it?");
    error = (await saveLoadout(id, name, owner, savedForm(draft))) ?? "";
    if (error) return error;
    const made = mates.find((m) => m.owner === owner && m.name.toLowerCase() === name.trim().toLowerCase());
    if (!made) return null;
    if (id === null && !on.includes(made.id)) fly(toggled(made.id));
    startEdit(made.id);
    return null;
  }
  async function duplicate() {
    if (!sel) return;
    const { owner, lasers } = sel;
    const name = `${sel.name} copy`;
    error = (await saveLoadout(null, name, owner, savedForm(lasers))) ?? "";
    const made = mates.find((m) => m.owner === owner && m.name === name);
    if (made) startEdit(made.id);
  }
  async function remove() {
    if (!sel) return;
    const { id, owner } = sel;
    if (aboard.includes(id)) await removeSupport(id, owner);
    await deleteLoadout(id);
    startEdit("");
  }
</script>

<BarLead>
  <MeasureBar {catalog} cracks={(ore) => onOre(shown, ore)} onchange={() => (open = null)} />
  <span class="grow"></span>
  <Button variant="secondary" onclick={startNew}>New crew mate</Button>
</BarLead>

{#snippet optionFigure(r: PartRow)}
  {@const lasers = options.find((o) => o.id === r.id)?.lasers ?? []}
  {@const z = onRock || !lasers.length ? null : zoneOf(beside(lasers))}
  {@const v = onRock && lasers.length ? volleyOf(beside(lasers)) : null}
  {#if z}
    <ComfortZone bins={z} {top} height={SMALL} fills={GROUP_FILLS} />
  {:else if v}
    <OutcomeBar d={v.eval.difficulty} height={10} />
  {:else if r.to !== null}
    <Pending height={SMALL} />
  {/if}
{/snippet}
{#snippet craftStrip()}
  {#if open && target(open.key).laser}<div class="craft"><CraftStrip {catalog} head={draft[target(open.key).head] ?? null} onchange={craft} /></div>{/if}
{/snippet}

{#if !mates.length && !edit}
  <Placeholder>Keep your crew's loadouts here to see what you crack together. Start with a new crew mate.</Placeholder>
{:else if onRock && !miningStore.rockKey}
  <Placeholder>There is no rock on the calculator. Read, type or roll one to measure on it.</Placeholder>
{:else}
  <div class="crew">
    <nav aria-label="Who is flying">
      <div class="cap"><h3>{edit ? "Your crew" : "Who is flying"}</h3><small class:wide={!!edit}>{edit ? "with you" : "adds"}</small></div>
      <div class="you">
        <Face name={null} />
        <Select label="Your ship" options={mine.map((s) => ({ value: s.id, label: s.name }))} value={shipId ?? ""} placeholder="Not saved" onchange={(id) => (miningUi.crewShip = id)} />
      </div>
      {#each crew as m (m.id)}
        {@const flies = on.includes(m.id)}
        {@const fig = edit ? (singles.get(m.id)?.main ?? null) : adds(m.id)}
        <div class="mate" class:on={edit ? m.id === edit : flies} class:off={!edit && !flies} class:edit={!!edit}>
          <button
            type="button"
            tabindex={edit ? 0 : -1}
            aria-pressed={edit ? m.id === edit : flies}
            onclick={() => (edit ? startEdit(m.id) : fly(toggled(m.id)))}
          >
            <Face name={m.owner} hue={hues.get(m.owner)} />
            <span class="n"><b>{m.owner}</b><small>{m.name}</small></span>
            <strong class={edit ? (fig === null ? "" : toneOf(fig)) : fig !== null && fig > 0 ? "good" : fig !== null && fig < 0 ? "bad" : "none"}
              >{fig === null ? "" : edit ? `${fig}%` : fig ? signed(fig) : "0"}</strong
            >
          </button>
          {#if !edit}<Switch checked={flies} label="{m.owner} flies with you" onchange={() => fly(toggled(m.id))} />{/if}
        </div>
      {/each}
    </nav>

    <section class="mid" aria-label={edit ? draftOwner || "New crew mate" : title}>
      <Headline {main} {second}>
        {#if edit}
          <input class="name" bind:value={draftOwner} placeholder="Who is it?" aria-label="Player" />
          <p class="sub"><input class="loadout" bind:value={draftName} placeholder="Loadout" aria-label="Loadout name" />beside your {shipName}</p>
        {:else}
          <h2 class="name">{title}</h2>
          <p class="sub">{sub}</p>
        {/if}
      </Headline>

      {#if !you.length}
        <div class="blank"><Placeholder>Your ship has no laser yet. Pick one on the calculator.</Placeholder></div>
      {:else if nothing}
        <div class="blank"><Placeholder>No {oreLabel} in {miningUi.measureSys}.</Placeholder></div>
      {:else if onRock}
        <div class="bars">
          <div><small>You alone{alone ? `: ${cleanWords(alone)}` : ""}</small><OutcomeBar d={alone?.eval.difficulty ?? null} height={34} /></div>
          {#if others.length}<div><small>{title}{volley ? `: ${cleanWords(volley)}` : ""}</small><OutcomeBar d={volley?.eval.difficulty ?? null} height={34} /></div>{/if}
        </div>
      {:else if zone}
        <ComfortZone bins={zone} {top} height={BIG} axis fills={GROUP_FILLS} />
        <ClassKey parts={key} />
      {:else}
        <div class="waiting"><Pending height={BIG} label="Measuring" /></div>
        <ClassKey parts={[]} />
      {/if}

      <div class="under">
        {#if edit && open}
          {#key open.key}
            <PartOptions
              title={target(open.key).laser ? "Laser" : "Module"}
              instead={insteadOf(names, savedLasers, open)}
              rows={optionRows}
              now={fittedHeads ? (figuresOf(beside(fittedHeads)) ?? null) : null}
              picked={open.picked}
              words={onRock ? { main: "clean cracks", second: "overcharged" } : { main: "you crack", second: "can break" }}
              fewer={onRock}
              figure={optionFigure}
              extra={craftStrip}
              onpick={pick}
              onclose={() => (open = null)}
            />
          {/key}
        {:else if onRock}
          <h3>Who fires</h3>
          <div class="fire">
            {#each crews as c, i (i)}
              {@const fires = volley?.set.includes(i) ?? false}
              <div class="gun" class:holds={!fires}>
                <Face name={c.name} hue={c.hue} />
                <span class="n"><b>{c.label}</b><small>{c.ship}</small></span>
                <b class:good={fires} class:none={!fires}>{volley ? (fires ? "Fires" : "Holds fire") : ""}</b>
              </div>
            {/each}
          </div>
        {:else}
          <OreTiles {tiles} />
        {/if}
      </div>
    </section>

    <div class="pane" class:edit={!!edit}>
      {#if edit}
        {#key edit}
          <LoadoutPane
            {catalog}
            lasers={draft}
            saved={savedLasers}
            open={open?.key ?? ""}
            words={onRock ? { main: "clean cracks", second: "overcharged" } : { main: "you crack", second: "can break" }}
            fewer={onRock}
            now={sel ? singles.get(sel.id) : null}
            adds={moduleAdds}
            first={draftOwner || "Head 1"}
            name={draftName}
            {trying}
            {error}
            onopen={(k) => (open = open?.key === k ? null : opened(k))}
            onchange={(next) => {
              draft = next;
              open = null;
            }}
            onrevert={() => startEdit(sel?.id ?? "")}
            onsave={() => void save(sel?.id ?? null, draftName)}
            onsaveas={(n) => save(null, n)}
            ondelete={() => void remove()}
            onduplicate={() => void duplicate()}
            onleave={() => startEdit("")}
          />
        {/key}
      {:else}
        <div class="in">
          <div class="cap"><h3>Best company for you</h3>{#if done < solves.size}<small role="status">{done} of {solves.size} measured</small>{/if}</div>
          {#each company.best as c (c.ids.join())}
            {@const picked = sameIds(c.ids, on)}
            {@const hold = quiet(c.ids)}
            <button type="button" class="best" class:on={picked} aria-pressed={picked} onclick={() => fly(c.ids)}>
              <span class="faces">{#each c.ids as id (id)}<Face name={mateOf.get(id)?.owner ?? "?"} hue={hues.get(mateOf.get(id)?.owner ?? "")} size={30} />{/each}</span>
              <b>{listing(owners(c.ids))}</b>
              <strong class="good">{c.to.main}%</strong>
              <span class="to"><u style:width="{solo?.main ?? 0}%"></u><s style:width="{c.to.main - (solo?.main ?? 0)}%"></s></span>
              {#if hold}<small>{hold}</small>{/if}
            </button>
          {/each}
          {#if !company.done && you.length}
            <div class="wait"><Pending height={68} /></div>
          {:else if !company.best.length}
            <p>Nobody makes it clearly better.</p>
          {/if}
          {#if togetherAll}<p>Everyone together: {togetherAll.main}%</p>{/if}

          <div class="cap ships"><h3>Their ships</h3></div>
          {#each [...crew].sort((a, b) => Number(on.includes(b.id)) - Number(on.includes(a.id))) as m (m.id)}
            <article aria-label="{m.owner}'s ship">
              <header><b>{m.owner}</b><small>{m.name}</small><button type="button" class="link" aria-label="Edit {m.owner}'s loadout" onclick={() => startEdit(m.id)}>Edit</button></header>
              {#if on.includes(m.id)}
                {#each m.lasers as l, i (i)}
                  <div class="laser">
                    <span>{laserName(l.laser)}</span>
                    {#each l.modules.filter(Boolean) as id, k (k)}{@const c = chip(id)}<span class="chip" style:--hue={c.hue}>{c.name}</span>{/each}
                  </div>
                {/each}
              {/if}
            </article>
          {/each}
        </div>
        <footer>
          {#if there}
            <Button variant="secondary" href="/mining">Open Calculator</Button>
          {:else}
            <Button disabled={!you.length} onclick={() => void flyTogether(shipId, on, holding)}
              >{on.length === 0 ? "Fly alone" : on.length === 1 ? `Bring ${owners(on)[0]} along` : "Bring them along"}</Button
            >
          {/if}
        </footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  /* Wide: three columns, each scrolling for itself and ending at the window's
     edge. Narrower: who flies and the ships under each other beside it. */
  .crew {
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
  b,
  strong {
    font-weight: var(--weight-semibold);
  }
  small {
    font-size: 0.75rem;
    color: var(--text-dim);
  }
  strong {
    min-height: 1.4em;
    font-size: 1.25rem;
    line-height: 1.4;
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
  .none {
    color: var(--text-dim);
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

  nav {
    gap: 2px;
    padding-bottom: 20px;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  .cap {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex: none;
    padding: 6px 0 8px;
  }
  /* Over the figures, which stand before the switches. */
  nav .cap small {
    padding-right: 62px;
  }
  nav .cap small.wide {
    padding-right: 14px;
  }
  .you {
    display: grid;
    grid-template-columns: 34px minmax(0, 1fr);
    gap: 12px;
    align-items: center;
    flex: none;
    margin-bottom: 10px;
    padding: 11px 14px;
    border-radius: 10px;
    background: var(--card);
  }
  .you > :global(:last-child) {
    width: 100%;
  }
  .mate {
    display: flex;
    align-items: center;
    flex: none;
    padding-right: 14px;
    border-radius: 10px;
  }
  .mate.edit {
    padding-right: 0;
  }
  .mate button {
    display: grid;
    grid-template-columns: 34px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: center;
    flex: 1;
    min-width: 0;
    padding: 9px 12px 9px 14px;
  }
  .mate.edit button {
    padding-right: 14px;
    border-radius: 10px;
  }
  .mate:hover {
    background: var(--secondary);
  }
  .mate.on {
    background: var(--card);
  }
  .mate.on:hover {
    background: var(--secondary-hover);
  }
  .mate.edit.on {
    background: var(--accent);
  }
  .off button > :global(:first-child) {
    opacity: 0.5;
  }
  .off b,
  .off strong {
    color: var(--text-dim);
  }

  .name {
    width: 100%;
    margin: 0;
    overflow: hidden;
    font: 700 2.375rem / 1.1 var(--font-display);
    color: var(--text);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    display: flex;
    align-items: center;
    height: 22px;
    margin-top: 4px;
    color: var(--text-dim);
    white-space: nowrap;
  }
  input {
    border: 1px solid transparent;
    border-radius: var(--radius);
    background: none;
    text-overflow: ellipsis;
  }
  input::placeholder {
    color: var(--text-faint);
  }
  input:hover,
  input:focus {
    border-color: var(--border);
    outline: none;
  }
  input.name {
    width: calc(100% + 9px);
    margin-left: -9px;
    padding: 0 8px;
  }
  .loadout {
    field-sizing: content;
    min-width: 3ch;
    max-width: 60%;
    height: 22px;
    margin: 0 0 0 -7px;
    padding: 0 6px;
    font: inherit;
    color: var(--text);
  }
  .waiting {
    padding-bottom: 22px;
  }
  /* As high as the chart with its scale and key, so nothing moves. */
  .blank {
    display: grid;
    place-content: center;
    flex: none;
    min-height: 290px;
  }
  .craft {
    flex: none;
    min-height: 55px;
  }
  .bars {
    display: flex;
    flex-direction: column;
    gap: 14px;
    flex: none;
    min-height: 130px;
  }
  .bars small {
    display: block;
    min-height: 1.4em;
    margin-bottom: 4px;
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
  .under h3 {
    padding-bottom: 12px;
  }
  .fire {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 8px;
  }
  .gun {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 62px;
    padding: 0 14px;
    border-radius: 10px;
    background: var(--card);
  }
  .gun .n {
    flex: 1;
  }
  .gun.holds {
    background: none;
    box-shadow: inset 0 0 0 1px var(--border);
  }

  /* Its caption stands where the other view's does. */
  .pane.edit {
    padding-top: 6px;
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
  .best {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: 8px 12px;
    align-items: center;
    width: 100%;
    margin-bottom: 8px;
    padding: 12px;
    border-radius: 10px;
    background: var(--card);
  }
  .best:hover {
    background: var(--secondary-hover);
  }
  .best.on {
    background: var(--accent);
  }
  .best b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .best small {
    grid-column: 1 / -1;
  }
  .faces {
    display: flex;
  }
  .faces > :global(:not(:first-child)) {
    margin-left: -8px;
  }
  .to {
    grid-column: 1 / -1;
    display: flex;
    height: 6px;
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
  .wait {
    margin-bottom: 8px;
  }
  .in > p {
    padding: 0 12px 8px;
    color: var(--text-dim);
  }
  .cap.ships {
    padding-top: 20px;
  }
  article {
    margin-bottom: 8px;
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--card);
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 10px;
    height: 24px;
  }
  header small {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .link {
    padding: 2px 4px;
    border-radius: 4px;
    font-size: 0.75rem;
    color: var(--primary-text);
  }
  .link:hover {
    text-decoration: underline;
  }
  .laser {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    font-size: 0.8125rem;
  }
  .laser > span:first-child {
    flex: 1;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    height: 24px;
    padding: 0 9px;
    border-radius: 5px;
    font-size: 0.75rem;
    font-weight: 500;
    white-space: nowrap;
    color: color-mix(in oklab, var(--hue) 70%, var(--foreground));
    background: color-mix(in oklab, var(--hue) 18%, var(--background));
  }
  footer {
    display: flex;
    justify-content: flex-end;
    flex: none;
    padding: 14px 0 24px;
  }
  @media (max-width: 1500px) {
    .crew {
      flex: none;
      grid-template: auto 1fr / 320px minmax(0, 1fr);
      gap: 20px 28px;
      margin-bottom: 0;
    }
    nav {
      grid-area: 1 / 1;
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
    .in {
      margin-right: 0;
      padding-right: 0;
      scrollbar-gutter: auto;
    }
    /* Where the page scrolls as a whole, the button stays in view. */
    footer {
      position: sticky;
      bottom: calc(-1 * var(--content-pad));
      padding-bottom: 14px;
      background: var(--bg);
    }
  }
  @media (max-width: 900px) {
    .crew {
      grid-template: none / minmax(0, 1fr);
    }
    nav,
    .mid,
    .pane {
      grid-area: auto;
    }
  }
</style>
