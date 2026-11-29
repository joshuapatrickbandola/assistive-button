/**
 * Turns the backend's scenes into motion. Frames are drawn only while something
 * is moving; once it settles, the loop stops.
 */
import { BUMP_HEIGHT as BUMP, DURATION, KICK, SPRING } from "./motion";
import { Renderer, type Shape } from "./renderer";
import { Spring } from "./spring";

export type EdgeName = "left" | "right" | "top" | "bottom";

/** Mirrors `Scene` in `controller.rs`. */
export type Scene =
  | { kind: "bump"; id: number; edge: EdgeName }
  | { kind: "pull"; edge: EdgeName; dx: number; dy: number }
  | { kind: "detach"; id: number }
  | { kind: "free"; dx: number; dy: number }
  | { kind: "retract"; id: number }
  | { kind: "absorb"; id: number; edge: EdgeName; dx: number; dy: number; distance: number }
  | { kind: "clear" }
  /** Sent by the UI itself, to confirm that an action was chosen. */
  | { kind: "click" };

const NORMALS: Record<EdgeName, [number, number]> = {
  left: [1, 0],
  right: [-1, 0],
  top: [0, 1],
  bottom: [0, -1],
};

const BLEND = 36;

const clamp = (value: number) => Math.min(1, Math.max(0, value));
const lerp = (from: number, to: number, t: number) => from + (to - from) * t;

type Phase =
  | { name: "empty" }
  | { name: "bump" }
  | { name: "pull" }
  | { name: "detach"; id: number; started: number }
  | { name: "free" }
  | { name: "retract"; id: number; started: number }
  | {
      name: "absorb";
      id: number;
      started: number;
      from: [number, number];
      distance: number;
    };

export interface DirectorOptions {
  size: number;
  pullThreshold: number;
  reducedMotion: () => boolean;
  /** Reports that a scene carrying an id has finished. */
  done: (id: number) => void;
}

export class Director {
  private renderer: Renderer;
  private phase: Phase = { name: "empty" };
  private normal: [number, number] = [1, 0];
  private drop: [number, number] = [0, 0];
  private bump = new Spring(0, SPRING.bump.stiffness, SPRING.bump.damping);
  /** Stretch of the free drop; kicked on detach and click for a wobble. */
  private wobble = new Spring(0, SPRING.wobble.stiffness, SPRING.wobble.damping);
  private frame = 0;
  private lastTime = 0;

  constructor(
    private canvas: HTMLCanvasElement,
    private options: DirectorOptions,
  ) {
    this.renderer = new Renderer(canvas);
    // A new scale factor changes the backing size without any scene arriving.
    window.addEventListener("resize", () => this.wake());
  }

  /** Takes effect from the next frame drawn. */
  resize(size: number, pullThreshold: number) {
    this.options = { ...this.options, size, pullThreshold };
  }

  show(scene: Scene) {
    const now = performance.now();
    const reduced = this.options.reducedMotion();
    switch (scene.kind) {
      case "bump":
        this.normal = NORMALS[scene.edge];
        this.phase = { name: "bump" };
        this.drop = [0, 0];
        this.wobble.set(0);
        this.bump.set(reduced ? BUMP : 0);
        this.bump.target = BUMP;
        this.fade(reduced ? 0 : 1, 1);
        break;
      case "pull":
        this.normal = NORMALS[scene.edge];
        this.drop = [scene.dx, scene.dy];
        this.phase = { name: "pull" };
        this.fade(1, 1);
        break;
      case "detach":
        this.phase = { name: "detach", id: scene.id, started: now };
        if (!reduced) this.wobble.kick(KICK.detach);
        break;
      case "free":
        this.drop = [scene.dx, scene.dy];
        // While the neck is still snapping, only the position changes.
        if (this.phase.name !== "detach") this.phase = { name: "free" };
        break;
      case "retract":
        this.phase = { name: "retract", id: scene.id, started: now };
        this.bump.target = 0;
        if (reduced) this.fade(1, 0);
        break;
      case "absorb": {
        this.normal = NORMALS[scene.edge];
        this.drop = [scene.dx, scene.dy];
        this.wobble.set(0);
        this.phase = {
          name: "absorb",
          id: scene.id,
          started: now,
          from: [scene.dx, scene.dy],
          distance: scene.distance,
        };
        if (reduced) this.fade(1, 0);
        break;
      }
      case "click":
        if (!reduced) this.wobble.kick(KICK.click);
        break;
      case "clear":
        this.phase = { name: "empty" };
        cancelAnimationFrame(this.frame);
        this.frame = 0;
        this.renderer.clear();
        return;
    }
    this.wake();
  }

  /** Used instead of the liquid motion when the system asks for less of it. */
  private fade(from: number, to: number) {
    this.canvas.getAnimations().forEach((animation) => animation.cancel());
    this.canvas.style.opacity = String(to);
    if (from !== to) {
      this.canvas.animate([{ opacity: from }, { opacity: to }], { duration: DURATION.fade });
    }
  }

  private wake() {
    if (this.frame || this.phase.name === "empty") return;
    this.lastTime = performance.now();
    this.frame = requestAnimationFrame(this.tick);
  }

  private tick = (time: number) => {
    this.frame = 0;
    // Capped so a stalled frame cannot make the springs explode.
    const seconds = Math.min(0.032, Math.max(0, (time - this.lastTime) / 1000));
    this.lastTime = time;
    // Small substeps keep stiff springs stable.
    for (let i = 0; i < 4; i++) {
      this.bump.step(seconds / 4);
      this.wobble.step(seconds / 4);
    }
    const { shape, moving, finished } = this.compose(performance.now());
    if (shape) this.renderer.draw(shape);
    if (finished !== undefined) {
      // Leave a blank frame behind, so the window never reappears with old pixels.
      this.renderer.clear();
      this.phase = { name: "empty" };
      requestAnimationFrame(() => this.options.done(finished));
    } else if (moving) {
      this.frame = requestAnimationFrame(this.tick);
    }
  };

  private compose(now: number): { shape?: Shape; moving: boolean; finished?: number } {
    const phase = this.phase;
    const reduced = this.options.reducedMotion();
    const radius = this.options.size / 2;
    const [x, y] = this.drop;
    const [nx, ny] = this.normal;
    const edge = (bump: number, ripple = 0, ripplePhase = 0) => ({
      normal: this.normal,
      point: [0, 0] as [number, number],
      bump,
      ripple,
      ripplePhase,
    });
    const stretch = this.wobble.value;
    const squash: [number, number] = [1 - stretch * 0.5, 1 + stretch * 0.5];
    const bumping = !this.bump.settled;
    const wobbling = !this.wobble.settled;

    switch (phase.name) {
      case "empty":
        return { moving: false };
      case "bump":
        return {
          shape: { drop: { x, y, radius: 0, squash }, edge: edge(this.bump.value), blend: 0 },
          moving: bumping,
        };
      case "pull": {
        if (reduced) {
          const circle = { x, y, radius, squash };
          return { shape: { drop: circle, edge: edge(this.bump.value), blend: 0 }, moving: false };
        }
        // The drop swells as it is drawn out, and the bump drains into it.
        const pulled = clamp((x * nx + y * ny) / this.options.pullThreshold);
        const drop = { x, y, radius: lerp(radius * 0.45, radius, pulled), squash };
        this.bump.value = lerp(BUMP, BUMP * 0.7, pulled);
        this.bump.target = this.bump.value;
        return {
          shape: { drop, edge: edge(this.bump.value), blend: BLEND },
          moving: false,
        };
      }
      case "detach": {
        const t = reduced ? 1 : clamp((now - phase.started) / DURATION.detach);
        const circle = { x, y, radius, squash };
        if (t >= 1) {
          this.phase = { name: "free" };
          this.options.done(phase.id);
          return { shape: { drop: circle, edge: null, blend: 0 }, moving: wobbling };
        }
        // The neck thins and snaps while what is left of the bump sinks away.
        return {
          shape: {
            drop: circle,
            edge: edge(BUMP * 0.7 * (1 - t) ** 2),
            blend: BLEND * (1 - t),
          },
          moving: true,
        };
      }
      case "free":
        return {
          shape: { drop: { x, y, radius, squash }, edge: null, blend: 0 },
          moving: wobbling,
        };
      case "retract": {
        const elapsed = now - phase.started;
        const gone = elapsed >= (reduced ? DURATION.fade : DURATION.retract);
        // A drop that was being pulled slides back into the edge as it shrinks.
        const t = reduced ? 0 : clamp(elapsed / DURATION.retractSlide);
        const pulling = Math.abs(x) + Math.abs(y) > 0;
        const along = x * -ny + y * nx;
        const home: [number, number] = [along * -ny, along * nx];
        const drop = {
          x: lerp(x, home[0], t * t),
          y: lerp(y, home[1], t * t),
          radius: pulling ? radius * 0.7 * (1 - t) : 0,
          squash,
        };
        const height = reduced ? this.bump.target || BUMP : Math.max(0, this.bump.value);
        if (gone) this.drop = [0, 0];
        return {
          shape: { drop, edge: edge(height), blend: BLEND },
          moving: !gone,
          finished: gone ? phase.id : undefined,
        };
      }
      case "absorb": {
        const elapsed = now - phase.started;
        const duration = reduced ? DURATION.fade : DURATION.absorb;
        const gone = elapsed >= duration;
        if (reduced) {
          return {
            shape: { drop: { x, y, radius, squash }, edge: null, blend: 0 },
            moving: !gone,
            finished: gone ? phase.id : undefined,
          };
        }
        const t = clamp(elapsed / duration);
        // First half: the drop reaches the edge and flattens into it.
        const sink = clamp(t / 0.55);
        const eased = sink * sink;
        const travel = eased * (phase.distance + radius * 0.35);
        const [fx, fy] = phase.from;
        const dropX = fx - nx * travel;
        const dropY = fy - ny * travel;
        const flatten = clamp((sink - 0.45) / 0.55);
        // Then the edge bulges where it landed and ripples out to nothing.
        const after = clamp((t - 0.35) / 0.65);
        const swell = Math.sin(Math.PI * clamp(after * 1.6)) * 10 * (1 - after);
        // The edge line passes `distance` beyond where the drop started.
        const point: [number, number] = [fx - nx * phase.distance, fy - ny * phase.distance];
        return {
          shape: {
            drop: {
              x: dropX,
              y: dropY,
              radius: radius * (1 - clamp((t - 0.4) / 0.35)),
              squash: [1 + flatten * 0.5, 1 - flatten * 0.45],
            },
            edge: {
              normal: this.normal,
              point,
              bump: swell,
              ripple: 3.2 * Math.sin(Math.PI * after) * (1 - after * 0.5),
              ripplePhase: after * 11,
            },
            blend: BLEND * clamp(sink * 2) * (1 - clamp((t - 0.8) / 0.2)),
          },
          moving: !gone,
          finished: gone ? phase.id : undefined,
        };
      }
    }
  }
}
