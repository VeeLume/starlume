// The ground of a planet or moon on its globe: the game's own heights and
// colours, lit from the upper left like on a printed map. Drawn on
// the graphics card into a canvas of its own, which sky.ts lays into the
// picture. It looks through the same light perspective as everything on the
// map (`project` in scene.ts), so a place stands where its ground is.

import type { Inks } from "../paint";
import { EYE, NEAR, axesOf, turner, type View } from "./camera";
import type { Tints } from "./land";
import { clamp, ramp, type Vec } from "./vec";

export interface Relief extends Tints {
  /** Heights around the body, and from its north pole to the south one. */
  wide: number;
  high: number;
  /** m. */
  radius: number;
  /** What 0 and 65535 stand for, m from `radius`. */
  floor: number;
  ceiling: number;
  /** Between these lies nearly all of the ground, m. */
  usual: [number, number];
  /** How steep the ground is on the whole, m per m. */
  steep: number;
  heights: Uint16Array;
  /** How much brighter its colours are shown. */
  gain: number;
}

/** Out of the bytes Rust packs (`Relief::packed`); none: no ground. */
export function reliefOf(bytes: ArrayBuffer): Relief | null {
  if (!bytes.byteLength) return null;
  const [wide, high, tinted, frozen] = new Uint32Array(bytes, 0, 4);
  const [radius, floor, ceiling, low, top] = new Float32Array(bytes, 16, 5);
  const heights = new Uint16Array(bytes, 36, wide * high);
  const tints = new Uint8Array(bytes, 36 + wide * high * 2, tinted * tinted * 2);
  const steep = steepness(heights, wide, high) * ((ceiling - floor) / 65535 / radius);
  return { wide, high, radius, floor, ceiling, usual: [low, top], steep, heights, tinted, tints, frozen: frozen > 0, gain: gainOf(tints) };
}

/** Ground is dark where the sun is bright; a map has no sun. Every body is
 *  shown about as bright, dry ground of `LIGHT` on the whole. */
const LIGHT = 0.5;
export function gainOf(tints: Uint8Array): number {
  let [sum, count] = [0, 0];
  for (let i = 0; i < tints.length; i += 4 * 61) {
    if (tints[i + 3] > 127) continue;
    sum += tints[i] * 0.3 + tints[i + 1] * 0.59 + tints[i + 2] * 0.11;
    count++;
  }
  return count ? clamp((LIGHT * 255 * count) / Math.max(sum, 1), 0.8, 2.6) : 1;
}

/** So many steps around a body is how fine its steepness is measured: rough
 *  ground is the steeper the closer one looks. */
const AROUND = 2048;
/** The root mean square slope, in steps of height per radius. Of the middle
 *  latitudes, from every so many heights: that says enough. */
function steepness(heights: Uint16Array, wide: number, high: number): number {
  const by = Math.max(1, Math.round(wide / AROUND));
  const angle = (2 * Math.PI * by) / wide;
  let [sum, count] = [0, 0];
  for (let y = high >> 2; y < (high * 3) >> 2; y += 4 * by) {
    const across = angle * Math.sin(((y + 0.5) / high) * Math.PI);
    for (let x = 0; x < wide - by; x += 4 * by) {
      const i = y * wide + x;
      sum += ((heights[i + by] - heights[i]) / across) ** 2 + ((heights[i + wide * by] - heights[i]) / angle) ** 2;
      count++;
    }
  }
  return Math.sqrt(sum / Math.max(count, 1));
}

/** A globe in the picture. */
export interface Globe {
  relief: Relief;
  /** Its middle in the camera's axes (right, up, away) and its radius, px. */
  middle: Vec;
  r: number;
  view: Pick<View, "yaw" | "pitch" | "roll">;
  /** The picture, and where the camera looks in it, px. */
  w: number;
  h: number;
  look: [number, number];
  dpr: number;
  hue: string;
  /** How much of the hue its ground has, percent. */
  strong: number;
  air: boolean;
  /** The way to the star, in the body's frame; `null`: light all around. */
  sun: Vec | null;
}

/** How ground is inked, for the globe and for what lies around a place on it
 *  (outside/draw.ts): both have to look the same where one becomes the other.
 *  All ways are in the camera's axes. */
export const INKED = `
uniform float raise;
uniform vec3 dark, land, sea, bright;
uniform float round_, gain, known;
// The way to the star, in the camera's axes, and how dark the night is.
uniform vec3 star, dusk;
uniform float night;
const float PI = 3.141592653589793;
// A slope as it is shown, seen in steps this wide (radians of the body).
// From far off a real mountain is flat: raised, the more the farther. On the
// ground it is as steep as it is.
vec2 raised(vec2 slope, float wide) {
  slope *= max(1.0, raise * pow(wide * ${AROUND.toFixed(1)} / (2.0 * PI), 0.6));
  // A cliff is no brighter than a steep slope.
  return slope / sqrt(1.0 + dot(slope, slope));
}
// n is up there, rough the slope's own up, rise how high it is, 0 to 1; tint
// is the ground's colour, and how much water is over it.
vec3 inked(vec3 n, vec3 rough, float rise, vec4 tint, vec3 middle, float r) {
  vec3 sun = normalize(vec3(-0.6, 0.62, -0.5));
  float lit = dot(rough, sun) - dot(n, sun);
  // Where the colours are not known, higher ground is lighter.
  float tone = known > 0.5 ? 0.78 + 0.12 * rise + 0.8 * lit : 0.2 + 0.36 * rise + 0.62 * lit;
  // Lighter, but no other colour: as far as its strongest part goes.
  vec3 lighter = tint.rgb * min(gain, 1.0 / max(max(tint.r, max(tint.g, tint.b)), 0.01));
  vec3 soil = known > 0.5 ? mix(lighter, sea, smoothstep(0.0, 1.0, tint.a)) : land;
  vec3 ink = mix(dark, soil, clamp(tone, 0.05, 1.0));
  ink = mix(ink, bright, clamp(tone - 1.0, 0.0, 0.4));
  // A ball is darker towards its edge.
  vec3 far = middle + vec3(0.0, 0.0, ${EYE.toFixed(1)});
  float flat_ = sqrt(max(1.0 - r * r / dot(far, far), 0.1));
  float shade = length(n.xy / flat_ - vec2(-0.28, 0.4)) / 1.56;
  ink = mix(ink, bright, 0.1 * round_ * (1.0 - smoothstep(0.0, 0.38, shade)));
  ink = mix(ink, dark, round_ * (0.5 * smoothstep(0.38, 0.8, shade) + 0.34 * smoothstep(0.8, 1.0, shade)));
  // Day and night. The hills keep the map's light: also in the dark one has
  // to see where they are.
  float high = dot(n, star);
  ink = mix(ink, dusk, night * 0.34 * exp(-high * high / 0.008));
  return mix(ink, dark, night * smoothstep(0.1, -0.16, high));
}`;
/** What `inked` needs to know of a body, by its uniforms' names; `r`: its
 *  radius in the picture, px. */
export function soilOf(relief: Pick<Relief, "steep" | "gain" | "frozen" | "tinted">, hue: string, strong: number, r: number, rgb: (ink: string) => Vec, inks: Inks, star: Vec | null) {
  // Close to the ground there is no ball to be seen any more.
  const round_ = 1 - ramp(Math.log(r), Math.log(2500), Math.log(20000));
  return {
    // A flat moon shows its hills, a rough planet is not all noise.
    raise: clamp(0.3 / relief.steep, 2, 16),
    dark: rgb(inks.clear(100, "--bg-sunk")),
    land: rgb(inks.dim(100, hue, strong)),
    sea: rgb(relief.frozen ? inks.dim(88, "--hue-sky", 14) : inks.dim(44, "--hue-sky", 70)),
    // A dark ball is hard to see; the ground itself may be darker.
    gain: 1 + (relief.gain - 1) * (0.5 + 0.5 * round_),
    known: relief.tinted ? 1 : 0,
    bright: rgb(inks.clear(100, "--text-strong")),
    round_,
    star: star ?? ([0, 0, 1] as Vec),
    dusk: rgb(inks.clear(100, "--hue-apricot")),
    night: star ? 0.44 + 0.2 * round_ : 0,
  };
}

const EVERYWHERE = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID == 1 ? 3 : -1, gl_VertexID == 2 ? 3 : -1), 0.0, 1.0); }`;

const LOOK = `#version 300 es
precision highp float;
uniform highp sampler2D heights;
uniform sampler2D tints;
uniform vec3 middle;
uniform float r;
uniform mat3 turn;
uniform vec2 look;
uniform float dpr;
uniform float radius;
uniform vec2 usual;
uniform vec3 glow;
uniform float air;
out vec4 o;
${INKED}
const float EYE = ${EYE.toFixed(1)};
const float NEAR = ${NEAR.toFixed(1)};

vec2 spot(vec3 d) { return vec2(atan(d.y, d.x) / (2.0 * PI), acos(clamp(d.z, -1.0, 1.0)) / PI); }
float height(vec3 d, float lod) { return textureLod(heights, spot(d), lod).r; }

void main() {
  vec2 p = gl_FragCoord.xy / dpr - look;
  // Where the line of sight meets the ball: camera's axes, the eye at -EYE.
  vec3 way = vec3(p, EYE);
  vec3 from = vec3(p, 0.0) - middle;
  float a = dot(way, way), b = dot(from, way), c = dot(from, from) - r * r;
  float root = b * b - a * c;
  float t = (-b - sqrt(max(root, 0.0))) / a;
  // How far out on the ball this is seen, 1 at its edge.
  float out_ = sqrt(max(dot(from, from) - b * b / a, 0.0)) / r;
  vec3 n = (from + way * t) / r;
  bool hit = root > 0.0 && t * EYE >= -NEAR;
  float k = EYE / (EYE + max(t * EYE, -NEAR));
  // What is closer to the eye than NEAR is not magnified any further.
  float most = EYE / (EYE - NEAR);
  vec2 q = p / most - middle.xy;
  float up = r * r - dot(q, q);
  if (!hit && up > 0.0 && middle.z - sqrt(up) < -NEAR) {
    hit = true;
    k = most;
    out_ = 0.0;
    n = vec3(q, -sqrt(up)) / r;
  }
  if (!hit) {
    float haze = root > 0.0 ? 0.0 : air * 0.34 * exp(-(out_ - 1.0) / 0.017) * smoothstep(1.075, 1.03, out_);
    o = vec4(glow * haze, haze);
    return;
  }

  vec3 d = n * turn;
  // A step on the ground: a height of the map, or a pixel where that is more.
  float grain = 2.0 * PI / float(textureSize(heights, 0).x);
  vec3 eye = normalize(vec3(0.0, 0.0, -EYE) - middle - n * r);
  float pixel = 1.0 / (r * k * dpr) / max(dot(n, eye), 0.25);
  float far = max(grain, pixel);
  float lod = log2(far / grain);
  vec3 east = abs(d.z) > 0.9999 ? vec3(1.0, 0.0, 0.0) : normalize(vec3(-d.y, d.x, 0.0));
  vec3 north = cross(d, east);
  vec2 slope = vec2(
    height(normalize(d + east * far), lod) - height(normalize(d - east * far), lod),
    height(normalize(d + north * far), lod) - height(normalize(d - north * far), lod)
  ) / (2.0 * far * radius);
  slope = raised(slope, far);
  vec3 rough = turn * normalize(d - east * slope.x - north * slope.y);
  float rise = clamp((height(d, lod) - usual.x) / max(usual.y - usual.x, 1.0), 0.0, 1.0);
  // Its rows are as fine as its columns only at the equator.
  float fine = log2(max(pixel * float(textureSize(tints, 0).x) / (2.0 * PI), 1.0));
  vec3 ink = inked(n, rough, rise, textureLod(tints, spot(d), fine), middle, r);
  float whole = clamp((1.0 - out_) * r * k * dpr + 0.5, 0.0, 1.0);
  o = vec4(ink * whole, whole);
}`;

/** The camera's axes as the shader takes them, column by column. */
function columns(view: Globe["view"]): number[] {
  const [right, up, away] = axesOf(view);
  return [0, 1, 2].flatMap((i) => [right[i], up[i], away[i]]);
}

/** Larger than this (px) one is so close to the ground that it is all around,
 *  and the squares around a place cover the picture. */
export const DEEP = 2e5;

export class ReliefPainter {
  readonly canvas = document.createElement("canvas");
  #gl: WebGL2RenderingContext;
  #at: (name: string) => WebGLUniformLocation | null;
  #program: WebGLProgram;
  /** The heights on the card: of the body looked at. */
  #held: { of: Relief; textures: WebGLTexture[] } | null = null;
  #inks = new Map<string, [number, number, number]>();
  #dot = document.createElement("canvas").getContext("2d", { willReadFrequently: true });

  /** `null` where the graphics card cannot do it. */
  static make(): ReliefPainter | null {
    try {
      return new ReliefPainter();
    } catch (e) {
      console.warn("no relief on the globes:", e);
      return null;
    }
  }

  private constructor() {
    const gl = this.canvas.getContext("webgl2", { antialias: false, depth: false });
    // Heights are whole floats, and smaller copies of them are made there.
    if (!gl?.getExtension("OES_texture_float_linear") || !gl.getExtension("EXT_color_buffer_float")) throw new Error("no float textures");
    const program = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, EVERYWHERE], [gl.FRAGMENT_SHADER, LOOK]] as const) {
      const shader = gl.createShader(kind)!;
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      const why = (gl.getAttachedShaders(program) ?? []).map((s) => gl.getShaderInfoLog(s)).join("");
      throw new Error(why || (gl.getProgramInfoLog(program) ?? "shader"));
    }
    const known = new Map<string, WebGLUniformLocation | null>();
    this.#at = (name) => {
      if (!known.has(name)) known.set(name, gl.getUniformLocation(program, name));
      return known.get(name)!;
    };
    this.#gl = gl;
    this.#program = program;
  }

  /** The card was reset, or taken away: this one draws nothing any more. */
  get lost(): boolean {
    return this.#gl.isContextLost();
  }

  /** Paints the globe as large as the picture, `canvas` then holds it. */
  paint(g: Globe, inks: Inks): void {
    const gl = this.#gl;
    const [cw, ch] = [Math.round(g.w * g.dpr), Math.round(g.h * g.dpr)];
    if (this.canvas.width !== cw) this.canvas.width = cw;
    if (this.canvas.height !== ch) this.canvas.height = ch;
    gl.viewport(0, 0, cw, ch);
    gl.useProgram(this.#program);
    if (this.#held?.of !== g.relief) this.#hold(g.relief);
    const at = this.#at;
    gl.uniform3f(at("middle"), ...g.middle);
    gl.uniform1f(at("r"), g.r);
    gl.uniformMatrix3fv(at("turn"), false, columns(g.view));
    gl.uniform2f(at("look"), g.look[0], ch / g.dpr - g.look[1]);
    gl.uniform1f(at("dpr"), g.dpr);
    gl.uniform1f(at("radius"), g.relief.radius);
    gl.uniform2f(at("usual"), ...g.relief.usual);
    const soil = soilOf(g.relief, g.hue, g.strong, g.r, this.rgb, inks, g.sun && turner(g.view)(g.sun));
    gl.uniform1i(at("tints"), 1);
    for (const n of ["raise", "round_", "gain", "known", "night"] as const) gl.uniform1f(at(n), soil[n]);
    for (const ink of ["dark", "land", "sea", "bright", "star", "dusk"] as const) gl.uniform3f(at(ink), ...soil[ink]);
    gl.uniform3f(at("glow"), ...this.rgb(inks.clear(100, g.hue)));
    gl.uniform1f(at("air"), g.air ? 1 - ramp(Math.log(g.r), Math.log(2e4), Math.log(DEEP)) : 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  #hold(of: Relief): void {
    const gl = this.#gl;
    for (const t of this.#held?.textures ?? []) gl.deleteTexture(t);
    const smaller = () => {
      gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    };
    const tints = gl.createTexture();
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, tints);
    const [across, colours] = of.tinted ? [of.tinted, of.tints] : [2, new Uint8Array(8)];
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, across, across / 2, 0, gl.RGBA, gl.UNSIGNED_BYTE, colours);
    smaller();
    const texture = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    const step = (of.ceiling - of.floor) / 65535;
    const metres = Float32Array.from(of.heights, (v) => of.floor + v * step);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R32F, of.wide, of.high, 0, gl.RED, gl.FLOAT, metres);
    smaller();
    this.#held = { of, textures: [texture, tints] };
  }

  /** An ink as numbers, 0 to 1: painted once and read back. */
  readonly rgb = (ink: string): Vec => {
    let rgb = this.#inks.get(ink);
    if (!rgb) {
      const dot = this.#dot!;
      dot.clearRect(0, 0, 1, 1);
      dot.fillStyle = ink;
      dot.fillRect(0, 0, 1, 1);
      const [r, g, b] = dot.getImageData(0, 0, 1, 1).data;
      this.#inks.set(ink, (rgb = [r / 255, g / 255, b / 255]));
    }
    return rgb;
  };

  /** Gives the graphics card its memory back. */
  free(): void {
    this.#gl.getExtension("WEBGL_lose_context")?.loseContext();
  }
}
