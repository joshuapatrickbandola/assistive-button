/**
 * Where the radial menu's items go. Coordinates are logical pixels relative to
 * the button's centre, with y downwards. No DOM here, so it is testable.
 */

export interface Bounds {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export type EdgeName = "left" | "right" | "top" | "bottom";

export interface Point {
  x: number;
  y: number;
}

export const ITEM_RADIUS = 20;
/** Smallest space between neighbouring items. */
const GAP = 8;
/** Space kept between an item and the end of the usable area. */
const MARGIN = 2;
const MIN_DISTANCE = 72;
/** The overlay window has no room for a wider ring than this. */
export const MAX_DISTANCE = 96;

/** Degrees, pointing from each edge into the screen. */
const INWARD: Record<EdgeName, number> = { left: 0, top: 90, right: 180, bottom: -90 };

function at(distance: number, degrees: number): Point {
  const radians = (degrees * Math.PI) / 180;
  return { x: distance * Math.cos(radians), y: distance * Math.sin(radians) };
}

function fits({ x, y }: Point, bounds: Bounds): boolean {
  const reach = ITEM_RADIUS + MARGIN;
  return (
    x - reach >= bounds.left &&
    x + reach <= bounds.right &&
    y - reach >= bounds.top &&
    y + reach <= bounds.bottom
  );
}

/**
 * The unbroken range of angles, as offsets from `base`, where an item fits. Of
 * several ranges it picks the one closest to pointing straight inwards.
 */
function freeArc(distance: number, base: number, bounds: Bounds): [number, number] | null {
  const runs: [number, number][] = [];
  for (let offset = -180; offset <= 180; offset++) {
    if (!fits(at(distance, base + offset), bounds)) continue;
    const last = runs[runs.length - 1];
    if (last && last[1] === offset - 1) last[1] = offset;
    else runs.push([offset, offset]);
  }
  const fromCentre = ([start, end]: [number, number]) =>
    start <= 0 && end >= 0 ? 0 : Math.min(Math.abs(start), Math.abs(end));
  runs.sort((a, b) => fromCentre(a) - fromCentre(b) || b[1] - b[0] - (a[1] - a[0]));
  return runs[0] ?? null;
}

/**
 * Fans `count` items around the button, towards the inside of the screen and
 * turned away from anything in the way. They are ordered left to right or top to
 * bottom. If even the widest ring is too small they are squeezed closer.
 */
export function radialLayout(count: number, edge: EdgeName, bounds: Bounds): Point[] {
  if (count <= 0) return [];
  const base = INWARD[edge];
  // Angles run clockwise, which reads backwards along these two edges.
  const reversed = edge === "right" || edge === "top";

  for (let distance = MIN_DISTANCE; ; distance += 8) {
    const last = distance >= MAX_DISTANCE;
    const radius = Math.min(distance, MAX_DISTANCE);
    const arc = freeArc(radius, base, bounds);
    const wanted =
      (2 * Math.asin((2 * ITEM_RADIUS + GAP) / (2 * radius)) * 180) / Math.PI;
    const room = arc ? arc[1] - arc[0] : 0;
    if ((arc && room >= wanted * (count - 1)) || last) {
      const [start, end] = arc ?? [-90, 90];
      const step = count > 1 ? Math.min(wanted, (end - start) / (count - 1)) : 0;
      const span = step * (count - 1);
      // Centred on straight inwards, then pushed back inside the free range.
      const first =
        count > 1
          ? Math.min(Math.max(-span / 2, start), end - span)
          : Math.min(Math.max(0, start), end);
      const points = Array.from({ length: count }, (_, i) => at(radius, base + first + i * step));
      return reversed ? points.reverse() : points;
    }
  }
}
