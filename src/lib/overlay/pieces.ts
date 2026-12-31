// What the overlay can show, as the Overlay page lists it: what each is, what
// can be left off it and which settings hold that. Pure functions over
// AppSettings: a change is the patch to apply.

import type { AppSettings } from "$lib/bindings";
import { flightWarnings, type CallId } from "./calls";
import type { SpotId } from "./spots";

export type PieceId = "rock" | "laser" | "course" | "stops" | "needs" | CallId;
type Kept = Pick<
  AppSettings,
  "overlay_layers" | "overlay_mining" | "overlay_nav" | "overlay_needs" | "overlay_warnings" | "overlay_hidden"
>;
type Patch = Partial<Kept>;

export interface Piece {
  id: PieceId;
  name: string;
  when: string;
  facts: { id: string; label: string }[];
}

export const GROUPS: { name: string; pieces: Piece[] }[] = [
  {
    name: "Mining",
    pieces: [
      {
        id: "rock",
        name: "Rock",
        when: "When you scan one",
        facts: [
          { id: "verdict", label: "How hard it is" },
          { id: "steps", label: "Laser by charge" },
          { id: "time", label: "Time to crack" },
        ],
      },
      {
        id: "laser",
        name: "Laser",
        when: "While you break it",
        facts: [
          { id: "charge", label: "Charge" },
          { id: "bar", label: "Bar" },
          { id: "next", label: "What comes next" },
        ],
      },
    ],
  },
  {
    name: "Flying",
    pieces: [
      {
        id: "course",
        name: "Course",
        when: "With a target on the Map",
        facts: [
          { id: "arrival", label: "Arrival" },
          { id: "height", label: "Height to fly at" },
          { id: "sure", label: "How far off it may be" },
          { id: "chart", label: "Way down and ground ahead" },
        ],
      },
      { id: "stops", name: "Stopping distance", when: "From 30 m/s", facts: [{ id: "sides", label: "Every side of the ship" }] },
    ],
  },
  {
    name: "You",
    pieces: [
      {
        id: "needs",
        name: "Thirst and hunger",
        when: "While you eat, and before it is red",
        facts: [
          { id: "rise", label: "While you eat or drink" },
          { id: "soon", label: "30 and 10 minutes before red" },
          { id: "keep", label: "All the time" },
        ],
      },
    ],
  },
  {
    name: "Warnings",
    pieces: [
      { id: "air", name: "No air", when: "Until you can breathe again", facts: [{ id: "health", label: "Your health" }] },
      { id: "pull", name: "Pull up", when: "Before a hard impact", facts: [] },
      { id: "brake", name: "Brake", when: "When it is time to", facts: [] },
      { id: "down", name: "Go down", when: "When the way down begins", facts: [] },
    ],
  },
];

export const isWarning = (id: PieceId): id is CallId => ["air", "pull", "brake", "down"].includes(id);
/** All warnings share one spot. */
export const spotFor = (id: PieceId): SpotId => (isWarning(id) ? "warnings" : id);

const LAYER = { course: "nav", stops: "stops", needs: "needs", air: "air" } as const;
const layers = (s: Kept): string[] => s.overlay_layers ?? [];
const swap = (list: string[], id: string, on: boolean): string[] => [...list.filter((x) => x !== id), ...(on ? [id] : [])];

/** Whether a piece shows over the game, given the overlay does. */
export function isOn(id: PieceId, s: Kept): boolean {
  if (id === "rock" || id === "laser") return layers(s).includes("mining") && s.overlay_mining[id === "rock" ? "rock" : "live"];
  if (id === "pull" || id === "brake" || id === "down") return flightWarnings(s).includes(id);
  return layers(s).includes(LAYER[id]);
}

/** Until they are picked the flight warnings follow the course and what is
 *  left off it, so a change of the course writes them down first. */
const keepWarnings = (s: Kept): Patch => (s.overlay_warnings ? {} : { overlay_warnings: flightWarnings(s) });

export function turn(id: PieceId, on: boolean, s: Kept): Patch {
  if (id === "rock" || id === "laser") {
    // The mining layer reads the screen: it is on while one of its two is.
    const was = layers(s).includes("mining");
    const mining = {
      ...s.overlay_mining,
      rock: id === "rock" ? on : was && s.overlay_mining.rock,
      live: id === "laser" ? on : was && s.overlay_mining.live,
    };
    return { overlay_mining: mining, overlay_layers: swap(layers(s), "mining", mining.rock || mining.live) };
  }
  if (id === "pull" || id === "brake" || id === "down") return { overlay_warnings: swap(flightWarnings(s), id, on) };
  return { overlay_layers: swap(layers(s), LAYER[id], on), ...(id === "course" ? keepWarnings(s) : {}) };
}

/** The course's one switch for both of its pictures. */
const CHART = ["approach", "ground"];

/** Whether a fact of a piece shows. */
export function shows(id: PieceId, fact: string, s: Kept): boolean {
  switch (id) {
    case "rock":
      return s.overlay_mining.rock_facts.includes(fact);
    case "laser":
      return s.overlay_mining.live_facts.includes(fact);
    case "course": {
      const hidden = s.overlay_nav.hidden ?? [];
      return fact === "chart" ? !CHART.every((f) => hidden.includes(f)) : !hidden.includes(fact);
    }
    case "needs":
      return fact === "keep" ? !!s.overlay_needs.keep : !s.overlay_needs.hidden?.includes(fact);
    default:
      return !s.overlay_hidden?.includes(`${id}:${fact}`);
  }
}

export function show(id: PieceId, fact: string, on: boolean, s: Kept): Patch {
  switch (id) {
    case "rock":
      return { overlay_mining: { ...s.overlay_mining, rock_facts: swap(s.overlay_mining.rock_facts, fact, on) } };
    case "laser":
      return { overlay_mining: { ...s.overlay_mining, live_facts: swap(s.overlay_mining.live_facts, fact, on) } };
    case "course": {
      const parts = fact === "chart" ? CHART : [fact];
      const hidden = parts.reduce((list, f) => swap(list, f, !on), s.overlay_nav.hidden ?? []);
      return { overlay_nav: { ...s.overlay_nav, hidden }, ...keepWarnings(s) };
    }
    case "needs": {
      const { hidden = [], keep = false } = s.overlay_needs;
      return { overlay_needs: fact === "keep" ? { hidden, keep: on } : { hidden: swap(hidden, fact, !on), keep } };
    }
    default:
      return { overlay_hidden: swap(s.overlay_hidden ?? [], `${id}:${fact}`, !on) };
  }
}
