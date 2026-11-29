/**
 * The red ring and elapsed time drawn on the button while the screen is being
 * recorded. The clock ticks only for as long as that lasts.
 */

/** Seconds as `m:ss`, or `h:mm:ss` from an hour on. */
function elapsed(seconds: number): string {
  const two = (value: number) => String(value).padStart(2, "0");
  const [hours, minutes] = [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60];
  const rest = two(seconds % 60);
  return hours ? `${hours}:${two(minutes)}:${rest}` : `${minutes}:${rest}`;
}

export class RecordingIndicator {
  private startedAt: number | null = null;
  private timer = 0;

  constructor(
    private element: HTMLElement,
    private size: number,
  ) {}

  resize(size: number) {
    this.size = size;
  }

  /** Shows it on the button, which sits `dx`, `dy` from the window's centre. */
  show(dx: number, dy: number) {
    this.element.style.width = this.element.style.height = `${this.size}px`;
    this.element.style.left = `calc(50% + ${dx - this.size / 2}px)`;
    this.element.style.top = `calc(50% + ${dy - this.size / 2}px)`;
    this.element.hidden = false;
    // Moving the button redraws it without restarting the clock.
    if (this.startedAt === null) {
      this.startedAt = performance.now();
      this.timer = window.setInterval(() => this.update(), 250);
      this.update();
    }
  }

  hide() {
    window.clearInterval(this.timer);
    this.startedAt = null;
    this.element.hidden = true;
  }

  private update() {
    if (this.startedAt === null) return;
    const text = elapsed(Math.floor((performance.now() - this.startedAt) / 1000));
    if (this.element.textContent !== text) this.element.textContent = text;
  }
}
