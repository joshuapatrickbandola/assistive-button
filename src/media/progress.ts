/** How far through a track the progress ring should be. No DOM, so testable. */

export interface Timed {
  playing: boolean;
  /** Seconds into the track when it was reported. */
  position: number;
  /** Seconds; zero if the player does not say. */
  duration: number;
}

/**
 * The fraction played, `secondsSince` after the report. `null` when there is no
 * ring to draw: nothing playing, or a track of unknown length.
 */
export function progressFraction(track: Timed | null, secondsSince: number): number | null {
  if (!track?.playing || !(track.duration > 0)) return null;
  return Math.min(Math.max((track.position + secondsSince) / track.duration, 0), 1);
}
