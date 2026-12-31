// Your ship among the planets: the place it is at, the quantum jump it is on,
// and where the map goes when it follows. What the game tells comes from Rust
// (svc-nav's `space`); positions are Gm from the star. Worked out here without
// a canvas, so it can be tested; `paintVoyage` paints it.

import type { CourseView, InSpace } from "$lib/bindings";
import type { Inks } from "../paint";
import { isBody, type Atlas, type Node } from "./atlas";
import { focusOf, home, type At } from "./nav";
import { GLOBE, standIn, underneath, type Scene } from "./scene";
import { add, len, sub, type Vec } from "./vec";

export interface Leg {
  /** `null` where nobody knows. */
  from: Node | null;
  to: Node | null;
  /** Where the whole way goes: past `to`, when that is only a stop. */
  goal: Node | null;
  start: Vec | null;
  end: Vec | null;
  /** How long it is and what is left of it, Gm. */
  all: number;
  left: number;
  /** s. */
  arrival: number | null;
}
/** A course that is set, before its jump. */
export interface Course {
  /** `null` where nobody knows. */
  to: Node | null;
  /** Gm. */
  all: number | null;
  /** How long its jumps take, s: `[least, most]` while the ship could have
   *  several drives, `null` while nobody knows. */
  takes: [number, number] | null;
}
export interface Voyage {
  system: string;
  /** The place it is at. */
  node: Node | null;
  pos: Vec | null;
  jump: Leg | null;
  course: Course | null;
  /** Of the quantum tank, 0 to 1. */
  fuel: number | null;
  /** How far that goes, Gm. */
  range: number | null;
}

/** Not a way through the system, Gm. */
const NEARBY = 0.1;

/** `last`: where you were by the Session Log, for when the telemetry says
 *  nothing. */
export function voyageOf(atlas: Atlas, space: InSpace | null, last: Node | null, set: CourseView | null = null): Voyage | null {
  const known = (id: string | null | undefined) => (id && atlas.nodes.get(id)) || null;
  // A station at a Lagrange point is reached in two parts: the hop from the
  // point to it is no jump of its own.
  const jump = space?.jump && (!space.jump.from || space.jump.from !== space.jump.to) ? space.jump : null;
  const said = known(space?.place);
  // Broken off between two places it is at none.
  const lost = !said && !space?.at && !jump && (!space?.system || space.system === last?.system);
  const node = said ?? (lost ? last : null);
  const system = node?.system ?? space?.system;
  if (!system || !atlas.systems.has(system)) return null;
  const start = jump?.start ?? (jump && last?.system === system ? last.pos : null);
  const pos = space?.at ?? node?.pos ?? null;
  return {
    system,
    node: jump ? null : node,
    pos,
    course: jump ? null : courseOf(set, known(set?.to), pos, system),
    jump: jump && { from: known(jump.from), to: known(jump.to), goal: known(jump.goal) ?? known(jump.to), start, end: jump.end, all: jump.all, left: jump.left, arrival: jump.arrival },
    fuel: space?.fuel ?? null,
    range: space?.range ?? null,
  };
}

function courseOf(set: CourseView | null, to: Node | null, pos: Vec | null, system: string): Course | null {
  const trip = set?.trip;
  const all = trip?.far ?? (to && pos && to.system === system ? len(sub(to.pos, pos)) : null);
  // Around the planet one is at there is nothing to say.
  if (!trip && (all ?? 0) < NEARBY) return null;
  return { to, all, takes: trip ? [trip.quickest, trip.slowest] : null };
}

/** Where a jump has got to with so much left, Gm. */
export function onLeg(leg: Leg, left = leg.left): Vec | null {
  if (!leg.start || !leg.end) return null;
  const way = sub(leg.start, leg.end);
  const long = len(way);
  return long ? add(leg.end, way, Math.min(1, left / long)) : leg.end;
}

// ── Following ───────────────────────────────────────────────────────────────

/** Where the map goes to show the ship: the system while it jumps, else what
 *  it is at. `ground`: the body whose ground it is known to be over. */
export function followAt(v: Voyage, ground: Node | null): At {
  const top = home(v.system);
  if (v.jump) return top;
  if (ground?.system === v.system) return { ...top, sel: ground.id, globe: true };
  // A place out in space has nothing around it: the system shows where it is.
  if (!v.node || !(isBody(v.node) || v.node.up)) return top;
  return { ...top, sel: v.node.id, globe: v.node.kind === "outpost" || v.node.kind === "city" };
}
export const sameAt = (a: At, b: At): boolean => a.system === b.system && a.sel === b.sel && a.globe === b.globe && !a.group && !b.group;
/** One looks at something else than where the ship is. A place of the same
 *  body is not. */
export const strays = (atlas: Atlas, led: At, at: At): boolean => at.system !== led.system || !!at.group || focusOf(atlas, at)?.body.id !== focusOf(atlas, led)?.body.id;

// ── In the picture ──────────────────────────────────────────────────────────

type Point = [number, number];
export interface VoyageDrawn {
  flown: [Point, Point] | null;
  ahead: [Point, Point] | null;
  /** `null`: nobody knows where on its way it is. */
  ship: { x: number; y: number; /** Where its nose points, radians. */ nose: number } | null;
  /** Around where it goes. */
  goal: { x: number; y: number; r: number } | null;
}

const UP = -Math.PI / 2;
const still = { flown: null, ahead: null, goal: null };
/** Off the edge of the symbol it goes to, px: the ship's own ring is 13. */
const BESIDE = 22;

/** `ship`: where it is by now. `null`: not in this picture. */
export function voyageIn(scene: Scene, v: Voyage, ship: Vec | null): VoyageDrawn | null {
  if (scene.system.name !== v.system) return null;
  if (!v.jump) {
    const dot = v.node && standIn(scene.dots, scene.system, v.node);
    // On a globe it could be anywhere over the ground.
    if (dot && isBody(dot.node) && dot.r > GLOBE) return null;
    if (dot) return { ...still, ship: { x: dot.x, y: dot.y + underneath(dot), nose: UP } };
    if (v.node || !v.pos || scene.globe) return null;
    const q = scene.project(v.pos);
    return { ...still, ship: { x: q.x, y: q.y, nose: UP } };
  }
  if (scene.globe || !v.jump.end) return null;
  const at = (n: Node | null, p: Vec): { x: number; y: number; r: number } => {
    const dot = n && standIn(scene.dots, scene.system, n);
    return dot ?? { ...scene.project(p), r: 0 };
  };
  const b = at(v.jump.to, v.jump.end);
  const goal = { x: b.x, y: b.y, r: b.r ? b.r + 6 : 16 };
  if (!ship || !v.jump.start) return { ...still, ship: null, goal };
  const [a, q] = [at(v.jump.from, v.jump.start), scene.project(ship)];
  const [dx, dy] = [b.x - q.x, b.y - q.y];
  const far = Math.hypot(dx, dy);
  const nose = far > 1 ? Math.atan2(dy, dx) : UP;
  // It does not dive into the symbol it goes to.
  const room = b.r + BESIDE;
  const [c, s] = [Math.cos(nose), Math.sin(nose)];
  const [x, y] = far < room ? [b.x - c * room, b.y - s * room] : [q.x, q.y];
  const edge: Point = [b.x - c * goal.r, b.y - s * goal.r];
  return { flown: [[a.x, a.y], [x, y]], ahead: [[x, y], edge], ship: { x, y, nose }, goal };
}

export function paintVoyage(ctx: CanvasRenderingContext2D, d: VoyageDrawn | null, inks: Inks, dpr: number): void {
  if (!d) return;
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.lineCap = "round";
  const line = (at: [Point, Point] | null, ink: string, wide: number) => {
    if (!at) return;
    ctx.beginPath();
    ctx.moveTo(...at[0]);
    ctx.lineTo(...at[1]);
    ctx.strokeStyle = ink;
    ctx.lineWidth = wide;
    ctx.stroke();
  };
  line(d.flown, inks.clear(28, "--text"), 1.6);
  line(d.ahead, inks.clear(95, "--primary"), 2.2);
  ctx.strokeStyle = inks.clear(90, "--primary");
  ctx.lineWidth = 1.3;
  if (d.goal) {
    ctx.beginPath();
    ctx.arc(d.goal.x, d.goal.y, d.goal.r, 0, Math.PI * 2);
    ctx.stroke();
  }
  if (!d.ship) return;
  const { x, y, nose } = d.ship;
  ctx.beginPath();
  ctx.arc(x, y, 13, 0, Math.PI * 2);
  ctx.fillStyle = inks.clear(80, "--bg-sunk");
  ctx.fill();
  ctx.fillStyle = inks.clear(22, "--primary");
  ctx.fill();
  ctx.strokeStyle = inks.clear(90, "--primary");
  ctx.lineWidth = 1.3;
  ctx.stroke();
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(nose);
  ctx.beginPath();
  ctx.moveTo(8, 0);
  ctx.lineTo(-6, 5.6);
  ctx.lineTo(-3, 0);
  ctx.lineTo(-6, -5.6);
  ctx.closePath();
  ctx.fillStyle = inks.clear(100, "--text-strong");
  ctx.fill();
  ctx.restore();
}
