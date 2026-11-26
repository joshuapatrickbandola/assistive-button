/** A damped spring, used for everything that should feel soft. */
export class Spring {
  target: number;
  private velocity = 0;

  constructor(
    public value: number,
    private stiffness = 520,
    /** 1 settles without overshoot; lower values wobble. */
    private damping = 0.7,
  ) {
    this.target = value;
  }

  /** Jumps straight to `value`, with no motion left over. */
  set(value: number) {
    this.value = value;
    this.target = value;
    this.velocity = 0;
  }

  kick(velocity: number) {
    this.velocity += velocity;
  }

  step(seconds: number) {
    const friction = 2 * Math.sqrt(this.stiffness) * this.damping;
    const force = this.stiffness * (this.target - this.value) - friction * this.velocity;
    this.velocity += force * seconds;
    this.value += this.velocity * seconds;
    if (this.settled) this.set(this.target);
  }

  get settled() {
    return Math.abs(this.target - this.value) < 0.02 && Math.abs(this.velocity) < 0.5;
  }
}
