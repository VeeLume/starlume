// A floor on a canvas. Each part of the plan is one path in the plan's own
// centimetres, made once per floor; moving and zooming only changes the
// canvas' transform, so a floor of a hundred thousand points stays smooth.

import type { DoorNeed, Floor } from "$lib/bindings";
import { LOOK } from "./look";
import { middle, type Stage, type View } from "./view";

export interface Plan {
  ground: Path2D;
  /** Ground and steps by how light they are, dark first. */
  tones: [number, Path2D][];
  things: Path2D;
  edges: Path2D;
  /** Which way a flight goes up. */
  climbs: [number, number][][];
  walls: Path2D;
  doors: [DoorNeed | null, Path2D][];
}

type Shape = Floor["ground"];

function add(path: Path2D, shape: Shape): void {
  for (const rings of shape) {
    for (const r of rings) {
      if (r.length < 3) continue;
      path.moveTo(r[0][0], r[0][1]);
      for (let i = 1; i < r.length; i++) path.lineTo(r[i][0], r[i][1]);
      path.closePath();
    }
  }
}

/** How much of the text colour lies in the ground at the floor's own
 *  height, percent, and how that changes with every metre. */
const GROUND = 13;
const PER_METRE = 6.5;
/** Higher is lighter: half a storey shows, and nothing gets as light as a
 *  wall or as dark as no floor. */
export const tone = (rise: number): number => Math.round(GROUND + Math.max(-7, Math.min(12, rise * PER_METRE)));

export function planOf(floor: Floor): Plan {
  const ground = new Path2D();
  add(ground, floor.ground);
  const tones = new Map<number, Path2D>();
  const level = ({ z, shape }: { z: number; shape: Shape }) => {
    const t = tone(z - floor.z);
    let path = tones.get(t);
    if (!path) tones.set(t, (path = new Path2D()));
    add(path, shape);
  };
  floor.levels.forEach(level);
  const things = new Path2D();
  for (const t of floor.things) add(things, t.shape);
  const steps = floor.stairs.flatMap((s) => s.steps);
  // Steps lie over the ground, so they are painted after all of it.
  const flat = [...tones].sort((a, b) => a[0] - b[0]);
  tones.clear();
  steps.forEach(level);
  const edges = new Path2D();
  for (const [a, b] of floor.stairs.flatMap((s) => s.edges)) {
    edges.moveTo(a[0], a[1]);
    edges.lineTo(b[0], b[1]);
  }
  const walls = new Path2D();
  add(walls, floor.walls);
  const doors = new Map<DoorNeed | null, Path2D>();
  for (const d of floor.doors) {
    let path = doors.get(d.needs);
    if (!path) doors.set(d.needs, (path = new Path2D()));
    path.moveTo(d.line[0][0], d.line[0][1]);
    path.lineTo(d.line[1][0], d.line[1][1]);
  }
  return {
    ground,
    tones: [...flat, ...[...tones].sort((a, b) => a[0] - b[0])],
    things,
    edges,
    climbs: floor.stairs.flatMap((s) => (s.way ? [s.way] : [])),
    walls,
    // The plain ones first: a door that needs something is never covered.
    doors: [...doors].sort((a, b) => Number(!!a[0]) - Number(!!b[0])),
  };
}

/** The theme's colours, for a canvas: it knows no variables. */
export interface Inks {
  /** Over the stage's own ground. */
  mix: (percent: number, token?: string) => string;
  /** Over whatever is there. */
  clear: (percent: number, token?: string) => string;
  /** One token over another. */
  of: (percent: number, token: string, under: string) => string;
  /** A token greyed (`strong`: how much of it stays), then over the ground. */
  dim: (percent: number, token: string, strong: number) => string;
}
/** Read once: the theme does not change while a map is open. */
export function inksOf(el: Element): Inks {
  const css = getComputedStyle(el);
  const known = new Map<string, string>();
  const token = (name: string) => {
    let value = known.get(name);
    if (value === undefined) known.set(name, (value = css.getPropertyValue(name).trim()));
    return value;
  };
  const over = (ink: string, percent: number, under: string) =>
    `color-mix(in srgb, ${ink} ${Math.max(0, Math.min(100, percent)).toFixed(1)}%, ${under})`;
  return {
    mix: (percent, name = "--text") => over(token(name), percent, token("--bg-sunk")),
    clear: (percent, name = "--text") => over(token(name), percent, "transparent"),
    of: (percent, name, under) => over(token(name), percent, token(under)),
    dim: (percent, name, strong) => over(over(token(name), strong, token("--text-dim")), percent, token("--bg-sunk")),
  };
}

export function paint(
  ctx: CanvasRenderingContext2D,
  plan: Plan,
  others: Plan[],
  view: View,
  st: Stage,
  dpr: number,
  inks: Inks,
): void {
  const [cx, cy] = middle(st);
  const k = view.s / 100;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  ctx.setTransform(k * dpr, 0, 0, -k * dpr, (cx - view.x * view.s) * dpr, (cy + view.y * view.s) * dpr);
  /** Pixels as plan units. */
  const px = (n: number) => n / k;

  // The other floors as a shadow: where the place goes on above or below.
  ctx.fillStyle = inks.mix(4);
  for (const o of others) ctx.fill(o.ground, "evenodd");

  ctx.fillStyle = inks.mix(GROUND);
  ctx.fill(plan.ground, "evenodd");
  for (const [t, path] of plan.tones) {
    ctx.fillStyle = inks.mix(t);
    ctx.fill(path, "evenodd");
  }
  ctx.fillStyle = inks.mix(20);
  ctx.fill(plan.things, "evenodd");
  if (view.s > 4) {
    ctx.strokeStyle = inks.mix(32);
    ctx.lineWidth = px(Math.min(1, view.s / 10));
    ctx.stroke(plan.things);
  }

  // Step edges run together when far away, so they fade into the tones.
  ctx.globalAlpha = Math.min(1, 0.3 + view.s / 14);
  ctx.strokeStyle = inks.mix(42);
  ctx.lineWidth = Math.max(px(0.6), 5);
  ctx.stroke(plan.edges);
  ctx.globalAlpha = 1;
  if (view.s > 5) climbs(ctx, plan.climbs, px, inks);

  ctx.fillStyle = inks.mix(74);
  ctx.fill(plan.walls, "evenodd");
  // From afar a wall is thinner than a pixel and would fade into the ground.
  if (view.s < 6) {
    ctx.strokeStyle = inks.mix(74);
    ctx.lineWidth = px(0.7 - view.s / 10);
    ctx.stroke(plan.walls);
  }

  ctx.lineCap = "butt";
  for (const [needs, path] of plan.doors) {
    ctx.strokeStyle = needs ? inks.mix(100, LOOK[`door_${needs}`].hue) : inks.mix(50);
    ctx.lineWidth = Math.max(px(needs ? 3.5 : 1.6), needs ? 45 : 26);
    ctx.stroke(path);
  }
}

function climbs(ctx: CanvasRenderingContext2D, ways: Plan["climbs"], px: (n: number) => number, inks: Inks): void {
  const ink = inks.mix(62);
  const head = Math.max(px(5), 22);
  ctx.strokeStyle = ink;
  ctx.fillStyle = ink;
  ctx.lineWidth = Math.max(px(1), 4);
  for (const [a, b] of ways) {
    const far = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (far < head * 1.5) continue;
    const [ux, uy] = [(b[0] - a[0]) / far, (b[1] - a[1]) / far];
    const at = (back: number, side: number): [number, number] => [b[0] - ux * back - uy * side, b[1] - uy * back + ux * side];
    ctx.beginPath();
    ctx.moveTo(a[0], a[1]);
    ctx.lineTo(...at(head * 0.6, 0));
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(b[0], b[1]);
    ctx.lineTo(...at(head, head * 0.45));
    ctx.lineTo(...at(head, -head * 0.45));
    ctx.closePath();
    ctx.fill();
  }
}
