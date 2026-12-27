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
  DoubleSide,
  FloatType,
  GLSL3,
  HalfFloatType,
  InstancedMesh,
  Matrix4,
  Mesh,
  NearestFilter,
  PerspectiveCamera,
  PlaneGeometry,
  Points,
  Scene,
  ShaderMaterial,
  UnsignedByteType,
  Vector2,
  Vector3,
  WebGLRenderer,
  WebGLRenderTarget,
} from "three";
import type { Vec } from "$lib/maps/star/vec";
import { FOV, axes, type Orbit, type Outside } from "./model";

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
  vec4 w = instanceMatrix * vec4(position, 1.0);
  vWorld = w.xyz;
  vec4 v = viewMatrix * w;
  vFar = -v.z;
  gl_Position = projectionMatrix * v;
}`,
  // The shapes carry no normals: each triangle's own is what a hologram needs.
  // The ground's are shorter, down to nothing at its rim: that tells it apart
  // in the next step, and by how much it shows.
  fragmentShader: `in vec3 vWorld; in float vFar; out vec4 o;
#ifdef GROUND
uniform vec3 piece;
#endif
void main() {
  float shows = 1.0;
#ifdef GROUND
  shows = 0.5 * (1.0 - smoothstep(0.5, 0.97, distance(vWorld.xy, piece.xy) / piece.z));
  if (shows < 0.004) discard;
#endif
  o = vec4(normalize(cross(dFdx(vWorld), dFdy(vWorld))) * shows, vFar);
}`,
};
const QUAD = `out vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }`;
const LOOK = `precision highp float;
in vec2 vUv; out vec4 o;
uniform sampler2D t; uniform vec2 px; uniform float mpp; uniform vec3 sun; uniform vec3 dark, lit, line; uniform vec2 deep;
vec4 at(vec2 d) { return texture(t, vUv + d * px); }
void main() {
  vec4 c = at(vec2(0.0));
  if (c.w == 0.0) { o = vec4(0.0); return; }
  float shows = length(c.xyz);
  c.xyz /= shows;
  bool earth = shows < 0.75;
  shows = earth ? shows * 2.0 : 1.0;
  float ground = mpp * c.w; // metres a pixel covers here
  float edge = 0.0;
  // The second difference of the depth: a slanted wall is no edge.
  for (int i = 0; i < 2; i++) {
    vec2 d = i == 0 ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
    vec4 a = at(d), b = at(-d);
    if (a.w == 0.0 || b.w == 0.0) { edge = 1.0; continue; }
    edge = max(edge, 0.7 * smoothstep(3.0, 12.0, abs(a.w + b.w - 2.0 * c.w) / ground));
    edge = max(edge, 0.3 * smoothstep(0.9, 0.5, min(dot(c.xyz, normalize(a.xyz)), dot(c.xyz, normalize(b.xyz)))));
  }
  // How shut in it is: what stands in front of it close by.
  float shut = 0.0;
  for (int r = 0; r < 4; r++) for (int d = 0; d < 8; d++) {
    float turn = float(d) * 0.785 + float(r) * 0.4, far = float(4 << r);
    vec4 q = at(vec2(cos(turn), sin(turn)) * far);
    if (q.w == 0.0) continue;
    float over = (c.w - q.w) / ground;
    shut += smoothstep(1.0, 4.0, over) * (1.0 - smoothstep(far * 4.0, far * 10.0, over));
  }
  float open = 1.0 - 0.8 * shut / 32.0;
  // From far off lines would fill whole surfaces.
  float fine = 1.0 - 0.75 * smoothstep(1.0, 7.0, ground * 2.0);
  float light = 0.10 + 0.80 * max(dot(c.xyz, sun), 0.0) + 0.10 * c.z;
  float haze = clamp((c.w - deep.x) / (deep.y - deep.x), 0.0, 1.0);
  vec3 ink = mix(dark, lit, clamp(light * open, 0.0, 1.0));
  // The ground is there for the place to stand on: darker, with faint lines.
  if (earth) { ink = mix(dark, ink, 0.24); edge *= 0.3; }
  ink = mix(ink, line, edge * fine * (1.0 - 0.45 * haze));
  o = vec4(mix(ink, dark, 0.35 * haze), shows);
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
const NEAR = 5;

export class Hologram {
  readonly #gl: WebGLRenderer;
  readonly #shapes = new Scene();
  readonly #quad = new Mesh(new PlaneGeometry(2, 2));
  readonly #flat = new Scene();
  readonly #still = new Camera();
  readonly #camera = new PerspectiveCamera(FOV, 1, NEAR, 200_000);
  readonly #depth = new WebGLRenderTarget(1, 1, { type: FloatType, minFilter: NearestFilter, magFilter: NearestFilter });
  readonly #ink = new WebGLRenderTarget(1, 1, { type: HalfFloatType, depthBuffer: false });
  readonly #solid = new ShaderMaterial({ glslVersion: GLSL3, ...SHAPES, side: DoubleSide });
  readonly #earth = new ShaderMaterial({ glslVersion: GLSL3, ...SHAPES, side: DoubleSide, defines: { GROUND: "" }, uniforms: { piece: { value: new Vector3() } } });
  readonly #look: ShaderMaterial;
  readonly #show: ShaderMaterial;
  #marks: { points: Points<BufferGeometry, ShaderMaterial>; scene: Scene; out: WebGLRenderTarget; n: number } | null = null;
  #place: { middle: Vec; radius: number } = { middle: [0, 0, 0], radius: 1 };
  #size = { w: 1, h: 1, dpr: 0 };
  #gone = false;

  constructor(canvas: HTMLCanvasElement, inks: Inks) {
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
        t: { value: this.#depth.texture },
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
      const mesh = new InstancedMesh(g, s.ground ? this.#earth : this.#solid, n);
      if (s.ground) this.#earth.uniforms.piece.value.set(s.low[0] + s.size[0] / 2, s.low[1] + s.size[1] / 2, s.size[0] / 2);
      mesh.frustumCulled = false;
      box.makeScale(...s.size).setPosition(...s.low);
      for (let i = 0; i < n; i++) {
        const m = s.parts.subarray(i * 12, i * 12 + 12);
        at.set(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11], 0, 0, 0, 1).multiply(box);
        mesh.setMatrixAt(i, at);
      }
      this.#shapes.add(mesh);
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
    this.#look.uniforms.mpp.value = (2 * Math.tan((FOV * Math.PI) / 360)) / fh;
  }

  /** `middle`: where the orbit's middle is on the canvas, px. */
  draw(orbit: Orbit, middle: [number, number]) {
    if (this.#gone) return;
    const { w, h } = this.#size;
    const [right, up, towards] = axes(orbit);
    const camera = this.#camera;
    camera.aspect = w / h;
    camera.setViewOffset(w, h, w / 2 - middle[0], h / 2 - middle[1], w, h);
    camera.position.set(...(orbit.c.map((x, i) => x + towards[i] * orbit.d) as Vec));
    camera.up.set(...up);
    camera.lookAt(...orbit.c);
    camera.updateMatrixWorld();
    const u = this.#look.uniforms;
    u.sun.value.set(...([0, 1, 2].map((i) => right[i] * -0.45 + up[i] * 0.75 + towards[i] * 0.5) as Vec)).normalize();
    const { middle: m, radius } = this.#place;
    const far = Math.hypot(...m.map((x, i) => x - camera.position.getComponent(i)));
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
    see.multiplyMatrices(this.#camera.projectionMatrix, this.#camera.matrixWorldInverse);
    this.#gl.setRenderTarget(m.out);
    this.#gl.clear();
    this.#gl.render(m.scene, this.#still);
    this.#gl.setRenderTarget(null);
    const pixels = new Uint8Array(m.n * 4);
    await this.#gl.readRenderTargetPixelsAsync(m.out, 0, 0, m.n, 1, pixels);
    return Array.from({ length: m.n }, (_, i) => pixels[i * 4] > 0);
  }

  #drop() {
    for (const mesh of [...this.#shapes.children] as InstancedMesh[]) {
      mesh.geometry.dispose();
      mesh.dispose();
      this.#shapes.remove(mesh);
    }
    this.#marks?.points.geometry.dispose();
    this.#marks?.points.material.dispose();
    this.#marks?.out.dispose();
    this.#marks = null;
  }
  dispose() {
    this.#gone = true;
    this.#drop();
    for (const x of [this.#depth, this.#ink, this.#solid, this.#earth, this.#look, this.#show, this.#quad.geometry]) x.dispose();
    this.#gl.dispose();
    // A browser only holds so many; the next place wants its own.
    this.#gl.forceContextLoss();
  }
}

/** A CSS colour (any the browser knows, `color-mix` too) as numbers. */
export function inkOf(css: string): Ink {
  const c = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true })!;
  c.fillStyle = css;
  c.fillRect(0, 0, 1, 1);
  const [r, g, b] = c.getImageData(0, 0, 1, 1).data;
  return [r / 255, g / 255, b / 255];
}
