/**
 * Draws lasting states on the button: the focus timer and a muted microphone. It
 * redraws only while the button is showing the timer.
 */
import { nextRedraw, remainingFraction, timeLabel } from "./time";

/** Mirrors `Status` in `live.rs`. */
export interface LiveStatus {
  micMuted: boolean;
  timer: null | { phase: "focus" | "break"; remaining: number; total: number };
}

/** The scenes that say where the button is, or that it has gone. */
interface ButtonScene {
  kind: string;
  running?: boolean;
  dx?: number;
  dy?: number;
}

export class StatusIndicator {
  private status: LiveStatus = { micMuted: false, timer: null };
  private reportedAt = 0;
  private at: { dx: number; dy: number } | null = null;
  /** The recording indicator has the button to itself. */
  private recording = false;
  private nextDraw = 0;

  constructor(
    private element: SVGSVGElement,
    private size: number,
  ) {
    this.resize(size);
  }

  resize(size: number) {
    this.size = size;
    this.element.style.width = this.element.style.height = `${size}px`;
    this.draw();
  }

  /** Keeps track of the button from the backend's scenes. */
  follow(scene: ButtonScene) {
    if (scene.kind === "free") this.at = { dx: scene.dx!, dy: scene.dy! };
    else if (["bump", "retract", "absorb", "clear"].includes(scene.kind)) this.at = null;
    else if (scene.kind === "recording-clock") this.recording = scene.running!;
    else return;
    this.draw();
  }

  update(status: LiveStatus) {
    this.status = status;
    this.reportedAt = performance.now();
    this.draw();
  }

  private part(id: string) {
    return this.element.querySelector<SVGElement>(`#${id}`)!;
  }

  private draw() {
    window.clearTimeout(this.nextDraw);
    const { micMuted, timer } = this.status;
    const shown = this.at !== null && !this.recording && (micMuted || timer !== null);
    this.element.toggleAttribute("hidden", !shown);
    if (!shown || !this.at) return;
    this.element.style.left = `calc(50% + ${this.at.dx - this.size / 2}px)`;
    this.element.style.top = `calc(50% + ${this.at.dy - this.size / 2}px)`;

    const labels: string[] = [];
    this.part("status-mic").toggleAttribute("hidden", !micMuted);
    if (micMuted) labels.push("Microphone muted");
    this.part("status-timer").toggleAttribute("hidden", !timer);
    if (timer) {
      const since = (performance.now() - this.reportedAt) / 1000;
      const remaining = Math.max(timer.remaining - since, 0);
      this.part("status-timer").classList.toggle("break", timer.phase === "break");
      const left = remainingFraction(remaining, timer.total) * 100;
      this.part("status-arc").style.strokeDasharray = `${left} 100`;
      // The crossed-out microphone takes the middle; the ring still shows time.
      const text = this.part("status-time");
      text.textContent = micMuted ? "" : timeLabel(remaining);
      labels.push(`${timer.phase === "focus" ? "Focus" : "Break"}: ${timeLabel(remaining)}`);
      if (remaining > 0) {
        this.nextDraw = window.setTimeout(() => this.draw(), nextRedraw(remaining, timer.total));
      }
    }
    this.element.setAttribute("aria-label", labels.join(". "));
  }
}
