<script lang="ts">
  // Plans: the goals you set and what is left to do for them (design pass 5
  // on the Starlume Design canvas; decision 'One unified plan', 2026-10-21).
  // The page leads with actions: the plan in view with its stages, a next
  // session to fly, then the open steps. Every step, stage and figure is
  // derived Rust-side from what the account holds; nothing is ticked here.
  // A plan is a saved loadout, one craft, or a project: a named group of
  // crafts served as one plan (Hearth's projects). The order of the list is
  // who the ledger serves first. A bookmark (a parked plan, decision
  // 01a2017f) waits under Bookmarks: it keeps its place in the order and
  // reserves nothing. A craft's minimum quality is set per material, at the
  // qualities that material comes in ($lib/quality). `?tab=` and `?plan=`
  // open a tab on a plan: Plan and Bookmark elsewhere link here.
  // Which plan is in view and which session choice is open are page-local.
  import { sentence } from "$lib/text";
  import Pill from "$lib/components/Pill.svelte";
  import { onMount, untrack } from "svelte";
  import { flip } from "svelte/animate";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { Figure, Figures, Tag, Button, ConfirmDialog, Dialog, Picker } from "@veelume/ui";
  import { ArrowRight, ArrowUpRight, Bookmark, GripVertical, Pencil, Plus, Target, Trash2 } from "lucide-svelte";
  import type { BlueprintRowView, PartChoice, PartSource, PlanBoard, PlanCraft, PlanSlot, RepFilter, StepKind, TrackKind } from "$lib/bindings";
  import NoGameData from "$lib/components/catalog/NoGameData.svelte";
  import NowCard from "$lib/components/NowCard.svelte";
  import PlanGlyph, { type GlyphShape } from "$lib/modules/plans/PlanGlyph.svelte";
  import { KIND_TEXT, KIND_TONE, TRACKS, ago, amount, focusView, ledgerBars, stepFigure, type Focus } from "$lib/modules/plans/model";
  import { snapUp, stopsOf } from "$lib/quality";
  import { whenAsked } from "$lib/search/open.svelte";
  import { getBlueprints } from "$lib/state/catalog.svelte";
  import { loadMarks } from "$lib/state/crafting.svelte";
  import { dataStore, ensureChannel } from "$lib/state/data.svelte";
  import {
    addLoadoutPlan,
    addProject,
    loadBoard,
    loadChoices,
    loadPlans,
    movePlan,
    parkPlan,
    planCraft,
    plansStore,
    removeCraft,
    removePlan,
    renamePlan,
    setItemPlan,
    setPartSource,
    setPlanNotes,
    setPrefer,
    updateCraft,
    watchPlans,
  } from "$lib/state/plans.svelte";
  import { settingsStore } from "$lib/state/settings.svelte";
  import { openShip, shipsUi } from "$lib/state/ships.svelte";

  let ready = $state(false);
  let now = $state(Date.now());
  type Tab = "active" | "bookmarks" | "done";
  const TABS: [Tab, string][] = [
    ["active", "Active"],
    ["bookmarks", "Bookmarks"],
    ["done", "Done"],
  ];
  const asked = page.url.searchParams.get("tab");
  let tab = $state<Tab>(asked === "bookmarks" || asked === "done" ? asked : "active");
  let picked = $state<string | null>(page.url.searchParams.get("plan"));
  /** What the session is for: a kind of work across your plans, or one
   *  plan to get ready; `null`: the kind of work the board suggests. */
  /** A link's plan (`?plan=` on the Active tab) opens as the focus. */
  const linked = asked !== "bookmarks" && asked !== "done" ? page.url.searchParams.get("plan") : null;
  let focus = $state<Focus | null>(linked ? { kind: "plan", plan: linked } : null);
  whenAsked((address) => {
    const [to, plan] = [address.get("tab"), address.get("plan")];
    tab = to === "bookmarks" || to === "done" ? to : "active";
    picked = plan;
    if (plan && tab === "active") focus = { kind: "plan", plan };
  });
  let adding = $state(false);
  /** The project a craft is being picked for. */
  let addingTo = $state<PlanBoard | null>(null);
  let removing = $state<PlanBoard | null>(null);
  /** The right column's panel: where parts come from, or the materials. */
  let sideTab = $state<"parts" | "materials">("parts");
  /** The focused plan's name is being edited. */
  let renaming = $state(false);

  /** Keep a typed name; the goal's own name, or nothing, keeps the plan
   *  named after its goal. */
  function rename(d: PlanBoard, raw: string) {
    if (!renaming) return;
    renaming = false;
    const next = raw.trim();
    const own = plansStore.plans?.find((p) => p.id === d.id)?.name ?? "";
    const value = next === d.name && !own ? "" : next;
    if (value !== own) void renamePlan(d.id, value);
  }
  let blueprints = $state<BlueprintRowView[]>([]);

  const channel = $derived(dataStore.channel);
  const board = $derived(plansStore.board(channel));

  onMount(() => {
    const stop = watchPlans(() => dataStore.channel);
    const tick = setInterval(() => (now = Date.now()), 60_000);
    void (async () => {
      await Promise.all([ensureChannel(), loadPlans(), loadMarks()]);
      ready = true;
    })();
    return () => {
      stop();
      clearInterval(tick);
    };
  });

  // A channel appears during a cook, and changes with the picker.
  $effect(() => {
    const c = channel;
    if (!c) return;
    // Only the channel re-runs this: the catalog cache `getBlueprints`
    // reads is replaced with every dataset that lands.
    untrack(() => {
      void loadBoard(c);
      void loadChoices(c);
      void getBlueprints(c).then((rows) => {
        if (typeof rows !== "string") blueprints = rows;
      });
    });
  });

  /** Ships, Crafting and My Items are modules of their own: no way there
   *  while one is off. */
  const on = (id: string) => settingsStore.current?.enabled_modules.includes(id) ?? false;

  /** Bookmarked or not, from the plans file: a move between Active and
   *  Bookmarks shows at once, before the board is derived again. */
  const parked = $derived(new Map((plansStore.plans ?? []).map((p) => [p.id, p.parked])));
  const tabOf = (p: PlanBoard): Tab => (p.done ? "done" : (parked.get(p.id) ?? p.parked) ? "bookmarks" : "active");
  /** The board's plans in the plans file's order: a move shows at once,
   *  before the board is derived again. */
  const ordered = $derived.by(() => {
    const rank = new Map((plansStore.plans ?? []).map((p, i) => [p.id, i]));
    return [...(board?.plans ?? [])].sort((a, b) => (rank.get(a.id) ?? 1e9) - (rank.get(b.id) ?? 1e9));
  });
  const shown = $derived.by(() => {
    const mine = ordered.filter((p) => tabOf(p) === tab);
    if (!live) return mine;
    const byId = new Map(mine.map((p) => [p.id, p]));
    return live.flatMap((id) => byId.get(id) ?? []);
  });
  const plan = $derived(shown.find((p) => p.id === picked) ?? shown[0] ?? null);
  /** The kinds of work the board has, in the card's order. */
  const tracksShown = $derived(TRACKS.filter((t) => board?.tracks.tracks.some((x) => x.kind === t.id)));
  /** The plans the card offers as a focus: the open ones. */
  const focusPlans = $derived((board?.plans ?? []).filter((p) => !p.done && !p.parked && !p.missing));
  const shownFocus = $derived<Focus>(
    focus ??
      (board?.tracks.next
        ? { kind: "activity", track: board.tracks.next }
        : { kind: "activity", track: tracksShown[0]?.id ?? "shopping" }),
  );
  /** The trips the focus flies: the board's for a kind of work, the
   *  plan's own for a plan. */
  const focusTracks = $derived(
    shownFocus.kind === "plan"
      ? (board?.planTracks.find((p) => p.plan === shownFocus.plan)?.tracks.tracks ?? [])
      : (board?.tracks.tracks ?? []),
  );
  const view = $derived(focusView(board?.steps ?? [], focusTracks, shownFocus, board?.from ?? ""));
  const names = $derived(new Map((board?.plans ?? []).map((p) => [p.id, p.name])));
  /** The plan the page shows the controls of: the focus when it is a
   *  plan; on Done, the one picked there. */
  const detail = $derived(
    tab !== "active"
      ? plan
      : shownFocus.kind === "plan"
        ? (board?.plans.find((p) => p.id === shownFocus.plan) ?? null)
        : null,
  );
  const target = $derived(board?.targets.find((t) => t.plan === detail?.id) ?? null);
  // Another plan in focus ends the edit; the same plan re-derived does not.
  const detailId = $derived(detail?.id ?? null);
  $effect(() => {
    void detailId;
    renaming = false;
  });
  /** A plan's name where room is short (the Focus pills, step tags,
   *  Items rows): your own name for it, else the ship or item
   *  without its maker ("Constellation Mk V Centaurus"). The full name is
   *  the tooltip. */
  function short(id: string): string {
    const p = board?.plans.find((x) => x.id === id);
    if (!p) return names.get(id) ?? id;
    const own = plansStore.plans?.find((x) => x.id === id)?.name;
    if (own) return own;
    if (p.kind !== "loadout") return p.kind === "project" ? p.name : p.title;
    const words = p.title.split(" ");
    return words.length > 1 ? words.slice(1).join(" ") : p.title;
  }
  const FOCUS_HUE: Record<TrackKind, string> = {
    shopping: "var(--hue-sky)",
    mining: "var(--hue-quality)",
    refining: "var(--hue-sky)",
    missions: "var(--hue-sand)",
    looting: "var(--hue-apricot)",
    crafting: "var(--hue-rose)",
  };
  /** The Items panel's sources: id, the Prefer label, a row's. */
  const SOURCES: [PartSource, string, string][] = [
    ["store", "Store", "Store"],
    ["market", "Player market", "Market"],
    ["craft", "Crafting", "Craft"],
    ["loot", "Looting", "Loot"],
  ];
  /** What a part's chosen source asks: the total for its count and where,
   *  the blueprint's state for a craft, the best odds and place for loot. */
  function partFigure(c: PartChoice): { value: string; detail: string } | null {
    const o = c.options.find((x) => x.source === c.chosen);
    if (!o) return c.mission ? { value: "mission", detail: c.mission } : null;
    if (o.price != null) return { value: `${Math.round(o.price * c.count).toLocaleString("en-US")} aUEC`, detail: o.detail };
    if (o.source === "loot") {
      // "4.0% at Ruin Station": the odds lead, the place is the detail.
      const cut = o.detail.indexOf(" at ");
      return cut < 0 ? { value: o.detail, detail: "" } : { value: o.detail.slice(0, cut), detail: o.detail.slice(cut + 4) };
    }
    return { value: "craft", detail: o.detail };
  }

  /** A rep step's missions in Contracts: its faction, open to you now (or
   *  opening at the step's rank), sorted by rep per minute. */
  /** A chain step's id (`chain:<mission>` or `chain:<mission>:<gate>`) as
   *  Contracts' `unlock` scope (`<mission>.<gate>`). */
  function unlockOf(id: string): string {
    const [, mission, gate = "0"] = id.split(":");
    return `${mission}.${gate}`;
  }

  function repLink(f: RepFilter): string {
    const q = new URLSearchParams({ faction: f.faction, sort: "repmin" });
    if (f.rank) q.set("rank", f.rank);
    else q.set("status", "open");
    return `/contracts?${q}`;
  }

  /** Picking a plan, in the list or on the card, makes it the focus. */
  function pickPlan(id: string) {
    picked = id;
    if (tab === "active") focus = { kind: "plan", plan: id };
  }

  // Drag to reorder (Active and Bookmarks): press anywhere on a row and
  // move; the rows slide under the pointer as you drag, so what you see is
  // the order you get, and the drop is kept at once (the list reads the
  // order from the plans file, not the re-derived board). The list, which
  // never moves, holds the pointer once a drag starts, so the drag follows
  // it anywhere and ends on release, even outside the window. A press that
  // does not move 4 px is a click. The grip takes the arrow keys.
  let dragging = $state<string | null>(null);
  /** The shown ids in their order while a drag runs. */
  let live = $state<string[] | null>(null);
  const sortable = $derived(tab !== "done");
  /** A press on a row that may become a drag. */
  let pressed: { id: string; y: number; pointer: number } | null = null;
  /** The click a drag's release makes is not a pick. */
  let swallow = false;

  function press(e: PointerEvent) {
    swallow = false;
    if (!sortable || e.button !== 0) return;
    const t = e.target as HTMLElement;
    // Buttons with their own job (Plan, Remove) and fields stay theirs.
    if (t.closest("input, textarea, a, .wide-act")) return;
    const row = t.closest<HTMLElement>("[data-row]");
    if (row?.dataset.row) pressed = { id: row.dataset.row, y: e.clientY, pointer: e.pointerId };
  }

  function move(e: PointerEvent) {
    const list = e.currentTarget as HTMLElement;
    if (!dragging) {
      if (!pressed || Math.abs(e.clientY - pressed.y) < 4) return;
      dragging = pressed.id;
      live = shown.map((p) => p.id);
      list.setPointerCapture(pressed.pointer);
    }
    // Released where no up event reached us: the drag is over.
    if (e.buttons === 0) {
      release();
      return;
    }
    // Where it goes: after every other row whose middle is above the pointer.
    let to = 0;
    for (const row of list.querySelectorAll<HTMLElement>("[data-row]")) {
      if (row.dataset.row === dragging) continue;
      const r = row.getBoundingClientRect();
      if (e.clientY > r.top + r.height / 2) to++;
    }
    const rest = live!.filter((x) => x !== dragging);
    const next = [...rest.slice(0, to), dragging, ...rest.slice(to)];
    if (next.some((x, i) => x !== live![i])) live = next;
  }

  function release() {
    pressed = null;
    if (!dragging) return;
    swallow = true;
    void drop();
  }

  /** The list's handlers, on the element that holds the pointer. */
  const listDrag = {
    onpointerdown: press,
    onpointermove: move,
    onpointerup: release,
    onpointercancel: release,
    onlostpointercapture: release,
    onclickcapture: (e: MouseEvent) => {
      if (!swallow) return;
      swallow = false;
      e.stopPropagation();
      e.preventDefault();
    },
  };

  async function drop() {
    const id = dragging;
    const order = live;
    dragging = null;
    if (!id || !order) {
      live = null;
      return;
    }
    const was = ordered.filter((p) => tabOf(p) === tab).map((p) => p.id);
    const at = order.indexOf(id);
    if (order.every((x, i) => x === was[i])) {
      live = null;
      return;
    }
    // Before the row that now follows it; at the end, before whatever
    // follows the list's last other row in the whole order.
    const before = order[at + 1] ?? nextAfter(order.filter((x) => x !== id).at(-1), id);
    await movePlan(id, before);
    live = null;
  }

  /** The plan after `id` in the whole order, skipping `skip`; null: the end. */
  function nextAfter(id: string | undefined, skip: string): string | null {
    const all = (plansStore.plans ?? []).map((p) => p.id).filter((x) => x !== skip);
    const at = id ? all.indexOf(id) : -1;
    return at >= 0 ? (all[at + 1] ?? null) : null;
  }

  const bars = $derived(ledgerBars(board?.ledger ?? []));
  const counts = $derived(
    Object.fromEntries(TABS.map(([id]) => [id, (board?.plans ?? []).filter((p) => tabOf(p) === id).length])) as Record<Tab, number>,
  );

  const PLAN_LOOK: Record<PlanBoard["kind"], { shape: GlyphShape; chip: string }> = {
    loadout: { shape: "ship", chip: "LOADOUT" },
    craft: { shape: "craft", chip: "CRAFT" },
    project: { shape: "blueprint", chip: "PROJECT" },
    rank: { shape: "mission", chip: "RANK" },
    mission: { shape: "mission", chip: "MISSION" },
    blueprint: { shape: "blueprint", chip: "BLUEPRINT" },
    item: { shape: "crate", chip: "ITEM" },
    unknown: { shape: "blueprint", chip: "PLAN" },
  };
  const STEP_SHAPE: Record<StepKind, GlyphShape> = {
    fit: "crate",
    buy: "crate",
    mine: "mine",
    refine: "mine",
    gather: "mine",
    craft: "craft",
    earn: "mission",
    find: "find",
    loot: "find",
    rep: "mission",
    run: "mission",
  };

  // What "New plan" offers: your bookmarks first, to take up, then your
  // saved loadouts not planned yet.
  type Offer = { key: string; label: string; detail: string; add: () => Promise<boolean> };
  const offers = $derived.by<Offer[]>(() => {
    const loadouts = plansStore.choices
      .filter((c) => !plansStore.loadoutOf(c.id))
      .map((c) => ({
        key: `loadout:${c.id}`,
        label: `${c.ship}, ${c.name}`,
        detail: "Saved loadout, to have fitted on the ship",
        add: () => addLoadoutPlan(c.id),
      }));
    const marks = (board?.plans ?? [])
      .filter((p) => p.parked && !p.done)
      .map((p) => ({
        key: `plan:${p.id}`,
        label: p.name,
        detail: `Bookmark, ${PLAN_LOOK[p.kind].chip.toLowerCase()}`,
        add: () => parkPlan(p.id, false),
      }));
    return [...marks, ...loadouts];
  });

  async function add(offer: Offer) {
    adding = false;
    if (!(await offer.add())) return;
    const [kind, id] = offer.key.split(/:(.*)/s);
    tab = "active";
    picked = kind === "plan" ? id : (plansStore.loadoutOf(id)?.id ?? null);
  }

  /** An item plan's item on the Items page, while that page shows. */
  const itemLink = $derived.by(() => {
    const goal = plansStore.plans?.find((p) => p.id === detail?.id)?.goal;
    return detail && !detail.missing && goal?.kind === "item" ? `/catalog?sel=${encodeURIComponent(goal.items[0])}` : null;
  });

  function open() {
    if (target?.ship && target.loadout) {
      openShip(target.ship);
      shipsUi.wanted = { ship: target.ship, id: target.loadout };
      void goto("/ships?tab=build");
    } else if (target?.family) {
      void goto(`/crafting?sel=${encodeURIComponent(target.family)}`);
    }
  }

  /** A typed whole number within `min..max`, or null when it is none. */
  function typed(raw: string, min: number, max: number): number | null {
    const value = Math.round(Number(raw));
    return raw.trim() === "" || !Number.isFinite(value) ? null : Math.min(max, Math.max(min, value));
  }

  const minimums = (c: PlanCraft) => c.slots.map((s) => s.min);

  function setCount(c: PlanCraft, raw: string) {
    const count = typed(raw, 1, 9999);
    if (detail && count != null) void updateCraft(detail.id, c.blueprint, count, minimums(c));
    return count ?? c.count;
  }



  /** What a slot's minimum can be set to, and where it stands now. */
  function slotChoice(s: PlanSlot) {
    const stops = stopsOf(s.bands, s.floor);
    return { stops, now: snapUp(stops, s.min) };
  }


  const slotAmount = (s: PlanSlot) => `${amount(s, s.amount)} ${s.bulk ? "SCU" : "pcs"}`;

  // What "Add a craft" offers a project: your bookmarked crafts it does
  // not have yet. Added, the craft leaves your bookmarks for the project.
  const craftOffers = $derived(
    (plansStore.plans ?? []).flatMap((p) => {
      const g = p.goal;
      if (!p.parked || g.kind !== "craft" || addingTo?.crafts.some((c) => c.blueprint === g.blueprint)) return [];
      const name = blueprints.find((b) => b.guid === g.blueprint)?.name ?? p.name;
      return [{ plan: p.id, guid: g.blueprint, count: g.count, slots: g.slots, name }];
    }),
  );

  async function addToProject(offer: (typeof craftOffers)[number]) {
    const project = addingTo;
    addingTo = null;
    if (project && (await planCraft(project.id, offer.guid, offer.count, offer.slots))) await removePlan(offer.plan);
  }

  async function newProject() {
    adding = false;
    const id = await addProject("New project");
    if (id) {
      tab = "active";
      picked = id;
    }
  }

  /** Move a plan one place up or down among the ones shown. */
  function shift(id: string, by: -1 | 1) {
    const at = shown.findIndex((p) => p.id === id);
    const before = by < 0 ? shown[at - 1] : shown[at + 2];
    if (at < 0 || (by < 0 && !before) || (by > 0 && at === shown.length - 1)) return;
    void movePlan(id, before?.id ?? nextAfter(shown.at(-1)?.id, id));
  }

  async function remove() {
    const gone = removing;
    removing = null;
    if (gone) await removePlan(gone.id);
  }
</script>

<!-- Leaving the window ends a drag where it stands. -->
<svelte:window onblur={release} />

{#snippet grip(p: PlanBoard, n: number)}
  {#if sortable}
    <button
      type="button"
      class="grip"
      data-tip="Drag the row to reorder it, or use the arrow keys here"
      aria-label="Move {p.name}: arrow up or down"
      onkeydown={(e) => {
        if (e.key === "ArrowUp" && n > 0) {
          e.preventDefault();
          shift(p.id, -1);
        } else if (e.key === "ArrowDown" && n < shown.length - 1) {
          e.preventDefault();
          shift(p.id, 1);
        }
      }}><GripVertical size={14} /></button
    >
  {/if}
{/snippet}

<!-- Bookmarks and Done: the list is the page (design pass 7). A bookmark
     has no steps and reserves nothing, so there is no session to show. -->
{#snippet planList()}
  <section class="panel wide-list">
    <h2 class="sec-h">
      {tab === "bookmarks" ? "Bookmarks" : "Done"}
      <span class="dim small sub">{tab === "bookmarks" ? "kept for later: no steps, nothing reserved" : "goals the game shows reached"}</span>
      <span class="grow"></span><span class="mono">{shown.length}</span>
    </h2>
    {#if shown.length === 0}
      <p class="dim none">
        {tab === "bookmarks"
          ? "Nothing bookmarked. The bookmark beside Plan, on Contracts, Crafting and Ships, keeps something here for later."
          : "Nothing done yet."}
      </p>
    {/if}
    <div data-list class:sorting={!!dragging} {...listDrag}>
    {#each shown as p, n (p.id)}
      {@const fig = p.tiles[0]}
      <div class="wide-row kind-{p.kind}" class:sel={p.id === detail?.id} class:lifted={dragging === p.id} data-row={p.id} animate:flip={{ duration: 140 }}>
        {@render grip(p, n)}
        <button type="button" class="wide-pick" aria-pressed={p.id === detail?.id} onclick={() => pickPlan(p.id)}>
          <span class="glyph"><PlanGlyph shape={PLAN_LOOK[p.kind].shape} /></span>
          <span class="wide-text"><b>{p.name}</b><small>{PLAN_LOOK[p.kind].chip.toLowerCase()}</small></span>
          {#if fig}<span class="wide-fig"><span class="mono">{fig.value}</span><small>{fig.label}</small></span>{/if}
        </button>
        <span class="wide-act">
          {#if tab === "bookmarks"}
            <Button onclick={() => void parkPlan(p.id, false)}><Target size={14} /> Plan</Button>
          {/if}
          <Button variant="ghost" onclick={() => (removing = p)}>Remove</Button>
        </span>
      </div>
    {/each}
    </div>
  </section>
{/snippet}

<!-- The plan in focus (pass 9): under the session card on Active, where
     This plan was on Bookmarks and Done. Its name is the heading (type to
     rename it), its next step and your note under it, and a craft's count
     and minimum quality per material in the band itself, so they are seen
     with the plan, not under the steps. -->
{#snippet band()}
  {@const d = detail!}
  {@const pct = Math.round(d.progress * 100)}
  <section class="band kind-{d.kind}" aria-label="The plan in focus">
    <div class="band-top">
      <span class="glyph lg"><PlanGlyph shape={PLAN_LOOK[d.kind].shape} /></span>
      <div class="band-title">
        <span class="kick">{PLAN_LOOK[d.kind].chip.toLowerCase()} plan{d.parked ? ", bookmarked" : ""}</span>
        <!-- The name is a heading; the pencil turns it into the app's
             field in the same box (Enter or leaving it keeps the name,
             Escape drops the change). -->
        <span class="band-name-row">
          {#if renaming}
            <!-- svelte-ignore a11y_autofocus -->
            <input
              class="input band-edit"
              value={d.name}
              placeholder={d.kind === "project" ? "Project" : "Name it"}
              aria-label="Name of this plan"
              autofocus
              onfocus={(e) => e.currentTarget.select()}
              onkeydown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
                else if (e.key === "Escape") renaming = false;
              }}
              onblur={(e) => rename(d, e.currentTarget.value)}
            />
          {:else}
            <h2 class="band-name" data-tip={d.name}>{d.name}</h2>
            <button type="button" class="tool pen" data-tip="Rename it" aria-label="Rename this plan" onclick={() => (renaming = true)}
              ><Pencil size={14} /></button
            >
          {/if}
        </span>
        <span class="band-prog"><span class="track"><i style:width="{pct}%"></i></span><span class="mono dim">{pct}%</span></span>
      </div>
      <div class="tools" role="group" aria-label="This plan">
        {#if !d.done && !d.missing}
          <button
            type="button"
            class="tool"
            data-tip={d.parked ? "Plan it: it reserves materials and parts again" : "Move it to your bookmarks: it reserves nothing"}
            aria-label={d.parked ? "Plan it" : "Move to bookmarks"}
            onclick={() => void parkPlan(d.id, !d.parked)}
            >{#if d.parked}<Target size={15} />{:else}<Bookmark size={15} />{/if}</button
          >
        {/if}
        {#if (target?.ship && on("ships")) || (target?.family && on("crafting"))}
          <button type="button" class="tool" data-tip={target.ship ? "Open the ship" : "Open the recipe"} aria-label={target.ship ? "Open the ship" : "Open the recipe"} onclick={open}
            ><ArrowUpRight size={15} /></button
          >
        {/if}
        {#if itemLink}
          <a class="tool" data-tip="Open the item" aria-label="Open the item" href={itemLink}><ArrowUpRight size={15} /></a>
        {/if}
        <button type="button" class="tool bad" data-tip="Remove the plan" aria-label="Remove the plan" onclick={() => (removing = d)}><Trash2 size={15} /></button>
      </div>
    </div>
    <div class="band-meta">
      <span class="next" class:waits={d.waiting}
        ><ArrowRight size={14} />{d.missing ? `${d.note}. Remove the plan, or bring its goal back.` : d.note}</span
      >
    </div>
    <!-- Your note: as many lines as you write, growing down; kept when
         the field loses focus. -->
    <div class="note-row">
      <Pencil size={13} />
      <textarea
        rows="1"
        value={d.notes}
        placeholder="Add a note"
        aria-label="Notes"
        data-tip="Your own words about this plan"
        onchange={(e) => void setPlanNotes(d.id, e.currentTarget.value)}
      ></textarea>
    </div>
    {#if d.item}
      {@const { count, have } = d.item}
      <div class="craft">
        <div class="craft-head">
          <!-- A bookmark counts nothing yet. -->
          {#if !d.parked}<span class="dim small">{have} of {count} owned</span>{/if}
          <span class="grow"></span>
          <span class="count">
            <span class="dim small">Count</span>
            <span class="stepper">
              <button type="button" aria-label="One less" disabled={count <= 1} onclick={() => void setItemPlan(d.id, count - 1)}>−</button>
              <b class="mono">{count}</b>
              <button type="button" aria-label="One more" onclick={() => void setItemPlan(d.id, count + 1)}>+</button>
            </span>
          </span>
        </div>
      </div>
    {/if}
    {#if d.kind === "project" || d.crafts.length > 0}
      {#if d.kind === "project"}
        <div class="band-sec">
          <span class="band-lab">Crafts in this project</span>
          <span class="grow"></span>
          <Button variant="secondary" onclick={() => (addingTo = d)}><Plus size={14} /> Add a craft</Button>
        </div>
      {/if}
      {#each d.crafts as c (c.blueprint)}
        <div class="craft" class:missing={c.missing}>
          <div class="craft-head">
            {#if d.kind === "project"}<b>{c.name}</b>{/if}
            <span class="dim small">{c.crafted} of {c.count} crafted</span>
            <span class="grow"></span>
            {#if !c.missing}
              <span class="count">
                <span class="dim small">Count</span>
                <span class="stepper">
                  <button type="button" aria-label="One less" disabled={c.count <= 1} onclick={() => setCount(c, String(c.count - 1))}>−</button>
                  <b class="mono">{c.count}</b>
                  <button type="button" aria-label="One more" onclick={() => setCount(c, String(c.count + 1))}>+</button>
                </span>
              </span>
              {#if d.kind === "project" && c.family && on("crafting")}
                <Button variant="ghost" href="/crafting?sel={encodeURIComponent(c.family)}">Recipe <ArrowUpRight size={14} /></Button>
              {/if}
            {/if}
            {#if d.kind === "project"}
              <Button variant="ghost" onclick={() => void removeCraft(d.id, c.blueprint)}>Take out</Button>
            {/if}
          </div>
          <div class="slots">
            {#each c.slots as s, i (i)}
              {@const choice = slotChoice(s)}
              <div class="slot" data-tip={s.moves.length ? `Moves ${s.moves.join(", ")}` : "Moves no stat"}>
                <span class="slot-mat"
                  ><i class:held={s.held} data-tip={s.held ? "Your stock covers it" : "Not covered by your stock"} role="img" aria-label={s.held ? "Your stock covers it" : "Not covered by your stock"}></i>{s.material}<span
                    class="dim mono">{slotAmount(s)}</span
                  ></span
                >
                <span class="slot-q">{choice.now <= 1 && s.floor <= 1 ? "any" : `Q${choice.now}+`}</span>
              </div>
            {/each}
          </div>
        </div>
      {/each}
    {/if}
  </section>
{/snippet}

<div class="plans">
  <!-- Active and Done are the page's views: the tab row Ships uses (a
       Segmented is an input, not navigation; Valerie, 2026-11-17). -->
  <header class="tabs" role="tablist" aria-label="Plans">
    {#each TABS as [id, label] (id)}
      <button type="button" role="tab" class="tab" class:active={tab === id} aria-selected={tab === id} onclick={() => (tab = id)}
        >{label}{#if board}<span class="n">{counts[id]}</span>{/if}</button
      >
    {/each}
    <span class="grow"></span>
    {#if board}
      {#if board.inventoryAt != null}
        <span class="dim small side">Read from the game {ago(board.inventoryAt, now)}</span>
      {:else}
        {#if on("items")}
          <a class="dim small side" href="/items">Your inventory was never read, so nothing you hold is counted</a>
        {:else}
          <span class="dim small side">Your inventory was never read, so nothing you hold is counted</span>
        {/if}
      {/if}
    {/if}
    <span class="side"><Button onclick={() => (adding = true)}><Plus size={15} /> New plan</Button></span>
  </header>

  {#if board && plansStore.error}<p class="error">{plansStore.error}</p>{/if}

  {#if ready && !channel}
    <NoGameData />
  {:else if board}
    {#if board.plans.length === 0}
      <section class="empty card">
        <h2>No plans yet</h2>
        <p class="dim">
          A plan is a goal: a saved loadout to have fitted, an item to have crafted, or a project of several crafts.
          The steps come from what you hold in the game, so there is nothing to tick off.
        </p>
        <div class="empty-actions">
          <Button onclick={() => (adding = true)}><Plus size={15} /> New plan</Button>
          {#if on("ships")}<Button variant="secondary" href="/ships">Save a loadout on Ships</Button>{/if}
          {#if on("crafting")}<Button variant="secondary" href="/crafting">Pick a recipe on Crafting</Button>{/if}
        </div>
      </section>
    {:else}
      <div class="cols">
        <section class="lead" aria-label={tab === "active" ? "Next session and next steps" : tab === "bookmarks" ? "Bookmarks" : "Done"}>
          {#if tab === "active"}
          <!-- What the session is for (pass 6): a kind of work across your
               plans, or one plan to get ready. Distance leads; every time
               names its source; mining and refining have none (a dash). -->
          <div class="session">
          <NowCard
            size="wide"
            hue={shownFocus.kind === "plan" ? "var(--hue-rose)" : FOCUS_HUE[shownFocus.track]}
            chip="NEXT SESSION"
            version={view.card.distance}
            name={view.card.what}
            date={board.from ? `from ${board.from}` : "last place not known"}
          >
            {#snippet above()}
              <div class="pick">
                <span class="pick-label">Activity</span>
                <div class="opts" role="radiogroup" aria-label="Activity">
                  {#each tracksShown as t (t.id)}
                    {@const on = shownFocus.kind === "activity" && shownFocus.track === t.id}
                    <button
                      type="button"
                      role="radio"
                      class="opt"
                      class:on
                      style:--hue={FOCUS_HUE[t.id]}
                      aria-checked={on}
                      onclick={() => (focus = { kind: "activity", track: t.id })}>{t.label}</button
                    >
                  {/each}
                </div>
                <span class="pick-label">Focus</span>
                <div class="opts" role="radiogroup" aria-label="Focus">
                  {#each focusPlans as p (p.id)}
                    {@const on = shownFocus.kind === "plan" && shownFocus.plan === p.id}
                    <button
                      type="button"
                      role="radio"
                      class="opt"
                      class:on
                      style:--hue="var(--hue-rose)"
                      aria-checked={on}
                      data-tip={p.name}
                      onclick={() => pickPlan(p.id)}>{short(p.id)}</button
                    >
                  {/each}
                </div>
              </div>
            {/snippet}
            <Figures class="max-w-170">
              {#each view.card.tiles as t (t.label)}
                <Figure label={sentence(t.label)} value={String(t.value)} />
              {/each}
            </Figures>
            <p class="route-line" data-tip={view.card.route}>{view.card.route}</p>
          </NowCard>
          </div>

          {#if detail}{@render band()}{/if}

          {#if view.groups.length === 0}
            {@const focused = shownFocus.kind === "plan" ? board.plans.find((p) => p.id === shownFocus.plan) : null}
            <p class="dim none">
              {focused?.missing
                ? focused.note
                : focused?.parked
                  ? "Bookmarked: it reserves nothing and has no steps until you plan it."
                  : focused?.kind === "project" && focused.crafts.length === 0
                  ? "No crafts in this project yet. Add one below, or from a recipe on Crafting."
                  : focused
                    ? "Nothing left to do: the game shows this goal reached."
                    : "Nothing of this kind to do."}
            </p>
          {/if}
          <!-- The focus's steps by session and by run: a shopping run, a
               mining load ending at its refinery, then what waits. -->
          {#each view.groups as g (g.key)}
            <div class="grp-h"><b>{g.title}</b><span class="grow"></span><span class="mono">{g.figure}</span></div>
            {#each g.runs as r (r.key)}
              <div class="run-h"><span>{r.title}</span><span class="grow"></span><span class="mono">{r.figure}</span></div>
              <div class="rows">
                {#each r.steps as { step: s, other } (s.id)}
                  <div class="step k-{s.kind}" class:blocked={s.blocked} class:other>
                    <span class="glyph"><PlanGlyph shape={STEP_SHAPE[s.kind]} /></span>
                    <span class="text">
                      <span class="step-title">{s.title}</span>
                      <span class="step-sub">
                        <Pill label={s.blocked ? "waits" : KIND_TEXT[s.kind]} tone={s.blocked ? "destructive" : KIND_TONE[s.kind]} />
                        <span>{s.detail}</span>
                        {#if s.kind === "earn" && s.id.startsWith("earn:") && on("contracts")}
                          <!-- The step's id carries the blueprint; Contracts scopes its catalog to it.
                               The label counts every mission that gives it. -->
                          <a class="earn-lk" href="/contracts?bp={encodeURIComponent(s.id.slice(5))}">{s.sources === 1 ? "1 mission" : `${s.sources} missions`}</a>
                        {/if}
                        {#if s.rep && on("contracts")}
                          <!-- The faction's missions open now (or at the rank), most rep a minute first. -->
                          <a class="earn-lk" href={repLink(s.rep)}>Missions</a>
                        {/if}
                        {#if s.id.startsWith("chain:") && s.sources > 1 && on("contracts")}
                          <!-- Every mission that counts toward the gate: Contracts scopes
                               its catalog to them. The id carries mission and gate. -->
                          <a class="earn-lk" href="/contracts?unlock={encodeURIComponent(unlockOf(s.id))}">{s.sources} missions</a>
                        {:else if s.kind !== "earn" && s.mission && on("contracts")}
                          <!-- Contracts finds the mission by its title and opens it. -->
                          <a class="earn-lk" href="/contracts?q={encodeURIComponent(s.mission.title)}&open={encodeURIComponent(s.mission.id)}">Mission</a>
                        {/if}
                        {#if shownFocus.kind === "plan" ? other : s.plans.length > 1}
                          {#each s.plans as p (p)}<span data-tip={names.get(p) ?? p}><Tag label={short(p)} /></span>{/each}
                        {/if}
                      </span>
                    </span>
                    <span class="pright"><span class="mono">{stepFigure(s)}</span><small>{s.at?.name ?? ""}</small></span>
                  </div>
                {/each}
              </div>
            {/each}
          {/each}



          {:else}
            {@render planList()}
          {/if}

        </section>

        <aside class="sheet" aria-label="Your plans">
          {#if tab === "active"}
          <section class="panel">
            <h2 class="sec-h">Your plans<span class="grow"></span><span class="mono">{shown.length}</span></h2>
            <div class="plan-list" data-list class:sorting={!!dragging} {...listDrag}>
              {#each shown as p, n (p.id)}
                <div
                  class="plan-row kind-{p.kind}"
                  class:sel={p.id === (detail?.id ?? (shownFocus.kind === "plan" ? shownFocus.plan : null))}
                  class:parked={p.parked}
                  class:lifted={dragging === p.id}
                  data-row={p.id}
                  animate:flip={{ duration: 140 }}
                >
                  <button type="button" class="plan-pick" aria-pressed={p.id === detail?.id} onclick={() => pickPlan(p.id)}>
                    <span class="glyph"><PlanGlyph shape={PLAN_LOOK[p.kind].shape} /></span>
                    <span class="plan-text">
                      <span class="plan-head"><b>{p.name}</b><span class="mono dim">{Math.round(p.progress * 100)}%</span></span>
                      <span class="plan-sub"
                        ><span class="track"><i style:width="{Math.round(p.progress * 100)}%"></i></span><span class="plan-note" class:waits={p.waiting}
                          >{p.note}</span
                        ></span
                      >
                    </span>
                  </button>
                  <!-- The order is who gets the stock first. -->
                  {@render grip(p, n)}
                </div>
              {/each}
            </div>
          </section>
          {/if}


          {#if tab === "active"}
            <!-- What the plans need, across them all: one panel, two views
                 (pass 9), so the column fits one screen. Items: where each
                 part or item comes from (decision 'one source per need with a
                 switch'). Materials: the ledger. -->
            <section class="panel">
              <div class="side-tabs" role="tablist" aria-label="Across your plans">
                <button type="button" role="tab" class="side-tab" class:active={sideTab === "parts"} aria-selected={sideTab === "parts"} onclick={() => (sideTab = "parts")}
                  >Items<span class="n">{board.parts.length}</span></button
                >
                <button type="button" role="tab" class="side-tab" class:active={sideTab === "materials"} aria-selected={sideTab === "materials"} onclick={() => (sideTab = "materials")}
                  >Materials<span class="n">{board.ledger.length}</span></button
                >
              </div>
              {#if sideTab === "parts"}
                {#if board.parts.length === 0}
                  <p class="dim none">No open plan needs an item.</p>
                {:else}
              <div class="src-pref" role="radiogroup" aria-label="Prefer">
                <span class="pick-label">Prefer</span>
                {#each SOURCES as [id, label] (id)}
                  <button type="button" role="radio" class="src-btn" class:on={board.prefer === id} aria-checked={board.prefer === id} onclick={() => void setPrefer(id)}
                    >{label}</button
                  >
                {/each}
              </div>
              {#each board.parts as c (c.item)}
                <div class="part">
                  <span class="part-text"
                    ><span class="part-name" data-tip={c.name}>{c.count > 1 ? `${c.count} × ${c.name}` : c.name}</span><span
                      class="part-plans"
                      data-tip={c.plans.map((p) => names.get(p) ?? p).join(", ")}>{c.plans.map(short).filter((n) => n !== c.name).join(", ")}</span
                    ></span
                  >
                  <span class="src" role="radiogroup" aria-label="{c.name} from">
                    {#each SOURCES as [id, , short] (id)}
                      {@const has = c.options.some((o) => o.source === id)}
                      <button
                        type="button"
                        role="radio"
                        class="src-btn"
                        class:on={c.chosen === id}
                        aria-checked={c.chosen === id}
                        disabled={!has}
                        data-tip={c.mission && c.chosen === id ? "Take it from the mission again" : undefined}
                        onclick={() => void setPartSource(c.item, c.mission && c.chosen === id ? null : id)}>{short}</button
                      >
                    {/each}
                  </span>
                  {#if partFigure(c)}
                    {@const f = partFigure(c)}
                    <span class="pright"><span class="mono">{f?.value}</span><small>{f?.detail}</small></span>
                  {/if}
                </div>
              {/each}
                {/if}
              {:else}
            {#if board.ledger.length === 0}
              <p class="dim none">No open plan needs materials.</p>
            {/if}
            {#each board.ledger as m, i (`${m.material}:${m.minQuality}:${m.bulk}`)}
              <div class="mat" data-tip={m.plans.map((p) => names.get(p) ?? p).join("\n")}>
                <span class="mat-name"><span>{m.material}</span><span class="dim mono">{m.minQuality > 1 ? `Q${m.minQuality}+` : "any quality"}</span></span>
                <span class="need"><i class="wanted" style:width="{bars[i].need}%"></i><i class="held" style:width="{bars[i].held}%"></i></span>
                <span class="mat-figure mono"><span class={bars[i].state}>{amount(m, m.held)}</span><span class="unit">/ {amount(m, m.need)} {m.bulk ? "SCU" : "pcs"}</span></span>
              </div>
            {/each}
              {/if}
            </section>
          {/if}

          <!-- Bookmarks and Done: the picked plan, where This plan was. -->
          {#if tab !== "active" && detail}{@render band()}{/if}
        </aside>
      </div>
    {/if}
  {:else if plansStore.error}
    <p class="error">{plansStore.error}</p>
  {:else if ready}
    <NoGameData waiting />
  {/if}
</div>

<Dialog open={adding} onclose={() => (adding = false)} title="New plan" class="max-w-lg!">
  <div class="new">
    {#if offers.length}
      <Picker items={offers} key={(o) => o.key} label={(o) => o.label} detail={(o) => o.detail} onpick={([o]) => void add(o)} class="pick" />
    {:else}
      <p class="dim new-none">
        Nothing to plan from here yet. Plan or bookmark a loadout on Ships, a recipe on Crafting, or a mission or rank
        on Contracts.
      </p>
    {/if}
    <div class="new-foot">
      <Button variant="secondary" onclick={() => void newProject()}>New project</Button>
      <span class="grow"></span>
      {#if on("ships")}<Button variant="secondary" href="/ships">Save a loadout on Ships</Button>{/if}
      {#if on("crafting")}<Button variant="secondary" href="/crafting">Pick a recipe on Crafting</Button>{/if}
    </div>
  </div>
</Dialog>

<Dialog open={!!addingTo} onclose={() => (addingTo = null)} title="Add a craft to {addingTo?.name ?? 'the project'}" class="max-w-lg!">
  <div class="new">
    {#if craftOffers.length}
      <Picker
        items={craftOffers}
        key={(b) => b.guid}
        label={(b) => b.name}
        detail={(b) => `Bookmark, ${b.count} to craft`}
        onpick={([b]) => void addToProject(b)}
        class="pick"
      />
    {:else}
      <p class="dim new-none">
        Nothing to add from here: this lists the crafts you bookmarked. Any recipe on Crafting can be added to a
        project from its own sheet.
      </p>
    {/if}
    <div class="new-foot">
      {#if on("crafting")}<Button variant="secondary" href="/crafting">Pick a recipe on Crafting</Button>{/if}
    </div>
  </div>
</Dialog>

<ConfirmDialog
  open={!!removing}
  onclose={() => (removing = null)}
  onconfirm={() => void remove()}
  title="Remove this plan?"
  description={removing ? `${removing.name} leaves your plans. Nothing you own or saved elsewhere changes.` : ""}
  confirmLabel="Remove"
  destructive
/>

<style>
  .plans {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 36px;
  }
  .grow {
    flex: 1;
  }
  .small {
    font-size: var(--text-small);
  }

  /* One hue a kind (the session page's idiom): role names here, the hue
   * tokens stay app.css's. */
  /* Hues by role, as the pass 6 mock: a shop sky, mining teal, the
   * refinery sky, missions sand, loot apricot, crafts and plans rose. */
  .k-fit,
  .k-buy,
  .k-refine {
    --hue: var(--hue-sky);
  }
  .k-mine,
  .k-gather {
    --hue: var(--hue-quality);
  }
  .k-loot {
    --hue: var(--hue-apricot);
  }
  .k-craft,
  .kind-craft,
  .kind-project {
    --hue: var(--hue-rose);
  }
  .k-earn,
  .k-rep,
  .k-run,
  .k-find,
  .kind-rank,
  .kind-mission,
  .kind-blueprint {
    --hue: var(--hue-sand);
  }
  .kind-loadout {
    --hue: var(--hue-rose);
  }
  .kind-item,
  .kind-unknown {
    --hue: var(--hue-sky);
  }

  /* The left column: the session card, then its steps. */
  .lead {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  /* A block, so the card is as tall as its content (a NowCard is a
   * flex item sized for a row); one height for every focus. */
  .session {
    display: grid;
  }
  .session :global(.now .main) {
    min-height: 250px;
  }
  /* A row's thumbnail: the glyph on a tile in its hue. */
  .glyph {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: var(--radius);
    background: linear-gradient(135deg, color-mix(in srgb, var(--hue) 16%, var(--bg-sunk)), var(--bg-sunk));
    border: 1px solid color-mix(in srgb, var(--hue) 22%, var(--border));
    box-sizing: border-box;
  }
  .glyph :global(svg) {
    width: 30px;
    height: 30px;
    opacity: 0.9;
  }

  .craft {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 6px;
    border-bottom: 1px solid var(--border);
  }
  .craft.missing {
    opacity: 0.6;
  }
  .craft-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
  }
  .craft-head b {
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .slots {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 8px;
  }
  /* A material and the minimum the plan sets for it; the minimums are
   * set on the recipe. The stats it moves are its tooltip. */
  .slot {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    padding: 7px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-sunk);
  }
  .slot .slot-mat {
    flex: 1;
    min-width: 0;
  }
  .slot-name {
    font-family: var(--font-mono);
    font-size: var(--text-small);
    color: var(--text-faint);
    text-transform: var(--label-transform);
    letter-spacing: var(--label-tracking);
  }
  .slot-mat {
    display: flex;
    align-items: baseline;
    gap: 6px;
    font-weight: var(--weight-medium);
    color: var(--text);
  }
  .slot-mat i {
    flex: 0 0 auto;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--destructive);
    transform: translateY(-1px);
  }
  .slot-mat i.held {
    background: var(--success);
  }
  .slot-mat .mono {
    font-size: var(--text-small);
    font-weight: 400;
  }

  /* The tab row's other pieces sit on its middle, like the ship picker on
   * Ships'. */
  .tabs .side {
    align-self: center;
    margin: 0 0 6px 10px;
  }

  /* The session card keeps its height whatever the focus: the tiles and
   * the route reserve their line each. */
  .pick {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr);
    gap: 8px 12px;
    align-items: center;
  }
  .pick-label {
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  /* What the session is for: square options (an input, not chips), the
   * picked one in its focus's hue. */
  .opts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .opt {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
    max-width: 260px;
    padding: 7px 11px;
    border: 1px solid var(--border);
    border-radius: var(--radius-chip);
    font-size: var(--text-small);
    line-height: 1;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .opt:hover {
    color: var(--text);
  }
  .opt:focus-visible {
    outline: 2px solid var(--primary);
    outline-offset: 1px;
  }
  .opt.on {
    background: color-mix(in srgb, var(--hue) 16%, transparent);
    border-color: color-mix(in srgb, var(--hue) 42%, transparent);
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }
  .focus-tiles {
    max-width: 760px;
    min-height: 3.6rem;
  }
  .route-line {
    margin: 0;
    min-height: 1.4em;
    font-family: var(--font-mono);
    font-size: var(--text-small);
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* Items across plans: Prefer, then each part on two lines (name
   * and plans, its sources under them), its figure beside both. */
  .src-pref {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .src-pref .pick-label {
    margin-right: 4px;
  }
  .src-btn {
    all: unset;
    box-sizing: border-box;
    cursor: pointer;
    font-size: var(--text-small);
    line-height: 1;
    padding: 5px 9px;
    border-radius: var(--radius-chip);
    border: 1px solid var(--border);
    color: var(--text-dim);
    white-space: nowrap;
  }
  .src-btn:hover:not(:disabled) {
    color: var(--text);
  }
  .src-btn.on {
    background: var(--accent-fill-weak);
    border-color: var(--accent-border);
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
  }
  .src-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .part {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px 12px;
    align-items: start;
    padding: 8px 0;
    border-top: 1px solid var(--border);
    font-size: 0.86rem;
  }
  .part-text {
    grid-column: 1;
    grid-row: 1;
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }
  /* The name keeps most of the line; the plans give way first. */
  .part-plans {
    flex: 1 1 0;
    min-width: 0;
    font-size: var(--text-small);
    color: var(--text-faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .part-name {
    flex: 0 1 auto;
    max-width: 75%;
    color: var(--text-strong);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .part .src {
    grid-column: 1;
    grid-row: 2;
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .part .pright {
    grid-column: 2;
    grid-row: 1 / span 2;
    align-self: center;
  }

  /* Next steps by session and by run. */
  .grp-h {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin: 20px 0 2px;
    padding: 0 6px;
  }
  .grp-h b {
    font-size: 1rem;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .grp-h .mono,
  .run-h .mono {
    font-size: var(--text-small);
    color: var(--text-dim);
  }
  /* A run's heading starts where its steps' titles do. */
  .run-h {
    display: flex;
    align-items: baseline;
    gap: 10px;
    margin-top: 10px;
    padding: 6px 6px 4px 58px;
    font-size: var(--text-small);
    color: var(--text-dim);
    border-bottom: 1px solid var(--border);
  }
  .run-h .mono {
    color: var(--text-faint);
  }

  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 440px;
    gap: 24px;
    align-items: start;
  }
  @container (max-width: 980px) {
    .cols {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .plans {
    container-type: inline-size;
  }
  .sec-h {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 8px 0 10px;
    font-family: var(--font-display);
    font-size: 0.75rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: var(--label-tracking);
    color: var(--text-faint);
  }
  .none {
    margin: 0;
    padding: 9px 6px;
  }
  .step {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: center;
    padding: 9px 6px;
    border-bottom: 1px solid var(--border);
  }
  .step.blocked {
    opacity: 0.6;
  }
  /* Another plan's mining in the same load: there, but not this plan's. */
  .step.other .step-title {
    color: var(--text-dim);
    font-weight: var(--weight-medium);
  }
  .step.other :global(svg) {
    opacity: 0.6;
  }
  .text {
    min-width: 0;
  }
  .earn-lk {
    color: var(--primary-text);
    text-decoration: none;
  }
  .earn-lk:hover {
    text-decoration: underline;
  }
  .step-title {
    display: block;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
  }
  .step-sub {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 3px;
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  .pright {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
    min-width: 88px;
    text-align: right;
  }
  .pright .mono {
    word-break: normal;
    white-space: nowrap;
    color: var(--text);
  }
  .pright small {
    font-size: var(--text-small);
    color: var(--text-faint);
  }

  .sheet {
    position: sticky;
    top: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, var(--bg-raised) 55%, transparent);
  }
  .panel .sec-h {
    margin: 0;
  }
  .plan-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .plan-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    border-radius: var(--radius);
  }
  .plan-pick {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr);
    gap: 10px;
    align-items: center;
    padding: 5px 6px;
    border-radius: var(--radius);
    cursor: pointer;
  }
  .plan-row:hover {
    background: var(--accent-fill-faint);
  }
  .plan-pick:focus-visible {
    outline: 2px solid var(--accent-line);
  }
  .plan-row.sel {
    background: var(--accent-fill-weak);
  }
  .plan-row.parked .plan-pick {
    opacity: 0.6;
  }
  .grip {
    all: unset;
    display: grid;
    place-items: center;
    width: 20px;
    height: 32px;
    margin-right: 2px;
    border-radius: var(--radius-chip);
    color: var(--text-faint);
    cursor: grab;
  }
  .grip:hover {
    color: var(--text);
  }
  .grip:focus-visible {
    outline: 2px solid var(--primary);
  }
  [data-list] {
    touch-action: pan-x;
  }
  [data-list] [data-row] {
    user-select: none;
  }
  .sorting,
  .sorting * {
    cursor: grabbing !important;
  }
  /* The row being dragged: raised, the others make room around it. */
  .lifted {
    position: relative;
    z-index: 1;
    background: var(--bg-raised);
    box-shadow:
      0 0 0 1px var(--accent-line),
      0 6px 18px color-mix(in srgb, black 35%, transparent);
  }
  .wide-list .sub {
    margin-left: 10px;
    font-family: var(--font-sans);
    text-transform: none;
    letter-spacing: 0;
  }
  .wide-row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    padding: 4px 8px 4px 4px;
    border-top: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
    border-radius: var(--radius);
  }
  .wide-row:hover {
    background: var(--accent-fill-faint);
  }
  .wide-row.sel {
    background: var(--accent-fill-weak);
  }
  .wide-pick {
    all: unset;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) 170px;
    gap: 12px;
    align-items: center;
    min-width: 0;
    padding: 6px 0;
    cursor: pointer;
  }
  .wide-pick:focus-visible {
    outline: 2px solid var(--accent-line);
  }
  .wide-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .wide-text b {
    font-weight: var(--weight-medium);
    color: var(--text-strong);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wide-text small,
  .wide-fig small {
    font-size: var(--text-small);
    color: var(--text-faint);
  }
  .wide-fig {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 2px;
  }
  .wide-fig .mono {
    color: var(--text-strong);
  }
  .wide-act {
    display: inline-flex;
    gap: 4px;
  }
  .plan-text {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  /* Two lines a plan (pass 9): name and percent, then a short bar beside
   * the next step. */
  .plan-sub {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .plan-sub .track {
    flex: 0 0 64px;
    height: 3px;
  }
  .plan-sub .plan-note {
    flex: 1;
    min-width: 0;
  }
  .plan-pick .glyph {
    width: 28px;
    height: 28px;
  }
  .plan-pick .glyph :global(svg) {
    width: 20px;
    height: 20px;
  }
  .plan-head {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .plan-head b {
    flex: 1;
    min-width: 0;
    font-weight: var(--weight-semibold);
    color: var(--text-strong);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .track {
    position: relative;
    height: 4px;
    border-radius: 2px;
    background: var(--bg-sunk);
    overflow: hidden;
  }
  .track i {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 2px;
    background: color-mix(in srgb, var(--hue) 70%, transparent);
  }
  .plan-note {
    font-size: var(--text-small);
    color: var(--text-faint);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .plan-note.waits {
    color: var(--warning-text);
  }

  .mat {
    display: grid;
    grid-template-columns: 116px minmax(0, 1fr) 128px;
    gap: 10px;
    align-items: center;
    font-size: 0.86rem;
  }
  .mat-name {
    display: flex;
    flex-direction: column;
    min-width: 0;
    color: var(--text-strong);
  }
  .mat-name span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .need {
    position: relative;
    height: 10px;
    border-radius: 3px;
    background: var(--bg-sunk);
    overflow: hidden;
  }
  .need i {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 3px;
  }
  .need .wanted {
    background: color-mix(in srgb, var(--text) 18%, transparent);
  }
  .need .held {
    background: var(--hue-quality);
  }
  .mat-figure {
    text-align: right;
    font-size: 0.82rem;
    word-break: normal;
    white-space: nowrap;
  }
  .mat-figure .good {
    color: var(--success-text);
  }
  .mat-figure .warn {
    color: var(--warning-text);
  }
  .mat-figure .bad {
    color: var(--destructive-text);
  }
  .unit {
    margin-left: 4px;
    color: var(--text-faint);
  }

  .empty {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 640px;
    padding: 20px 22px;
  }
  .empty h2,
  .empty p {
    margin: 0;
  }
  .empty-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 4px;
  }
  .new {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .new :global(.pick) {
    max-height: 46vh;
  }
  .new-none {
    margin: 0;
    padding: 16px;
  }
  .new-foot {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 16px 16px;
    border-top: 1px solid var(--border);
  }
  /* The plan in focus (pass 9). */
  .band {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-top: 14px;
    padding: 14px 16px;
    border: 1px solid color-mix(in srgb, var(--hue) 30%, var(--border));
    border-radius: var(--radius-lg);
    background: color-mix(in srgb, var(--bg-raised) 80%, transparent);
    box-shadow: inset 3px 0 0 color-mix(in srgb, var(--hue) 70%, transparent);
  }
  .sheet .band {
    margin-top: 0;
  }
  .band-top {
    display: grid;
    grid-template-columns: 48px minmax(0, 1fr) auto;
    gap: 14px;
    align-items: center;
  }
  .glyph.lg {
    width: 48px;
    height: 48px;
  }
  .glyph.lg :global(svg) {
    width: 36px;
    height: 36px;
  }
  .band-title {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .kick {
    font-family: var(--font-mono);
    font-size: var(--text-badge);
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: color-mix(in srgb, var(--hue) 80%, var(--text));
  }
  /* The name: a heading, and the app's field in the same 34 px box while
   * it is renamed, so nothing moves. */
  .band-name-row {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    min-width: 0;
  }
  .band-name {
    margin: 0;
    min-width: 0;
    font-family: var(--font-display);
    font-size: 1.25rem;
    font-weight: var(--weight-bold);
    line-height: 1.3;
    color: var(--text-strong);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pen {
    flex: none;
    opacity: 0;
  }
  .band-name-row:hover .pen,
  .pen:focus-visible {
    opacity: 1;
  }
  .band-edit {
    box-sizing: border-box;
    width: 100%;
    max-width: 640px;
    height: 34px;
    font-family: var(--font-display);
    font-size: 1.1rem;
    font-weight: var(--weight-bold);
    color: var(--text-strong);
  }
  .band-prog {
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 420px;
  }
  .band-prog .track {
    flex: 1;
  }
  .band-prog .mono {
    font-size: var(--text-small);
  }
  .tools {
    align-self: start;
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg-sunk);
  }
  .tool {
    all: unset;
    box-sizing: border-box;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-chip);
    color: var(--text-faint);
    cursor: pointer;
  }
  .tool:hover {
    color: var(--text-strong);
    background: color-mix(in srgb, var(--text) 8%, transparent);
  }
  .tool.bad:hover {
    color: var(--destructive-text);
  }
  .tool:focus-visible {
    outline: 2px solid var(--primary);
  }
  .band-meta {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-top: 8px;
    border-top: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
    font-size: var(--text-control);
  }
  .next {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    color: var(--text);
  }
  .next :global(svg) {
    flex: none;
    color: color-mix(in srgb, var(--hue) 80%, var(--text));
  }
  .next.waits {
    color: var(--warning-text);
  }
  .note-row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-top: -4px;
    color: var(--text-faint);
  }
  .note-row :global(svg) {
    flex: none;
    margin-top: 4px;
  }
  .note-row textarea {
    all: unset;
    flex: 1;
    min-width: 0;
    field-sizing: content;
    min-height: 1.5em;
    padding: 1px 6px;
    margin-left: -6px;
    border: 1px solid transparent;
    border-radius: var(--radius-chip);
    font-size: var(--text-control);
    line-height: 1.5;
    color: var(--text-dim);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .note-row textarea::placeholder {
    color: var(--text-faint);
  }
  .note-row textarea:hover {
    border-color: var(--border);
  }
  .note-row textarea:focus {
    border-color: var(--accent-line);
    background: var(--bg);
    color: var(--text);
  }
  /* In the band, crafts sit flush; a project's are split by a rule. */
  .band .craft {
    padding: 4px 0 0;
    border-bottom: 0;
  }
  .band .craft + .craft {
    padding-top: 12px;
    border-top: 1px solid color-mix(in srgb, var(--border) 60%, transparent);
  }
  .band-sec {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 28px;
  }
  .band-lab {
    font-family: var(--font-mono);
    font-size: var(--text-badge);
    letter-spacing: var(--label-tracking);
    text-transform: uppercase;
    color: var(--text-faint);
  }
  .count {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .stepper {
    display: inline-flex;
    align-items: center;
    height: 28px;
    box-sizing: border-box;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
  }
  .stepper button {
    all: unset;
    width: 22px;
    text-align: center;
    color: var(--text-dim);
    cursor: pointer;
  }
  .stepper button:hover:not(:disabled) {
    color: var(--text-strong);
  }
  .stepper button:disabled {
    cursor: default;
    opacity: 0.4;
  }
  .stepper b {
    min-width: 2.5ch;
    text-align: center;
    font-weight: 500;
    color: var(--text-strong);
  }
  .slot-q {
    font-family: var(--font-mono);
    font-weight: var(--weight-bold);
    color: color-mix(in srgb, var(--hue-quality) 70%, var(--text-strong));
  }
  /* The right column's panel switch: the Ships tab row, small. */
  .side-tabs {
    display: flex;
    gap: 4px;
    margin: -4px 0 0;
    border-bottom: 1px solid var(--border);
  }
  .side-tab {
    all: unset;
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    padding: 6px 10px 8px;
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
    font-size: var(--text-control);
    color: var(--text-dim);
    cursor: pointer;
  }
  .side-tab:hover {
    color: var(--text);
  }
  .side-tab.active {
    color: var(--text-strong);
    font-weight: var(--weight-semibold);
    border-bottom-color: var(--primary);
  }
  .side-tab:focus-visible {
    outline: 2px solid var(--primary);
  }
  .side-tab .n {
    font-family: var(--font-mono);
    font-size: var(--text-small);
    font-weight: 400;
    color: var(--text-faint);
  }
</style>
