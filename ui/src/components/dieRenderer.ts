// Draws the die with WebGL2, in the panel beside the work: a wafer, and on it this PC's
// die with every device a block that stands as high as it asks for attention. It draws only
// when something changes; at rest it costs nothing.
import type { DeviceCategory } from "../bindings/DeviceCategory";
import type { DeviceId } from "../bindings/DeviceId";
import { FILM, cellAt, lensFor, project, unproject, wholeDie, type Camera, type Die, type DieCell, type DieRegion, type DieTone, type Lens } from "../lib/die";
import { FRAGMENT, VERTEX } from "./dieShader";

const MOVE_MS = 900;
const EXPOSE_MS = 620;
/** Where the lamp rests, as a fraction of the die. */
const LAMP = { x: 0.32, y: 0.2 };
const HOME = { pitch: 0.56, yaw: -0.3 };
const CLOSE = { pitch: 0.92, yaw: -0.62 };

const EXPOSURE: Readonly<Record<DieTone, number>> = { idle: 0.85, pending: 0.16, settled: 0.5, update: 1.12, fault: 0.85 };
/** Height of a block, in die units: what asks for attention stands out, literally. */
const HEIGHT: Readonly<Record<DieTone, number>> = { idle: 24, pending: 3, settled: 13, update: 74, fault: 46 };
const MARK: Readonly<Record<DieTone, number>> = { idle: 0, pending: 0, settled: 0, update: 1, fault: 2 };

/** Which floorplan a category gets (`floorplan` in dieShader.ts). */
const KIND: Readonly<Record<DeviceCategory, number>> = {
  display: 0, monitor: 0,
  network: 2, bluetooth: 2,
  audio: 3, camera: 3,
  storage: 4, firmware: 4, processor: 4,
  chipset: 1, input: 1, usb: 1, biometric: 1, printer: 1, software: 1, other: 1,
};

const FLOATS = 13;
const UNIFORMS = ["uLook", "uTurn", "uView", "uScale", "uWorld", "uLight", "uDpr", "uProgress"] as const;

interface Lift {
  from: readonly [number, number];
  to: readonly [number, number];
  start: number;
}

export interface Scene {
  die: Die;
  focus: DeviceId | null;
  /** How far a search got, 0 to 1; 1 when none runs. */
  progress: number;
}

/** Where the page puts its annotations after each frame, in the host's pixels. */
export interface Frame {
  region(region: DieRegion): { x: number; y: number; width: number; near: number };
  hovered: { cell: DieCell; x: number; y: number } | null;
  /** The camera is on the move, or closed in: names of regions would only be in the way. */
  busy: boolean;
}

interface Point {
  x: number;
  y: number;
}

const ease = (t: number) => 1 - (1 - t) ** 4;
const inOut = (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2);
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Triangles of a unit box without its bottom: x, y, z, face. */
function box(): Float32Array {
  const quads: [number[], number[], number[], number[], number][] = [
    [[0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1], 0],
    [[0, 1, 0], [1, 1, 0], [0, 1, 1], [1, 1, 1], 1],
    [[0, 0, 0], [1, 0, 0], [0, 0, 1], [1, 0, 1], 2],
    [[1, 0, 0], [1, 1, 0], [1, 0, 1], [1, 1, 1], 3],
    [[0, 0, 0], [0, 1, 0], [0, 0, 1], [0, 1, 1], 4],
  ];
  return new Float32Array(quads.flatMap(([a, b, c, d, face]) => [a, b, c, b, d, c].flatMap((v) => [...v, face])));
}

function compile(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader {
  const shader = gl.createShader(type);
  if (shader === null) throw new Error("no shader");
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  return shader;
}

export class DieRenderer {
  private readonly canvas = document.createElement("canvas");
  private gl: WebGL2RenderingContext | null = null;
  private uniforms: Record<(typeof UNIFORMS)[number], WebGLUniformLocation | null> | null = null;
  private buffer: WebGLBuffer | null = null;
  private data = new Float32Array(0);

  private scene: Scene | null = null;
  private hovered: DeviceId | null = null;
  private camera: Camera | null = null;
  private lens: Lens | null = null;
  private centre: Point = { x: 0, y: 0 };
  /** The view the camera heads for; a new one starts a move from wherever the camera is. */
  private goal = "";
  private move: { from: Camera; centre: Point; width: number; start: number } | null = null;
  private seen = { width: 0, height: 0 };
  /** What the person added by dragging and scrolling; a new subject clears it. */
  private orbit = { yaw: 0, pitch: 0, zoom: 1 };
  private lean: Point = { x: 0, y: 0 };
  private leanTo: Point = { x: 0, y: 0 };
  private light = { ...LAMP };
  private lamp = { ...LAMP };
  private progress = 1;
  private readonly lifts = new Map<DeviceId, Lift>();
  private frame = 0;
  private last = 0;
  private readonly calm = window.matchMedia("(prefers-reduced-motion: reduce)");
  private readonly observer = new ResizeObserver(() => this.request());

  constructor(
    private readonly host: HTMLElement,
    private readonly onFrame: (frame: Frame) => void,
  ) {
    this.canvas.className = "die-canvas";
    this.canvas.setAttribute("aria-hidden", "true");
    this.canvas.addEventListener("webglcontextlost", (e) => e.preventDefault());
    this.canvas.addEventListener("webglcontextrestored", () => {
      this.setUp();
      this.request();
    });
    this.setUp();
    host.prepend(this.canvas);
    this.observer.observe(host);
  }

  dispose(): void {
    cancelAnimationFrame(this.frame);
    this.observer.disconnect();
    this.canvas.remove();
    this.gl?.getExtension("WEBGL_lose_context")?.loseContext();
  }

  /** Without WebGL2 the window keeps its plain dark floor; the list has every device. */
  private setUp(): void {
    this.uniforms = null;
    const gl = (this.gl ??= this.canvas.getContext("webgl2", { alpha: false, antialias: true }));
    if (gl === null || gl.isContextLost()) return;
    const program = gl.createProgram();
    gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, FRAGMENT));
    gl.linkProgram(program);
    if (gl.getProgramParameter(program, gl.LINK_STATUS) !== true) {
      console.error("die:", gl.getProgramInfoLog(program));
      return;
    }
    gl.useProgram(program);
    gl.enable(gl.DEPTH_TEST);

    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, box(), gl.STATIC_DRAW);
    const corner = gl.getAttribLocation(program, "corner");
    gl.enableVertexAttribArray(corner);
    gl.vertexAttribPointer(corner, 4, gl.FLOAT, false, 0, 0);

    this.buffer = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    let offset = 0;
    for (const [name, size] of [["rect", 4], ["rise", 2], ["film", 3], ["misc", 4]] as const) {
      const at = gl.getAttribLocation(program, name);
      gl.enableVertexAttribArray(at);
      gl.vertexAttribPointer(at, size, gl.FLOAT, false, FLOATS * 4, offset);
      gl.vertexAttribDivisor(at, 1);
      offset += size * 4;
    }
    this.uniforms = Object.fromEntries(UNIFORMS.map((n) => [n, gl.getUniformLocation(program, n)])) as NonNullable<typeof this.uniforms>;
  }

  show(scene: Scene): void {
    const now = performance.now();
    const first = this.lifts.size === 0;
    if (scene.focus !== this.scene?.focus) this.orbit = { yaw: 0, pitch: 0, zoom: 1 };
    this.scene = scene;
    const { die } = scene;
    const live = new Set<DeviceId>();
    for (const cell of die.cells) {
      live.add(cell.id);
      // Close up, the device stands clear and the towers around it duck out of the view.
      const own = HEIGHT[cell.tone] * (0.62 + 0.76 * cell.seed);
      const tall = scene.focus === null ? own : cell.id === scene.focus ? own + 34 : own * 0.25;
      const to = [EXPOSURE[cell.tone], tall] as const;
      const old = this.lifts.get(cell.id);
      if (old === undefined) {
        // The first look: the blocks rise out of the wafer from the lamp outwards.
        const far = Math.hypot(cell.x / die.width - LAMP.x, cell.y / die.height - LAMP.y);
        this.lifts.set(cell.id, { from: [0, 0], to, start: first ? now + far * 900 : now });
      } else if (old.to[0] !== to[0] || old.to[1] !== to[1]) {
        this.lifts.set(cell.id, { from: this.liftOf(old, now), to, start: now });
      }
    }
    for (const id of this.lifts.keys()) if (!live.has(id)) this.lifts.delete(id);
    this.request();
  }

  hover(id: DeviceId | null): void {
    if (this.hovered === id) return;
    this.hovered = id;
    this.request();
  }

  /** The pointer moves the lamp, and the die leans a little towards it. */
  point(at: Point | null): void {
    const under = at === null || this.lens === null ? null : unproject(this.lens, at.x - this.centre.x, at.y - this.centre.y, 0);
    const die = this.scene?.die;
    this.lamp = under === null || die === undefined ? { ...LAMP } : { x: clamp(under.x / die.width, -0.5, 1.5), y: clamp(under.y / die.height, -0.5, 1.5) };
    this.leanTo =
      at === null ? { x: 0, y: 0 } : { x: (at.x / this.host.clientWidth - 0.5) * 0.09, y: (at.y / this.host.clientHeight - 0.5) * 0.06 };
    this.request();
  }

  drag(dx: number, dy: number): void {
    this.orbit.yaw = clamp(this.orbit.yaw - dx * 0.005, -1.1, 1.1);
    this.orbit.pitch = clamp(this.orbit.pitch - dy * 0.004, -0.7, 0.32);
    this.request();
  }

  zoom(delta: number): void {
    this.orbit.zoom = clamp(this.orbit.zoom * Math.exp(delta * 0.0012), 0.35, 1.5);
    this.request();
  }

  pick(at: Point): DieCell | null {
    const { lens, scene } = this;
    if (lens === null || scene === null) return null;
    const now = performance.now();
    let best: DieCell | null = null;
    let nearest = -Infinity;
    for (const cell of scene.die.cells) {
      const height = this.heightOf(cell, now);
      // The top, then a few levels down the walls.
      for (const level of [1, 0.66, 0.33, 0]) {
        const z = height * level;
        const p = unproject(lens, at.x - this.centre.x, at.y - this.centre.y, z);
        if (p.x < cell.x || p.x > cell.x + cell.w || p.y < cell.y || p.y > cell.y + cell.h) continue;
        const { near } = project(lens, p.x, p.y, z);
        if (near > nearest) {
          nearest = near;
          best = cell;
        }
        break;
      }
    }
    return best;
  }

  private heightOf(cell: DieCell, now: number): number {
    const lift = this.lifts.get(cell.id);
    return lift === undefined ? 0 : this.liftOf(lift, now)[1];
  }

  private liftOf(l: Lift, now: number): readonly [number, number] {
    if (this.calm.matches) return l.to;
    const t = ease(clamp((now - l.start) / EXPOSE_MS, 0, 1));
    return [lerp(l.from[0], l.to[0], t), lerp(l.from[1], l.to[1], t)];
  }

  private request(): void {
    if (this.frame === 0) this.frame = requestAnimationFrame((now) => this.draw(now));
  }

  private draw(now: number): void {
    this.frame = 0;
    const { gl, uniforms, host, scene } = this;
    if (gl === null || uniforms === null || scene === null) return;
    const width = host.clientWidth;
    const height = host.clientHeight;
    if (width === 0 || height === 0) return;
    const { die } = scene;
    const calm = this.calm.matches;
    let again = false;

    // What follows the pointer or the state glides there.
    const pull = calm ? 1 : 1 - Math.exp(-Math.min(64, now - this.last) / 110);
    this.last = now;
    const glide = (from: number, to: number, close: number) => {
      const next = lerp(from, to, pull);
      if (Math.abs(next - to) <= close) return to;
      again = true;
      return next;
    };
    this.light = { x: glide(this.light.x, this.lamp.x, 0.002), y: glide(this.light.y, this.lamp.y, 0.002) };
    this.lean = calm ? { x: 0, y: 0 } : { x: glide(this.lean.x, this.leanTo.x, 0.0004), y: glide(this.lean.y, this.leanTo.y, 0.0004) };
    this.progress = glide(this.progress, scene.progress, 0.002);

    // The camera's goal: the whole die in the panel, or one block close up.
    const focus = scene.focus === null ? undefined : die.cells.find((c) => c.id === scene.focus);
    const angle = focus === undefined ? HOME : CLOSE;
    const target: Camera =
      focus === undefined
        ? wholeDie(die, width * 0.96, height * 0.88, angle.pitch, angle.yaw)
        : {
            x: focus.x + focus.w / 2,
            y: focus.y + focus.h / 2,
            z: (this.lifts.get(focus.id)?.to[1] ?? 0) * 0.8,
            span: Math.max(focus.w, focus.h) * 1.75 * Math.max(1, (width / height) * 0.8),
            ...angle,
          };
    // `span` is measured across the whole panel.
    if (focus === undefined) target.span /= 0.96;
    let centre = { x: width / 2, y: height / 2 };
    let across = width;

    const resized = this.seen.width !== width || this.seen.height !== height;
    this.seen = { width, height };
    const goal = scene.focus ?? "";
    if (goal !== this.goal && this.camera !== null) {
      // Opening a device also reshapes the panel: the move then starts in its new middle.
      this.move = {
        from: this.camera,
        centre: resized ? centre : this.centre,
        width: resized || this.lens === null ? across : this.lens.scale * this.camera.span,
        start: now,
      };
    }
    this.goal = goal;
    let camera = target;
    let moving = false;
    if (this.move !== null && !calm) {
      const t = clamp((now - this.move.start) / MOVE_MS, 0, 1);
      if (t < 1) {
        const k = inOut(t);
        const { from } = this.move;
        across = lerp(this.move.width, across, k);
        centre = { x: lerp(this.move.centre.x, centre.x, k), y: lerp(this.move.centre.y, centre.y, k) };
        // Between two blocks the camera pulls back a little, and sees where it is going.
        const hop = Math.hypot(target.x - from.x, target.y - from.y) / (from.span + target.span);
        const span = from.span * (target.span / from.span) ** k * (1 + Math.min(1.6, hop * 0.55) * Math.sin(Math.PI * k));
        camera = {
          x: lerp(from.x, target.x, k),
          y: lerp(from.y, target.y, k),
          z: lerp(from.z, target.z, k),
          span,
          pitch: lerp(from.pitch, target.pitch, k),
          yaw: lerp(from.yaw, target.yaw, k),
        };
        moving = true;
        again = true;
      } else this.move = null;
    }
    this.camera = camera;
    this.centre = centre;
    const held: Camera = {
      ...camera,
      span: camera.span * this.orbit.zoom,
      yaw: camera.yaw + this.orbit.yaw + this.lean.x,
      pitch: clamp(camera.pitch + this.orbit.pitch - this.lean.y, 0.02, 1.2),
    };
    const lens = lensFor(held, across);
    this.lens = lens;

    const cells = die.cells.length;
    const count = cells + 2;
    if (this.data.length < count * FLOATS) this.data = new Float32Array(count * FLOATS);
    const { width: w, height: h } = die;
    this.data.set([-3 * w, -3 * h, 7 * w, 7 * h, -16, -16, 0, 0, 0, 10, 0, 1, 0], 0);
    this.data.set([0, 0, w, h, -16, 0, 0, 0, 0, 9, 0, 1, 0], FLOATS);
    die.cells.forEach((cell, i) => {
      const lift = this.lifts.get(cell.id);
      let [exposure, tall] = lift === undefined ? [1, 10] : this.liftOf(lift, now);
      if (lift !== undefined && !calm && now < lift.start + EXPOSE_MS) again = true;
      // Close up, the device itself is always lit, and its neighbours step back.
      if (focus !== undefined) exposure = cell === focus ? Math.max(exposure, 0.95) : exposure * 0.45;
      const [r, g, b] = FILM[cell.category];
      const mark = MARK[cell.tone] + (cell.id === this.hovered && cell !== focus ? 4 : 0);
      this.data.set(
        [cell.x, cell.y, cell.w, cell.h, 0, Math.max(0.2, tall), r / 255, g / 255, b / 255, KIND[cell.category], cell.seed, exposure, mark],
        (i + 2) * FLOATS,
      );
    });

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const pw = Math.round(width * dpr);
    const ph = Math.round(height * dpr);
    if (this.canvas.width !== pw || this.canvas.height !== ph) {
      this.canvas.width = pw;
      this.canvas.height = ph;
    }
    gl.viewport(0, 0, pw, ph);
    gl.clearColor(0.02, 0.02, 0.024, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.uniform4f(uniforms.uLook, held.x, held.y, held.z, lens.eye);
    gl.uniform4f(uniforms.uTurn, Math.sin(held.yaw), Math.cos(held.yaw), Math.sin(held.pitch), Math.cos(held.pitch));
    gl.uniform4f(uniforms.uView, width, height, centre.x, centre.y);
    gl.uniform1f(uniforms.uScale, lens.scale);
    gl.uniform2f(uniforms.uWorld, w, h);
    gl.uniform2f(uniforms.uLight, this.light.x, this.light.y);
    gl.uniform1f(uniforms.uDpr, dpr);
    gl.uniform1f(uniforms.uProgress, this.progress);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, this.data.subarray(0, count * FLOATS), gl.DYNAMIC_DRAW);
    gl.drawArraysInstanced(gl.TRIANGLES, 0, 30, count);

    const spot = (x: number, y: number, z: number) => {
      const p = project(lens, x, y, z);
      return { x: p.x + centre.x, y: p.y + centre.y, near: p.near };
    };
    const middleHeight = (r: DieRegion) => {
      const cell = cellAt(die.cells, r.x + r.w / 2 + 1, r.y + r.h / 2 + 1);
      return cell === null ? 14 : this.heightOf(cell, now);
    };
    const over = this.hovered === null ? undefined : die.cells.find((c) => c.id === this.hovered);
    this.onFrame({
      // A name lies on whatever stands in the middle of its region.
      region: (r) => ({ ...spot(r.x + r.w / 2, r.y + r.h / 2, middleHeight(r)), width: Math.max(Math.abs(r.w * Math.cos(held.yaw)), Math.abs(r.h * Math.sin(held.yaw))) * lens.scale }),
      hovered:
        over === undefined || over === focus
          ? null
          : { cell: over, ...spot(over.x + over.w / 2, over.y + over.h / 2, this.heightOf(over, now)) },
      busy: moving || focus !== undefined,
    });
    if (again) this.request();
  }
}
