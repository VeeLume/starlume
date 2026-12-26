// Paints a scene (scene.ts) on a canvas, far things first: stars, orbits,
// the star, bodies, the trip, symbols.

import type { Inks } from "../paint";
import { isBody, isMoon, type Node } from "./atlas";
import { turner } from "./camera";
import { ball, ground } from "./globe";
import { GLYPH, glyphOf, type GlyphId } from "./glyphs";
import { GLOBE, type Dot, type Line, type Scene } from "./scene";
import { RAD, clamp, hash, len, sub, unit, type Vec } from "./vec";

type Ctx = CanvasRenderingContext2D;

const FAR_STARS = Array.from({ length: 170 }, (_, i): Vec => {
  const [a, z] = [hash(`a${i}`) * Math.PI * 2, hash(`z${i}`) * 2 - 1];
  const q = Math.sqrt(1 - z * z);
  return [q * Math.cos(a), q * Math.sin(a), z];
});

export function paintSky(ctx: Ctx, scene: Scene, sel: string, inks: Inks, dpr: number): void {
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  farStars(ctx, scene, inks);
  orbits(ctx, scene, sel, inks);
  if (scene.far > 0.02) star(ctx, scene, inks);
  for (const d of scene.docks) stroke(ctx, [d.line], inks.clear(40 * d.alpha), 1.2);
  ctx.setLineDash([2, 3]);
  stroke(ctx, scene.lifts, inks.clear(26 * scene.far), 1);
  ctx.setLineDash([]);
  stroke(ctx, scene.lifts.map(([x, y]): Line => [x - 4, y, x + 4, y]), inks.clear(26 * scene.far), 1);

  for (const q of scene.dots) if (isBody(q.node)) body(ctx, scene, q, inks);
  stroke(ctx, scene.drops, inks.clear(45, "--text-strong"), 1.1);
  ctx.fillStyle = inks.clear(45, "--text-strong");
  for (const [x, y] of scene.drops) disc(ctx, x, y, 2);

  legs(ctx, scene.legs, inks);
  for (const q of scene.dots) {
    if (q.out) arrow(ctx, q.x, q.y, q.out, inks);
    if (!isBody(q.node)) glyph(ctx, q, q.node.id === sel, inks);
    else if (q.node.id === sel && q.r < GLOBE) ring(ctx, q.x, q.y, q.r + 5, inks.clear(100, "--accent"), 1.6);
  }
}

function disc(ctx: Ctx, x: number, y: number, r: number): void {
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fill();
}
function ring(ctx: Ctx, x: number, y: number, r: number, ink: string, wide: number): void {
  ctx.beginPath();
  ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.strokeStyle = ink;
  ctx.lineWidth = wide;
  ctx.stroke();
}
function stroke(ctx: Ctx, lines: Line[], ink: string, wide: number): void {
  if (!lines.length) return;
  ctx.strokeStyle = ink;
  ctx.lineWidth = wide;
  ctx.beginPath();
  for (const [x0, y0, x1, y1] of lines) {
    ctx.moveTo(x0, y0);
    ctx.lineTo(x1, y1);
  }
  ctx.stroke();
}

/** Beside a symbol at the edge: it is farther that way. */
function arrow(ctx: Ctx, x: number, y: number, { to: [ux, uy], reach }: NonNullable<Dot["out"]>, inks: Inks): void {
  const [tx, ty] = [x + ux * reach, y + uy * reach];
  const [bx, by] = [tx - ux * 4.5, ty - uy * 4.5];
  stroke(ctx, [[bx - uy * 4.5, by + ux * 4.5, tx, ty], [bx + uy * 4.5, by - ux * 4.5, tx, ty]], inks.clear(100, "--text-dim"), 1.6); // prettier-ignore
}

function farStars(ctx: Ctx, { view, w, h }: Scene, inks: Inks): void {
  const turn = turner(view);
  const look: [number, number][] = [
    [14, 0.6],
    [24, 0.7],
    [38, 0.9],
  ];
  FAR_STARS.forEach((s, i) => {
    const v = turn(s);
    if (v[2] < 0) return;
    ctx.fillStyle = inks.clear(look[i % 3][0]);
    disc(ctx, w / 2 + v[0] * w * 0.62, h / 2 - v[1] * w * 0.62, look[i % 3][1]);
  });
}

/** Circles around the star and around planets, the far half fainter. */
function orbits(ctx: Ctx, scene: Scene, sel: string, inks: Inks): void {
  const { system, project, place, far, close, view } = scene;
  if (far > 0.02) {
    let top = system.nodes.get(sel);
    while (top?.up) top = system.nodes.get(top.up);
    for (const p of system.planets) {
      const r = len(p.pos);
      const lit = top === p;
      const near = new Path2D();
      const back = new Path2D();
      let was: { x: number; y: number; z: number } | null = null;
      for (let i = 0; i <= 120; i++) {
        const t = (i / 120) * Math.PI * 2;
        const q = project([r * Math.cos(t), r * Math.sin(t), 0]);
        if (was) {
          const half = q.z <= 0 ? near : back;
          half.moveTo(was.x, was.y);
          half.lineTo(q.x, q.y);
        }
        was = q;
      }
      ctx.lineCap = "butt";
      ctx.lineWidth = 1.1;
      ctx.strokeStyle = inks.clear((lit ? 40 : 20) * far);
      ctx.stroke(near);
      ctx.lineWidth = 1;
      ctx.strokeStyle = inks.clear((lit ? 24 : 11) * far);
      ctx.stroke(back);
      ctx.lineCap = "round";
    }
  }
  if (close <= 0.02) return;
  ctx.strokeStyle = inks.clear(14 * close);
  ctx.lineWidth = 1;
  for (const m of system.bodies) {
    const planet = m.up && system.nodes.get(m.up);
    if (!planet) continue;
    const c = place(planet);
    const q = project(c);
    const r = len(sub(place(m), c));
    if (r * view.s > 2400 || q.x < -900 || q.x > scene.w + 900 || q.y < -900 || q.y > scene.h + 900) continue;
    ctx.beginPath();
    for (let i = 0; i <= 90; i++) {
      const t = (i / 90) * Math.PI * 2;
      const p = project([c[0] + r * Math.cos(t), c[1] + r * Math.sin(t), c[2]]);
      ctx.lineTo(p.x, p.y);
    }
    ctx.stroke();
  }
}

function star(ctx: Ctx, { project }: Scene, inks: Inks): void {
  const { x, y } = project([0, 0, 0]);
  for (const [r, a] of [[46, 4], [32, 7], [21, 13], [13, 34]]) { // prettier-ignore
    ctx.fillStyle = inks.clear(a, "--hue-sand");
    disc(ctx, x, y, r);
  }
  ctx.fillStyle = inks.of(70, "--hue-sand", "--text-strong");
  disc(ctx, x, y, 8);
}

const TONES = 26;

function body(ctx: Ctx, scene: Scene, q: Dot, inks: Inks): void {
  const { x, y, r } = q;
  const b = q.node;
  const turn = turner(scene.view);
  const globe = r > GLOBE;
  const level = r < 45 ? 1 : r < 90 ? 2 : r < 330 ? 3 : 4;
  const shape = ball(level);
  const land = ground(b.id, level);
  // A symbol turns its own way, so two planets do not look the same; a globe
  // stands as the game's coordinates have it, or its places would be wrong.
  const spin = globe ? 0 : hash(b.id) * Math.PI * 2;
  const [cs, sn] = [Math.cos(spin), Math.sin(spin)];
  const face = (p: Vec): Vec => turn([p[0] * cs - p[1] * sn, p[0] * sn + p[1] * cs, p[2]]);
  const sun = turn(unit([-b.pos[0], -b.pos[1], -b.pos[2] + 0.001]));
  const light = unit([sun[0], sun[1] + 0.15, sun[2] - 0.5]);

  // Air: a glow that thins out, only on a body that has some.
  if (globe && b.air) {
    for (const [k, a] of [[1.062, 3], [1.04, 5], [1.022, 9], [1.008, 16]]) { // prettier-ignore
      ctx.fillStyle = inks.clear(a, b.hue);
      disc(ctx, x, y, r * k);
    }
  }
  const points = shape.points.map(face);
  const tones: (Path2D | undefined)[] = [];
  shape.faces.forEach((f, i) => {
    const v = face(shape.normals[i]);
    if (v[2] > 0.12) return;
    const [fx, fy, m] = [x + v[0] * r, y - v[1] * r, r * 0.09];
    if (globe && (fx < -m || fx > scene.w + m || fy < -m || fy > scene.h + m)) return;
    const lit = Math.max(0, v[0] * light[0] + v[1] * light[1] + v[2] * light[2]);
    // Far away the star lights it; up close the light stays with the eye,
    // because the files do not say which side has day.
    const t = globe ? 0.3 + 0.52 * land[i] : 0.14 + 0.72 * lit + (land[i] - 0.5) * 0.16 * (0.4 + lit);
    const path = (tones[Math.floor(clamp(t, 0, 0.999) * TONES)] ??= new Path2D());
    f.forEach((p, j) => path[j ? "lineTo" : "moveTo"](x + points[p][0] * r, y - points[p][1] * r));
    path.closePath();
  });
  ctx.globalAlpha = q.alpha;
  ctx.lineWidth = 0.7;
  tones.forEach((path, i) => {
    if (!path) return;
    ctx.fillStyle = ctx.strokeStyle = inks.dim(8 + i * 3.5, b.hue, isMoon(b) ? 46 : 78);
    ctx.fill(path);
    ctx.stroke(path);
  });
  ctx.globalAlpha = 1;
  if (globe) overGlobe(ctx, q, turn, inks);
}

/** Shade towards the edge, and latitude and longitude every 30 degrees. */
function overGlobe(ctx: Ctx, { x, y, r }: Dot, turn: (p: Vec) => Vec, inks: Inks): void {
  const shade = ctx.createRadialGradient(x - 0.28 * r, y - 0.4 * r, 0, x - 0.28 * r, y - 0.4 * r, 1.56 * r);
  shade.addColorStop(0, inks.clear(16, "--text-strong"));
  shade.addColorStop(0.38, inks.clear(0, "--bg-sunk"));
  shade.addColorStop(0.8, inks.clear(50, "--bg-sunk"));
  shade.addColorStop(1, inks.clear(86, "--bg-sunk"));
  ctx.fillStyle = shade;
  disc(ctx, x, y, r + 0.6);

  const line = (at: (u: number) => Vec, steps: number) => {
    let on = false;
    for (let i = 0; i <= steps; i++) {
      const v = turn(at(i / steps));
      if (v[2] < 0) ctx[on ? "lineTo" : "moveTo"](x + v[0] * r, y - v[1] * r);
      on = v[2] < 0;
    }
  };
  const latitude = (deg: number) => (u: number): Vec => [Math.cos(deg * RAD) * Math.cos(u * 2 * Math.PI), Math.cos(deg * RAD) * Math.sin(u * 2 * Math.PI), Math.sin(deg * RAD)];
  ctx.beginPath();
  for (const deg of [-60, -30, 30, 60]) line(latitude(deg), 72);
  for (let deg = 0; deg < 360; deg += 30) {
    line((u) => {
      const a = (u * 160 - 80) * RAD;
      return [Math.cos(a) * Math.cos(deg * RAD), Math.cos(a) * Math.sin(deg * RAD), Math.sin(a)];
    }, 36);
  }
  ctx.lineWidth = 1;
  ctx.strokeStyle = inks.clear(9, "--text-strong");
  ctx.stroke();
  ctx.beginPath();
  line(latitude(0), 72);
  ctx.lineWidth = 1.1;
  ctx.strokeStyle = inks.clear(22, "--text-strong");
  ctx.stroke();
}

/** Straight lines, as quantum travel flies them. */
function legs(ctx: Ctx, lines: Line[], inks: Inks): void {
  const ink = inks.clear(100, "--accent");
  stroke(ctx, lines, ink, 2);
  stroke(
    ctx,
    lines.flatMap(([x0, y0, x1, y1]): Line[] => {
      const d = Math.hypot(x1 - x0, y1 - y0) || 1;
      const [ux, uy] = [(x1 - x0) / d, (y1 - y0) / d];
      const [bx, by] = [x1 - ux * 8, y1 - uy * 8];
      return [
        [bx - uy * 5, by + ux * 5, x1, y1],
        [bx + uy * 5, by - ux * 5, x1, y1],
      ];
    }),
    ink,
    2,
  );
}

const paths = new Map<GlyphId, { fill: Path2D; line: Path2D; both: Path2D }>();
function pathsOf(id: GlyphId) {
  let p = paths.get(id);
  if (!p) paths.set(id, (p = { fill: new Path2D(GLYPH[id].fill), line: new Path2D(GLYPH[id].line), both: new Path2D(GLYPH[id].fill + GLYPH[id].line) }));
  return p;
}
const SIZE: Partial<Record<Node["kind"], number>> = { gateway: 1.12, city: 0.95, station: 0.95, outpost: 0.8, rock: 0.78 };
const INK: Partial<Record<Node["kind"], string>> = { gateway: "--hue-teal", city: "--text-strong", outpost: "--text-strong", station: "--text" };

function glyph(ctx: Ctx, q: Dot, picked: boolean, inks: Inks): void {
  const { x, y, node: n } = q;
  ctx.globalAlpha = picked ? 1 : q.alpha;
  if (n.kind === "marker") {
    ctx.strokeStyle = inks.clear(100, "--text-dim");
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.moveTo(x - 4, y);
    ctx.lineTo(x, y - 4);
    ctx.lineTo(x + 4, y);
    ctx.lineTo(x, y + 4);
    ctx.closePath();
    ctx.stroke();
    ctx.globalAlpha = 1;
    return;
  }
  if (picked) {
    ctx.fillStyle = inks.clear(26, "--accent");
    disc(ctx, x, y, 13);
    ring(ctx, x, y, 13, inks.clear(100, "--accent"), 1.6);
  }
  const p = pathsOf(glyphOf(n));
  const size = (SIZE[n.kind] ?? 0.75) * (picked ? 1.2 : 1);
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(size, size);
  // A dark edge first, so it stands off the ground and the lines.
  if (!picked) {
    if (n.kind === "gateway" || n.kind === "station" || n.kind === "city") {
      ctx.fillStyle = inks.clear(82, "--bg-sunk");
      disc(ctx, 0, 0, 8.5);
    } else {
      ctx.strokeStyle = inks.clear(85, "--bg-sunk");
      ctx.lineWidth = 5;
      ctx.stroke(p.both);
    }
  }
  ctx.fillStyle = ctx.strokeStyle = inks.clear(100, picked ? "--text-strong" : (INK[n.kind] ?? "--text-dim"));
  ctx.fill(p.fill);
  ctx.lineWidth = 1.7;
  ctx.stroke(p.line);
  ctx.restore();
  ctx.globalAlpha = 1;
}

