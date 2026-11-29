/**
 * How long everything in the button's animation takes. Nothing may be seen
 * moving for much more than 200ms, with one exception, `absorb`;
 * `tests/motion.test.ts` holds these to it.
 * It imports nothing, so it is testable.
 */

/** Fixed-length parts, in milliseconds. */
export const DURATION = {
  /** The neck thinning and snapping as the button comes free. */
  detach: 150,
  /**
   * The button merging into an edge, with the ripple it leaves. Longer than the
   * rest on purpose: at 200ms it felt abrupt in use.
   */
  absorb: 460,
  /** A bump, or a button let go too soon, going back into the edge. */
  retract: 200,
  /** Within a retract, a pulled drop reaching the edge. */
  retractSlide: 140,
  /** Fades, used instead of motion when the system asks for less of it. */
  fade: 150,
};

/** Springs have no set length: stiffness and damping decide how long they move. */
export const SPRING = {
  /** The bump growing out of the edge. */
  bump: { stiffness: 720, damping: 0.58 },
  /** The squash and stretch of the free button. */
  wobble: { stiffness: 950, damping: 0.35 },
};

/** Pushes given to the wobble. */
export const KICK = {
  /** As the button pinches off. */
  detach: 6.3,
  /** To confirm that an action was chosen. */
  click: -5,
};

/** The bump's resting height, which its spring grows to. */
export const BUMP_HEIGHT = 20;
