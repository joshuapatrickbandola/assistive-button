/**
 * The optional ring around the button showing how far the current track has got.
 * It watches the player only while the button is out, and ticks only while
 * something is playing.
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
    const radius = size / 2 - INSET;
    const side = size;
    element.setAttribute("viewBox", `${-side / 2} ${-side / 2} ${side} ${side}`);
    element.style.width = element.style.height = `${side}px`;
    arc.setAttribute("r", String(radius));
    // Measures the circle as 100 units, so the dash is simply a percentage.
    arc.setAttribute("pathLength", "100");
  }

  /** The button is out, `dx`, `dy` from the window's centre. */
  show(dx: number, dy: number) {
    this.element.style.left = `calc(50% + ${dx}px - ${this.element.style.width} / 2)`;
    this.element.style.top = `calc(50% + ${dy}px - ${this.element.style.height} / 2)`;
    if (!this.visible) {
      this.visible = true;
      // Anything remembered from last time may be out of date.
      this.track = null;
      void invoke("media_watch_ring", { active: true });
    }
    this.draw();
  }

  hide() {
    if (!this.visible) return;
    this.visible = false;
    void invoke("media_watch_ring", { active: false });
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
