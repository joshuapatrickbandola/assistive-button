/** How the focus timer reads on the button. No DOM, so testable. */

/** Whole minutes left, rounded up; seconds, as `42s`, in the last minute. */
export function timeLabel(seconds: number): string {
  const whole = Math.max(0, Math.ceil(seconds));
  return whole < 60 ? `${whole}s` : String(Math.ceil(whole / 60));
}

/** The share of the time still to go, from 1 down to 0. */
export function remainingFraction(remaining: number, total: number): number {
  return total > 0 ? Math.min(Math.max(remaining / total, 0), 1) : 0;
}

/**
 * Milliseconds until the picture should next change: when the label does, and
 * often enough for a short phase's ring to move smoothly.
 */
export function nextRedraw(remaining: number, total: number): number {
  const untilSecond = (remaining - Math.floor(remaining)) * 1000 || 1000;
  // Long phases barely move in a second, so they may wait for several.
  const seconds = remaining > 60 ? Math.min(Math.floor(total / 200), 5) : 0;
  return Math.ceil(untilSecond + Math.max(seconds - 1, 0) * 1000) + 20;
}
