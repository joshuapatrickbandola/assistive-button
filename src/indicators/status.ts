/** Draws lasting states on the button, such as a muted microphone. */

/** Mirrors `Status` in `live.rs`. */
export interface LiveStatus {
  micMuted: boolean;
}

/** The scenes that say where the button is, or that it has gone. */
interface ButtonScene {
  kind: string;
  active?: boolean;
  dx?: number;
  dy?: number;
}

export class StatusIndicator {
  private status: LiveStatus = { micMuted: false };
  private at: { dx: number; dy: number } | null = null;
  /** The recording indicator has the button to itself. */
  private recording = false;

  constructor(
    private element: SVGSVGElement,
    private size: number,
  ) {
    element.style.width = element.style.height = `${size}px`;
  }

  /** Keeps track of the button from the backend's scenes. */
  follow(scene: ButtonScene) {
    if (scene.kind === "free") this.at = { dx: scene.dx!, dy: scene.dy! };
    else if (["bump", "retract", "absorb", "clear"].includes(scene.kind)) this.at = null;
    else if (scene.kind === "recording") this.recording = scene.active!;
    else return;
    this.draw();
  }

  update(status: LiveStatus) {
    this.status = status;
    this.draw();
  }

  private draw() {
    const { micMuted } = this.status;
    const shown = this.at !== null && !this.recording && micMuted;
    this.element.toggleAttribute("hidden", !shown);
    this.element.setAttribute("aria-label", micMuted ? "Microphone muted" : "");
    this.element.querySelector("#status-mic")!.toggleAttribute("hidden", !micMuted);
    if (!shown || !this.at) return;
    this.element.style.left = `calc(50% + ${this.at.dx - this.size / 2}px)`;
    this.element.style.top = `calc(50% + ${this.at.dy - this.size / 2}px)`;
  }
}
