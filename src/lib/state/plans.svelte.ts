// Plans: the goals you set (a small file Rust-side) and the board derived
// from them. The board is never stored: Rust derives it on each read from
// the cached inventory, blueprints, saved loadouts, prices and game data,
// so this store only mirrors it (frontend rules 1, 6). Pages render the
// cached board and refresh behind it (rule 2); `plans:changed` and the
// events of what the board is derived from re-read it (rule 5), and a focus
// re-read catches up after a suspension.

import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  commands,
  type CraftGoal,
  type LoadoutChoiceView,
  type MissionGoal,
  type PartSource,
  type Plan,
  type PlansBoardView,
  type RankGoal,
} from "$lib/bindings";

/** Where a blueprint is planned: a plan of its own, or an entry of a project. */
export type CraftHolder = { plan: Plan; craft: CraftGoal };

let _plans = $state<Plan[] | null>(null);
let _board = $state<PlansBoardView | null>(null);
/** The channel `_board` was derived for. */
let _boardChannel = $state<string | null>(null);
let _loading = $state(false);
let _error = $state("");
let _choices = $state<LoadoutChoiceView[]>([]);

export const plansStore = {
  /** Your plans in order; null until first read. */
  get plans() {
    return _plans;
  },
  /** The board of `channel`, or null when none was derived for it yet. */
  board(channel: string | null): PlansBoardView | null {
    return channel && channel === _boardChannel ? _board : null;
  },
  /** A board is being derived and none is cached to show meanwhile. */
  get loading() {
    return _loading && !_board;
  },
  get error() {
    return _error;
  },
  /** The saved loadouts "New plan" offers. */
  get choices() {
    return _choices;
  },
  /** The plan of its own for this blueprint, if it has one. */
  craftOf(blueprint: string): Plan | undefined {
    return _plans?.find((p) => p.goal.kind === "craft" && p.goal.blueprint === blueprint);
  },
  /** The plan of this rank (faction ladder and rank), if it has one. */
  rankOf(geid: string, scope: string, standing: string): Plan | undefined {
    return _plans?.find((p) => p.goal.kind === "rank" && p.goal.geid === geid && p.goal.scope === scope && p.goal.standing === standing);
  },
  /** The plan to own this blueprint, if it has one. */
  blueprintOf(blueprint: string): Plan | undefined {
    return _plans?.find((p) => p.goal.kind === "blueprint" && p.goal.blueprint === blueprint);
  },
  /** The plan to own this item, by any of its record GUIDs, if it has one. */
  itemOf(guids: string[]): Plan | undefined {
    return _plans?.find((p) => p.goal.kind === "item" && p.goal.items.some((i) => guids.includes(i)));
  },
  /** The plan of this mission, if it has one. */
  missionOf(mission: string): Plan | undefined {
    return _plans?.find((p) => p.goal.kind === "mission" && p.goal.mission === mission);
  },
  /** Your projects, in plan order. */
  get projects(): Plan[] {
    return (_plans ?? []).filter((p) => p.goal.kind === "project");
  },
  /** Everywhere this blueprint is planned, in plan order: on its own and
   *  in each project that has it. */
  holdersOf(blueprint: string): CraftHolder[] {
    const out: CraftHolder[] = [];
    for (const plan of _plans ?? []) {
      if (plan.goal.kind === "craft" && plan.goal.blueprint === blueprint) out.push({ plan, craft: plan.goal });
      else if (plan.goal.kind === "project") {
        const craft = plan.goal.crafts.find((c) => c.blueprint === blueprint);
        if (craft) out.push({ plan, craft });
      }
    }
    return out;
  },
  /** Where a blueprint stands in Plans: in an active plan (its own craft,
   *  a project's craft, a blueprint goal), only bookmarked, or neither. */
  markOf(blueprint: string): "planned" | "bookmarked" | null {
    let marked = false;
    for (const plan of _plans ?? []) {
      const g = plan.goal;
      const has =
        ((g.kind === "craft" || g.kind === "blueprint") && g.blueprint === blueprint) ||
        (g.kind === "project" && g.crafts.some((c) => c.blueprint === blueprint));
      if (!has) continue;
      if (!plan.parked) return "planned";
      marked = true;
    }
    return marked ? "bookmarked" : null;
  },
  /** The plan for this saved loadout, if it is planned. */
  loadoutOf(loadout: string): Plan | undefined {
    return _plans?.find((p) => p.goal.kind === "loadout" && p.goal.loadout === loadout);
  },
};

/** The plans themselves: one small file read, no game data needed. */
export async function loadPlans(): Promise<void> {
  _plans = await commands.plansList();
}

let _boardRun = 0;

/** Derive the board again. The cached one stays up until the new one is in. */
export async function loadBoard(channel: string): Promise<void> {
  const run = ++_boardRun;
  _loading = true;
  const result = await commands.plansBoard(channel);
  if (run !== _boardRun) return;
  _loading = false;
  if (result.status === "ok") {
    _board = result.data;
    _boardChannel = channel;
    _error = "";
  } else {
    _error = result.error.message;
  }
}

export async function loadChoices(channel: string): Promise<void> {
  const result = await commands.plansLoadoutChoices(channel);
  if (result.status === "ok") _choices = result.data;
}

type Changed = Awaited<ReturnType<typeof commands.plansRemove>>;

/** Take a mutation's answer: the new list, or its error. The board follows
 *  through `plans:changed` wherever a page watches it. */
function settle(result: Changed): boolean {
  if (result.status === "ok") {
    _plans = result.data;
    _error = "";
    return true;
  }
  _error = result.error.message;
  return false;
}

/** Plan a craft at one quality: a goal, or `parked` a bookmark. */
export async function addCraftPlan(blueprint: string, count = 1, quality = 0, parked = false): Promise<boolean> {
  return settle(await commands.plansAddCraft(blueprint, count, quality, parked));
}

/** Plan a saved loadout: a goal, or `parked` a bookmark. */
export async function addLoadoutPlan(loadout: string, parked = false): Promise<boolean> {
  return settle(await commands.plansAddLoadout(loadout, parked));
}

/** Plan to own a blueprint: a goal, or `parked` a bookmark. */
export async function addBlueprintPlan(blueprint: string, parked = false): Promise<boolean> {
  return settle(await commands.plansAddBlueprint(blueprint, parked));
}

/** Plan to own one more of an item than now (`guids`: every record that is
 *  it): a goal, or `parked` a bookmark. */
export async function addItemPlan(channel: string, guids: string[], name: string, parked = false): Promise<boolean> {
  return settle(await commands.plansAddItem(channel, guids, name, parked));
}

/** Plan to own `n` more of an item than now; one already planned stays as it
 *  is. */
export async function planItems(channel: string, guid: string, name: string, n: number): Promise<boolean> {
  const of = () => _plans?.find((p) => p.goal.kind === "item" && p.goal.items.includes(guid));
  if (of()) return true;
  if (!(await addItemPlan(channel, [guid], name))) return false;
  const made = of();
  return n < 2 || made?.goal.kind !== "item" ? !!made : setItemPlan(made.id, made.goal.count + n - 1);
}

/** Change how many of its item an item plan wants. */
export async function setItemPlan(id: string, count: number): Promise<boolean> {
  return settle(await commands.plansSetItem(id, count));
}

/** Plan a rank with a faction: a goal, or `parked` a bookmark. */
export async function addRankPlan(goal: RankGoal, parked = false): Promise<boolean> {
  return settle(await commands.plansAddRank(goal, parked));
}

/** Plan a mission: a goal, or `parked` a bookmark. */
export async function addMissionPlan(goal: MissionGoal, parked = false): Promise<boolean> {
  return settle(await commands.plansAddMission(goal, parked));
}

export async function removePlan(id: string): Promise<boolean> {
  return settle(await commands.plansRemove(id));
}

export async function focusPlan(id: string): Promise<boolean> {
  return settle(await commands.plansFocus(id));
}

export async function setCraftPlan(id: string, count: number, quality: number): Promise<boolean> {
  return settle(await commands.plansSetCraft(id, count, quality));
}

/** The one quality a list of per-slot minimums stands for: their highest. */
const top = (slots: number[], quality = 0) => (slots.length ? Math.max(...slots) : quality);

/** Plan a craft with a minimum quality per material slot (`slots`, in the
 *  recipe's order): into `project`, or as a plan of its own (`parked`: a
 *  bookmark). */
export async function planCraft(project: string | null, blueprint: string, count: number, slots: number[], parked = false): Promise<boolean> {
  return settle(await commands.plansPlanCraft(project, blueprint, count, top(slots), slots, parked));
}

/** Change a planned craft: plan `id`'s own, or a project's entry for
 *  `blueprint`. Without `slots` every material is at `quality`. */
export async function updateCraft(id: string, blueprint: string, count: number, slots: number[], quality = 0): Promise<boolean> {
  return settle(await commands.plansUpdateCraft(id, blueprint, count, top(slots, quality), slots));
}

export async function removeCraft(id: string, blueprint: string): Promise<boolean> {
  return settle(await commands.plansRemoveCraft(id, blueprint));
}

/** Start an empty project; its id comes back, or null when it failed. */
export async function addProject(name: string): Promise<string | null> {
  const before = new Set((_plans ?? []).map((p) => p.id));
  if (!settle(await commands.plansAddProject(name))) return null;
  return _plans?.find((p) => !before.has(p.id))?.id ?? null;
}

export async function renamePlan(id: string, name: string): Promise<boolean> {
  return settle(await commands.plansRename(id, name));
}

export async function setPlanNotes(id: string, notes: string): Promise<boolean> {
  return settle(await commands.plansSetNotes(id, notes));
}

/** Bookmark a plan (parked: it reserves nothing), or take it up again. */
export async function parkPlan(id: string, parked: boolean): Promise<boolean> {
  return settle(await commands.plansSetParked(id, parked));
}

/** Where parts come from when they have a choice; every part's own pick
 *  gives way to it. */
export async function setPrefer(source: PartSource): Promise<boolean> {
  return settle(await commands.plansSetPrefer(source));
}

/** A part's own source (null: follow the preference). */
export async function setPartSource(item: string, source: PartSource | null): Promise<boolean> {
  return settle(await commands.plansSetSource(item, source));
}

/** Move a plan to just before `before` (null: to the end). */
export async function movePlan(id: string, before: string | null): Promise<boolean> {
  return settle(await commands.plansMove(id, before));
}

/** What the board is derived from: a change to any of these re-derives it. */
// `standing:changed`: rank and mission plans read your standing.
const SOURCES = ["plans:changed", "items:changed", "blueprints:changed", "data:changed", "uex:changed", "standing:changed"];

let _watchers = 0;
let _unlisten: Promise<UnlistenFn>[] = [];
let _channelOf: () => string | null = () => null;
const refresh = () => {
  void loadPlans();
  const channel = _channelOf();
  if (channel) void loadBoard(channel);
};

/** Keep plans and board current while a page shows them. Returns the stop
 *  function. */
export function watchPlans(channel: () => string | null): () => void {
  _channelOf = channel;
  if (_watchers++ === 0) {
    _unlisten = SOURCES.map((name) => listen(name, refresh));
    window.addEventListener("focus", refresh);
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    if (--_watchers === 0) {
      for (const u of _unlisten) void u.then((off) => off());
      _unlisten = [];
      window.removeEventListener("focus", refresh);
    }
  };
}
