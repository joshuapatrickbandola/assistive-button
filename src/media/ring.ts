/**
 * The optional ring around the button showing how far the current track has got.
 * When turned on, it watches the player only while the button is out, and ticks
 * only while something is playing.
 */
import { invoke } from "@tauri-apps/api/core";
import type { Snapshot } from "../panel/types";
import { progressFraction } from "./progress";

/**
 * The ring runs just inside the button's rim. Outside it, the window's shape
 * would cut it ragged, and part of it would be off screen against an edge.
 */
const INSET = 2.5;
const TICK_MS = 1000;

export class ProgressRing {
  private enabled = false;
  /** Where the button is, while it is out. */
  private at: { dx: number; dy: number } | null = null;
  /** Whether the player is being watched and the ring may be drawn. */
  private visible = false;
  private suppressed = false;
  private track: Snapshot["track"] = null;
  private reportedAt = 0;
  private timer = 0;

  constructor(
    private element: SVGSVGElement,
    private arc: SVGCircleElement,
    size: number,
  ) {
    this.resize(size);
    // Measures the circle as 100 units, so the dash is simply a percentage.
    arc.setAttribute("pathLength", "100");
  }

  resize(size: number) {
    this.element.setAttribute("viewBox", `${-size / 2} ${-size / 2} ${size} ${size}`);
    this.element.style.width = this.element.style.height = `${size}px`;
    this.arc.setAttribute("r", String(size / 2 - INSET));
  }

  enable(enabled: boolean) {
    this.enabled = enabled;
    this.sync();
  }

  /** The button is out, `dx`, `dy` from the window's centre. */
  show(dx: number, dy: number) {
    this.at = { dx, dy };
    this.sync();
  }

  hide() {
    this.at = null;
    this.sync();
  }

  private sync() {
    const visible = this.enabled && this.at !== null;
    if (visible && this.at) {
      const { dx, dy } = this.at;
      this.element.style.left = `calc(50% + ${dx}px - ${this.element.style.width} / 2)`;
      this.element.style.top = `calc(50% + ${dy}px - ${this.element.style.height} / 2)`;
    }
    if (visible !== this.visible) {
      this.visible = visible;
      // Anything remembered from last time may be out of date.
      if (visible) this.track = null;
      void invoke("media_watch_ring", { active: visible });
    }
    this.draw();
  }

  /** The recording indicator takes the ring's place. */
  suppress(suppressed: boolean) {
    this.suppressed = suppressed;
    this.draw();
  }

  update(snapshot: Snapshot) {
    this.track = snapshot.track;
    this.reportedAt = performance.now();
    this.draw();
  }

  private draw() {
    window.clearTimeout(this.timer);
    const since = (performance.now() - this.reportedAt) / 1000;
    const fraction =
      this.visible && !this.suppressed ? progressFraction(this.track, since) : null;
    this.element.toggleAttribute("hidden", fraction === null);
    if (fraction === null) return;
    this.arc.style.strokeDasharray = `${fraction * 100} 100`;
    if (fraction < 1) this.timer = window.setTimeout(() => this.draw(), TICK_MS);
  }
}
