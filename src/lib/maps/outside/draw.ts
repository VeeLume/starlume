// Draws a place from outside as a hologram: dark surfaces, thin bright lines
// where depth or direction changes. The shapes are drawn once, into a picture
// of directions and distances; light, corners and lines all come from that
// one, so a station of millions of triangles costs one pass.
//
// Imports three, so it is imported itself only when a place is opened.

import {
  BufferAttribute,
  BufferGeometry,
  Camera,
  Color,
  DataArrayTexture,
  DoubleSide,
  FloatType,
  GLSL3,
  Group,
  HalfFloatType,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  InstancedMesh,
  LinearFilter,
  Matrix3,
  Matrix4,
  Mesh,
  NearestFilter,
  PerspectiveCamera,
  PlaneGeometry,
  Points,
  RGBAFormat,
  RedFormat,
  Scene,
  ShaderMaterial,
  UnsignedByteType,
  Vector2,
  Vector3,
  Vector4,
  WebGLRenderer,
  WebGLRenderTarget,
} from "three";
import { inPlace, into, type Frame, type Land } from "$lib/maps/star/land";
import { INKED, type Relief, type soilOf } from "$lib/maps/star/relief";
import { len, type Vec } from "$lib/maps/star/vec";
import { holeIn, type Hole, type Look, type Outside } from "./model";

/** sRGB, 0 to 1. */
export type Ink = [number, number, number];
export interface Inks {
  dark: Ink;
  lit: Ink;
  line: Ink;
}

const SHAPES = {
  vertexShader: `out vec3 vWorld; out float vFar;
void main() {
  vec4 w = modelMatrix * instanceMatrix * vec4(position, 1.0);
  vWorld = w.xyz;
  vec4 v = viewMatrix * w;
  vFar = -v.z;
  gl_Position = projectionMatrix * v;
}`,
  // The shapes carry no normals: each triangle's own is what a hologram needs.
  fragmentShader: `in vec3 vWorld; in float vFar;
layout(location = 0) out vec4 o;
layout(location = 1) out vec4 earth;
uniform float shown;
void main() {
  // It comes in grain by grain; twice the size, that is a fade.
  if (shown < 1.0 && fract(52.9829189 * fract(dot(floor(gl_FragCoord.xy), vec2(0.06711056, 0.00583715)))) >= shown) discard;
  o = vec4(normalize(cross(dFdx(vWorld), dFdy(vWorld))), vFar);
  earth = vec4(0.0);
}`,
};

/** Steps along a side of the ground's squares, as it is drawn. */
const STEPS = 192;
/** So many holes the ground can have at once (`HOLES` in Rust), and how far
 *  down (m) one sees what is in them. */
const HOLES = 48;
const PIT = 120;
// The ground around a point, out of its squares of heights (star/land.ts).
// `p` is a point of the flat plane there, in m. How high the ground is there
// comes out the same from every square's triangles, so where two squares
// meet or lie over each other there is nothing to see.
const HEIGHTS = `
uniform highp sampler2DArray heights;
uniform float reach, squares, base;
uniform vec3 down; // where that point is, from the body's middle, in its frame
float of(vec2 p, float k) {
  return textureLod(heights, vec3((p * exp2(k) / reach + 1.0) * 0.5, k), 0.0).r;
}
// Between two squares, the coarser one at the finer one's edge.
float finest(vec2 p) {
  float t = log2(reach / max(max(abs(p.x), abs(p.y)), 1e-3));
  return clamp(floor(t) - 1.0 + smoothstep(0.0, 0.35, fract(t)), 0.0, squares - 1.0);
}
float height(vec2 p, float t) {
  float k = floor(t), f = t - k;
  float h = of(p, k);
  return f > 0.0 ? mix(h, of(p, min(k + 1.0, squares - 1.0)), f) : h;
}
`;
const EARTH = {
  vertexShader: `in float square; out vec2 vP; out float vFar, vPit; out vec3 vAt;
${HEIGHTS}
void main() {
  vec2 p = position.xy * reach * exp2(-square);
  float h = height(p, finest(p));
  // As it is: a million metres and back would leave no centimetres.
  vec3 way = down + vec3(p, 0.0);
  float far = length(way);
  float more = (dot(p, p) + 2.0 * dot(p, down.xy)) / (far + base);
  float k = (h - more) / far;
  vP = p;
  vAt = vec3(p, 0.0) * (1.0 + k) + down * k;
  vec4 v = viewMatrix * vec4(vAt, 1.0);
  vFar = -v.z;
  gl_Position = projectionMatrix * v;
  vec4 pit = projectionMatrix * (v - vec4(0.0, 0.0, ${PIT.toFixed(1)}, 0.0));
  vPit = pit.z / pit.w * 0.5 + 0.5;
}`,
  fragmentShader: `in vec2 vP; in float vFar, vPit; in vec3 vAt;
layout(location = 0) out vec4 o;
layout(location = 1) out vec4 earth;
${INKED}
${HEIGHTS}
uniform highp sampler2DArray tints;
uniform mat3 seen; // right, up and away, from the ground's frame
uniform vec3 eye;
uniform vec3 middle; // of the body in the picture, and its radius, px
uniform float r, radius, side, mpp, shown;
uniform vec2 usual;
uniform vec4 holes[${HOLES * 3}];
uniform int holed;
bool open(vec4 p) {
  for (int i = 0; i < holed * 3; i += 3) {
    if (all(lessThan(abs(vec3(dot(holes[i], p), dot(holes[i + 1], p), dot(holes[i + 2], p))), vec3(1.0)))) return true;
  }
  return false;
}
void main() {
  float cover = shown * (1.0 - smoothstep(0.6, 0.98, length(vP) / reach));
  if (cover < 0.004) discard;
  gl_FragDepth = gl_FragCoord.z;
  if (open(vec4(vAt, 1.0))) {
    // Dark, but for what stands in it.
    gl_FragDepth = clamp(vPit, gl_FragCoord.z, 1.0);
    o = vec4(normalize(down), vFar);
    earth = vec4(dark, cover);
    return;
  }
  vec3 n = normalize(down + vec3(vP, 0.0));
  float pixel = vFar * mpp / max(dot(n, normalize(eye - vec3(vP, 0.0))), 0.25);
  float grain = 2.0 * reach / side;
  float t = clamp(min(finest(vP), log2(grain / pixel)), 0.0, squares - 1.0);
  float far = max(grain * exp2(-t), pixel);
  vec2 slope = vec2(
    height(vP + vec2(far, 0.0), t) - height(vP - vec2(far, 0.0), t),
    height(vP + vec2(0.0, far), t) - height(vP - vec2(0.0, far), t)
  ) / (2.0 * far);
  vec3 tilt = vec3(raised(slope, far / radius), 0.0);
  vec3 rough = normalize(n - tilt + n * dot(n, tilt));
  float rise = clamp((base + height(vP, t) - radius - usual.x) / max(usual.y - usual.x, 1.0), 0.0, 1.0);
  o = vec4(rough, vFar);
  float k = floor(t);
  vec2 at = vP * exp2(k) / reach;
  vec4 tint = mix(
    texture(tints, vec3((at + 1.0) * 0.5, k)),
    texture(tints, vec3((at * 2.0 + 1.0) * 0.5, min(k + 1.0, squares - 1.0))),
    k < squares - 1.0 ? t - k : 0.0);
  earth = vec4(inked(seen * n, seen * rough, rise, tint, middle, r), cover);
}`,
};
const QUAD = `out vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }`;
const LOOK = `precision highp float;
in vec2 vUv; out vec4 o;
uniform sampler2D t, soil; uniform vec2 px; uniform float mpp; uniform vec3 sun; uniform vec3 dark, lit, line; uniform vec2 deep;
vec4 at(vec2 d) { return texture(t, vUv + d * px); }
void main() {
  vec4 c = at(vec2(0.0));
  if (c.w == 0.0) { o = vec4(0.0); return; }
  vec4 earth = texture(soil, vUv);
  bool ground = earth.a > 0.0;
  float size = mpp * c.w; // metres a pixel covers here
  float edge = 0.0;
  // The ground lies flat: how much farther it is from pixel to pixel.
  vec2 lie = vec2(0.0);
  // The second difference of the depth: a slanted wall is no edge.
  for (int i = 0; i < 2; i++) {
    vec2 d = i == 0 ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
    vec4 a = at(d), b = at(-d);
    if (a.w == 0.0 || b.w == 0.0) { edge = 1.0; continue; }
    if (ground) { lie += d * (abs(a.w - c.w) < abs(b.w - c.w) ? a.w - c.w : c.w - b.w); continue; }
    edge = max(edge, 0.7 * smoothstep(3.0, 12.0, abs(a.w + b.w - 2.0 * c.w) / size));
    edge = max(edge, 0.3 * smoothstep(0.9, 0.5, min(dot(c.xyz, a.xyz), dot(c.xyz, b.xyz))));
  }
  // How shut in it is: what stands in front of it close by.
  float shut = 0.0;
  for (int r = 0; r < 4; r++) for (int d = 0; d < 8; d++) {
    float turn = float(d) * 0.785 + float(r) * 0.4, far = float(4 << r);
    vec2 to = vec2(cos(turn), sin(turn)) * far;
    vec4 q = at(to);
    if (q.w == 0.0) continue;
    float over = (c.w + dot(lie, to) - q.w) / size;
    shut += smoothstep(1.0, 4.0, over) * (1.0 - smoothstep(far * 4.0, far * 10.0, over));
  }
  float open = 1.0 - 0.8 * shut / 32.0;
  if (ground) {
    // Inked already, like the globe it is a part of.
    vec3 ink = earth.rgb * mix(1.0, open, 0.8);
    o = vec4(mix(pow((ink + 0.055) / 1.055, vec3(2.4)), ink / 12.92, lessThan(ink, vec3(0.04045))), earth.a);
    return;
  }
  // From far off lines would fill whole surfaces.
  float fine = 1.0 - 0.75 * smoothstep(1.0, 7.0, size * 2.0);
  float light = 0.10 + 0.80 * max(dot(c.xyz, sun), 0.0) + 0.10 * c.z;
  float haze = clamp((c.w - deep.x) / (deep.y - deep.x), 0.0, 1.0);
  vec3 ink = mix(dark, lit, clamp(light * open, 0.0, 1.0));
  ink = mix(ink, line, edge * fine * (1.0 - 0.45 * haze));
  o = vec4(mix(ink, dark, 0.35 * haze), 1.0);
}`;
const SHOW = `precision highp float;
in vec2 vUv; out vec4 o; uniform sampler2D t;
void main() {
  vec4 c = texture(t, vUv);
  vec3 s = mix(1.055 * pow(max(c.rgb, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055, c.rgb * 12.92, lessThan(c.rgb, vec3(0.0031308)));
  o = vec4(s * c.a, c.a);
}`;
// One pixel per mark: whether something stands in front of it.
const HIDDEN = {
  vertexShader: `uniform sampler2D t; uniform mat4 see; uniform float n; out float vShown;
void main() {
  vec4 p = see * vec4(position, 1.0);
  vec2 at = p.xy / p.w * 0.5 + 0.5;
  float d = textureLod(t, clamp(at, 0.0, 1.0), 0.0).w;
  vShown = d == 0.0 || p.w < d + SLACK ? 1.0 : 0.0;
  gl_Position = vec4((float(gl_VertexID) + 0.5) / n * 2.0 - 1.0, 0.0, 0.0, 1.0);
  gl_PointSize = 1.0;
}`,
  fragmentShader: `precision highp float; in float vShown; out vec4 o; void main() { o = vec4(vShown, 0.0, 0.0, 1.0); }`,
};
/** A mark sits in its hangar, not on the wall: so far in (m) it still shows. */
const SLACK = 70;

/** The ground of a body close by, and how it is inked this time. The picture
 *  is looked at in its frame. */
export interface Earth {
  land: Land;
  /** Where the place on it stands. */
  place: Frame | null;
  /** How low and how high the ground of that body usually is, m. */
  usual: Relief["usual"];
  soil: ReturnType<typeof soilOf>;
  /** The body's middle in the picture's axes (right, up, away) and its
   *  radius there, px. */
  middle: Vec;
  r: number;
  /** How far it has come in, 0 to 1. */
  shows: number;
}

/** Such ground on the graphics card. */
interface Squares {
  of: Land;
  material: ShaderMaterial;
  meshes: Mesh[];
  heights: DataArrayTexture;
  tints: DataArrayTexture;
}

export class Hologram {
  readonly canvas: HTMLCanvasElement;
  readonly #gl: WebGLRenderer;
  readonly #shapes = new Scene();
  /** The place itself, in its own frame. */
  readonly #stands = new Group();
  readonly #quad = new Mesh(new PlaneGeometry(2, 2));
  readonly #flat = new Scene();
  readonly #still = new Camera();
  readonly #camera = new PerspectiveCamera();
  readonly #depth = new WebGLRenderTarget(1, 1, { count: 2, type: FloatType, minFilter: NearestFilter, magFilter: NearestFilter });
  readonly #ink = new WebGLRenderTarget(1, 1, { type: HalfFloatType, depthBuffer: false });
  readonly #solid = new ShaderMaterial({ glslVersion: GLSL3, ...SHAPES, side: DoubleSide, uniforms: { shown: { value: 1 } } });
  #earth: Squares | null = null;
  readonly #look: ShaderMaterial;
  readonly #show: ShaderMaterial;
  #marks: { points: Points<BufferGeometry, ShaderMaterial>; scene: Scene; out: WebGLRenderTarget; n: number } | null = null;
  #place: { middle: Vec; radius: number; holes: Hole[] } = { middle: [0, 0, 0], radius: 1, holes: [] };
  #size = { w: 1, h: 1, dpr: 0 };
  #gone = false;

  constructor(canvas: HTMLCanvasElement, inks: Inks) {
    this.canvas = canvas;
    // What the ground is inked like needs no more than a screen does.
    this.#depth.textures[1].type = UnsignedByteType;
    this.#gl = new WebGLRenderer({ canvas, alpha: true, antialias: false, powerPreference: "high-performance" });
    this.#gl.autoClear = false;
    this.#gl.setClearColor(0, 0);
    const ink = (c: Ink) => new Color().setRGB(...c, "srgb");
    this.#look = new ShaderMaterial({
      glslVersion: GLSL3,
      vertexShader: QUAD,
      fragmentShader: LOOK,
      depthTest: false,
      uniforms: {
        t: { value: this.#depth.textures[0] },
        soil: { value: this.#depth.textures[1] },
        px: { value: new Vector2() },
        mpp: { value: 1 },
        sun: { value: new Vector3() },
        deep: { value: new Vector2(0, 1) },
        dark: { value: ink(inks.dark) },
        lit: { value: ink(inks.lit) },
        line: { value: ink(inks.line) },
      },
    });
    this.#show = new ShaderMaterial({ glslVersion: GLSL3, vertexShader: QUAD, fragmentShader: SHOW, depthTest: false, uniforms: { t: { value: this.#ink.texture } } });
    this.#quad.frustumCulled = false;
    this.#flat.add(this.#quad);
    this.#stands.matrixAutoUpdate = false;
    this.#shapes.add(this.#stands);
  }

  /** What it shows, instead of what it did. */
  load(place: Outside, marks: Vec[]) {
    this.#drop();
    this.#place = place;
    const [at, box] = [new Matrix4(), new Matrix4()];
    for (const s of place.shapes) {
      const g = new BufferGeometry();
      g.setAttribute("position", new BufferAttribute(s.corners, 3, true));
      const few = s.corners.length / 3 < 65536;
      g.setIndex(new BufferAttribute(few ? Uint16Array.from(s.indices) : s.indices, 1));
      const n = s.parts.length / 12;
      const mesh = new InstancedMesh(g, this.#solid, n);
      mesh.frustumCulled = false;
      box.makeScale(...s.size).setPosition(...s.low);
      for (let i = 0; i < n; i++) {
        const m = s.parts.subarray(i * 12, i * 12 + 12);
        at.set(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11], 0, 0, 0, 1).multiply(box);
        mesh.setMatrixAt(i, at);
      }
      this.#stands.add(mesh);
    }
    if (!marks.length) return;
    const g = new BufferGeometry();
    g.setAttribute("position", new BufferAttribute(new Float32Array(marks.flat()), 3));
    const points = new Points(
      g,
      new ShaderMaterial({
        glslVersion: GLSL3,
        ...HIDDEN,
        defines: { SLACK: SLACK.toFixed(1) },
        depthTest: false,
        uniforms: { t: { value: this.#depth.texture }, see: { value: new Matrix4() }, n: { value: marks.length } },
      }),
    );
    points.frustumCulled = false;
    const scene = new Scene();
    scene.add(points);
    this.#marks = { points, scene, n: marks.length, out: new WebGLRenderTarget(marks.length, 1, { type: UnsignedByteType, minFilter: NearestFilter, magFilter: NearestFilter, depthBuffer: false }) };
  }

  /** The shapes go, the ground stays. */
  clear() {
    this.#drop();
  }

  /** This ground instead of another; `null`: none. */
  #ground(land: Land | null): Squares | null {
    if (this.#earth?.of === land) return this.#earth;
    if (this.#earth) {
      for (const m of this.#earth.meshes) {
        this.#shapes.remove(m);
        m.geometry.dispose();
      }
      this.#earth.material.dispose();
      this.#earth.heights.dispose();
      this.#earth.tints.dispose();
      this.#earth = null;
    }
    if (!land) return null;
    const [squares, each] = [land.spans.length, land.side * land.side];
    const metres = new Float32Array(squares * each);
    land.spans.forEach(([low, high], k) => {
      const step = (high - low) / 65535;
      for (let i = k * each; i < (k + 1) * each; i++) metres[i] = low + land.heights[i] * step;
    });
    const heights = new DataArrayTexture(metres, land.side, land.side, squares);
    heights.format = RedFormat;
    heights.type = FloatType;
    heights.minFilter = heights.magFilter = LinearFilter;
    heights.needsUpdate = true;
    const side = land.tinted || 1;
    const tints = new DataArrayTexture(land.tinted ? land.tints : new Uint8Array(squares * 4), side, side, squares);
    tints.format = RGBAFormat;
    tints.type = UnsignedByteType;
    tints.minFilter = tints.magFilter = LinearFilter;
    tints.needsUpdate = true;
    const down = inPlace(land, land.at);
    const uniforms: Record<string, { value: unknown }> = {
      heights: { value: heights },
      tints: { value: tints },
      reach: { value: land.reach },
      squares: { value: squares },
      side: { value: land.side },
      base: { value: len(land.at) },
      radius: { value: land.radius },
      down: { value: new Vector3(...down) },
      seen: { value: new Matrix3() },
      eye: { value: new Vector3() },
      middle: { value: new Vector3() },
      usual: { value: new Vector2() },
      holes: { value: Array.from({ length: HOLES * 3 }, () => new Vector4()) },
      holed: { value: 0 },
    };
    for (const name of ["r", "mpp", "shown", "raise", "round_", "gain", "known", "night"]) uniforms[name] = { value: 1 };
    for (const name of ["dark", "land", "sea", "bright", "star", "dusk"]) uniforms[name] = { value: new Vector3() };
    const material = new ShaderMaterial({ glslVersion: GLSL3, ...EARTH, side: DoubleSide, uniforms });
    const mesh = (hole: boolean, of: number[]) => {
      const m = new Mesh(square(hole, of), material);
      m.frustumCulled = false;
      this.#shapes.add(m);
      return m;
    };
    const wide = Array.from({ length: squares - 1 }, (_, k) => k);
    const meshes = [...(wide.length ? [mesh(true, wide)] : []), mesh(false, [squares - 1])];
    return (this.#earth = { of: land, material, meshes, heights, tints });
  }

  resize(w: number, h: number, dpr: number) {
    // Setting a size makes the canvas anew, even the same one.
    if (this.#size.w === w && this.#size.h === h && this.#size.dpr === dpr) return;
    this.#size = { w, h, dpr };
    const [cw, ch] = [Math.max(1, Math.round(w * dpr)), Math.max(1, Math.round(h * dpr))];
    this.#gl.setPixelRatio(1);
    this.#gl.setSize(cw, ch, false);
    // Drawn at twice the size: thin struts and lines shimmer otherwise. A
    // screen that is that fine already needs less of it.
    const fine = dpr >= 1.75 ? 1.25 : 2;
    const [fw, fh] = [Math.round(cw * fine), Math.round(ch * fine)];
    this.#depth.setSize(fw, fh);
    this.#ink.setSize(fw, fh);
    this.#look.uniforms.px.value.set(1 / fw, 1 / fh);
  }

  /** `shows`: how far the place's shapes have come in, 0 to 1. */
  draw(look: Look, earth: Earth | null = null, shows = 1) {
    if (this.#gone) return;
    const { w, h, dpr } = this.#size;
    const [right, up, towards] = look.axes;
    const camera = this.#camera;
    camera.fov = (Math.atan(h / 2 / look.focal) * 360) / Math.PI;
    camera.aspect = w / h;
    [camera.near, camera.far] = look.depth;
    camera.setViewOffset(w, h, w / 2 - look.middle[0], h / 2 - look.middle[1], w, h);
    camera.position.set(...look.eye);
    camera.quaternion.setFromRotationMatrix(new Matrix4().makeBasis(new Vector3(...right), new Vector3(...up), new Vector3(...towards)));
    camera.updateMatrixWorld();
    this.#solid.uniforms.shown.value = shows;
    this.#stands.visible = shows > 0;
    const place = this.#stands.matrix.identity();
    if (earth?.place) {
      const [x, y, z] = earth.place.axes.map((a) => new Vector3(...inPlace(earth.land, a)));
      place.makeBasis(x, y, z).setPosition(...into(earth.land, earth.place.at, [0, 0, 0]));
    }
    this.#stands.matrixWorldNeedsUpdate = true;
    const ground = this.#ground(earth?.land ?? null);
    if (ground && earth) {
      const { soil, usual } = earth;
      const u = ground.material.uniforms;
      // Row by row: right, up and away.
      u.seen.value.set(...right, ...up, ...towards.map((x) => -x));
      u.eye.value.set(...look.eye);
      u.middle.value.set(...earth.middle);
      u.r.value = earth.r;
      // As the globe has it, which is not drawn at twice the size.
      u.mpp.value = 1 / (look.focal * dpr);
      u.shown.value = earth.shows;
      u.usual.value.set(...usual);
      // With what is in them, and not before.
      const at = shows >= 1 ? earth.place : null;
      const holes = at ? this.#place.holes.slice(0, HOLES) : [];
      u.holed.value = holes.length;
      for (const [i, row] of holes.flatMap((x) => holeIn(earth.land, at!, x)).entries()) u.holes.value[i].set(...row);
      for (const n of ["raise", "round_", "gain", "known", "night"] as const) u[n].value = soil[n];
      for (const ink of ["dark", "land", "sea", "bright", "star", "dusk"] as const) u[ink].value.set(...soil[ink]);
    }
    const u = this.#look.uniforms;
    u.mpp.value = 1 / ((look.focal * this.#depth.height) / h);
    u.sun.value.set(...([0, 1, 2].map((i) => right[i] * -0.45 + up[i] * 0.75 + towards[i] * 0.5) as Vec)).normalize();
    const { middle: m, radius } = this.#place;
    const far = new Vector3(...m).applyMatrix4(place).distanceTo(camera.position);
    u.deep.value.set(Math.max(0, far - radius), far + radius);
    const pass = (scene: Scene, by: Camera, to: WebGLRenderTarget | null) => {
      this.#gl.setRenderTarget(to);
      this.#gl.clear();
      this.#gl.render(scene, by);
    };
    pass(this.#shapes, camera, this.#depth);
    this.#quad.material = this.#look;
    pass(this.#flat, this.#still, this.#ink);
    this.#quad.material = this.#show;
    pass(this.#flat, this.#still, null);
  }

  /** Of each mark, whether it is in sight in the last picture. */
  async sight(): Promise<boolean[]> {
    const m = this.#marks;
    if (!m || this.#gone) return [];
    const see = m.points.material.uniforms.see.value as Matrix4;
    see.multiplyMatrices(this.#camera.projectionMatrix, this.#camera.matrixWorldInverse).multiply(this.#stands.matrix);
    this.#gl.setRenderTarget(m.out);
    this.#gl.clear();
    this.#gl.render(m.scene, this.#still);
    this.#gl.setRenderTarget(null);
    const pixels = new Uint8Array(m.n * 4);
    await this.#gl.readRenderTargetPixelsAsync(m.out, 0, 0, m.n, 1, pixels);
    return Array.from({ length: m.n }, (_, i) => pixels[i * 4] > 0);
  }

  #drop() {
    for (const mesh of this.#stands.children.filter((m) => m instanceof InstancedMesh)) {
      mesh.geometry.dispose();
      mesh.dispose();
      this.#stands.remove(mesh);
    }
    this.#marks?.points.geometry.dispose();
    this.#marks?.points.material.dispose();
    this.#marks?.out.dispose();
    this.#marks = null;
  }
  dispose() {
    this.#gone = true;
    this.#drop();
    this.#ground(null);
    for (const x of [this.#depth, this.#ink, this.#solid, this.#look, this.#show, this.#quad.geometry]) x.dispose();
    this.#gl.dispose();
    // A browser only holds so many; the next place wants its own.
    this.#gl.forceContextLoss();
  }
}

/** A square of triangles from -1 to 1, one for each of the ground's squares in
 *  `of`; with a hole where the next finer one lies. */
function square(hole: boolean, of: number[]): InstancedBufferGeometry {
  const g = new InstancedBufferGeometry();
  const wide = STEPS + 1;
  const points = new Float32Array(wide * wide * 3);
  for (let i = 0; i < wide * wide; i++) {
    points[i * 3] = ((i % wide) / STEPS) * 2 - 1;
    points[i * 3 + 1] = (Math.floor(i / wide) / STEPS) * 2 - 1;
  }
  // It goes a little under the finer one, so no gap shows between them.
  const [from, to] = [STEPS / 4 + 2, (STEPS * 3) / 4 - 2];
  const corners: number[] = [];
  for (let y = 0; y < STEPS; y++) {
    for (let x = 0; x < STEPS; x++) {
      if (hole && x >= from && x < to && y >= from && y < to) continue;
      const a = y * wide + x;
      corners.push(a, a + 1, a + wide + 1, a, a + wide + 1, a + wide);
    }
  }
  g.setAttribute("position", new BufferAttribute(points, 3));
  g.setIndex(corners);
  g.setAttribute("square", new InstancedBufferAttribute(new Float32Array(of), 1));
  g.instanceCount = of.length;
  return g;
}

/** A CSS colour (any the browser knows, `color-mix` too) as numbers. */
export function inkOf(css: string): Ink {
  const c = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true })!;
  c.fillStyle = css;
  c.fillRect(0, 0, 1, 1);
  const [r, g, b] = c.getImageData(0, 0, 1, 1).data;
  return [r / 255, g / 255, b / 255];
}
