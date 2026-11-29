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

/**
 * The two distances of a staggered ring, used when one ring would overlap. The
 * inner one still clears the button; the outer one still fits in the window.
 */
const STAGGER: [number, number] = [66, 103];
/** Closest two item centres may be. */
const NO_TOUCH = 2 * ITEM_RADIUS + 2;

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

function overlaps(points: Point[]): boolean {
  return points.some((a, i) =>
    points.slice(i + 1).some((b) => Math.hypot(a.x - b.x, a.y - b.y) < NO_TOUCH),
  );
}

/**
 * Items alternating between two distances, spread over the angles that are free
 * at both. `null` if that does not keep them apart.
 */
function staggered(count: number, base: number, bounds: Bounds): Point[] | null {
  const inner = freeArc(STAGGER[0], base, bounds);
  const outer = freeArc(STAGGER[1], base, bounds);
  if (!inner || !outer || count < 2) return null;
  const start = Math.max(inner[0], outer[0]);
  const end = Math.min(inner[1], outer[1]);
  if (end <= start) return null;
  const wanted = (2 * Math.asin(NO_TOUCH / (2 * STAGGER[0])) * 180) / Math.PI / 2;
  const step = Math.min(wanted * 1.1, (end - start) / (count - 1));
  const first = Math.min(Math.max((-step * (count - 1)) / 2, start), end - step * (count - 1));
  const points = Array.from({ length: count }, (_, i) =>
    at(STAGGER[i % 2], base + first + i * step),
  );
  return overlaps(points) ? null : points;
}

/**
 * Fans `count` items around the button, towards the inside of the screen and
 * turned away from anything in the way. They are ordered left to right or top to
 * bottom. If even the widest ring is too small they are staggered, and only if
 * that fails too are they squeezed closer.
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
      const ring = Array.from({ length: count }, (_, i) => at(radius, base + first + i * step));
      const points = (overlaps(ring) && staggered(count, base, bounds)) || ring;
      return reversed ? points.reverse() : points;
    }
  }
}

/** Space between a label and the item it names. */
const LABEL_GAP = 6;

export interface Size {
  width: number;
  height: number;
}

/** Whether a box with its top-left corner at `box` overlaps a circle. */
function touches(box: Point, size: Size, centre: Point, radius: number): boolean {
  const nearestX = Math.min(Math.max(centre.x, box.x), box.x + size.width);
  const nearestY = Math.min(Math.max(centre.y, box.y), box.y + size.height);
  return Math.hypot(centre.x - nearestX, centre.y - nearestY) < radius;
}

/**
 * The top-left corner for the label of item `index`, inside `area`. It never
 * covers that item, so the item can always be clicked, and it keeps off the
 * other items and the button wherever there is a place that does. It prefers to
 * sit just beyond its item, as seen from the button.
 */
export function labelPosition(
  items: Point[],
  index: number,
  size: Size,
  area: Bounds,
  buttonRadius = 24,
): Point {
  const item = items[index];
  const { width, height } = size;
  const length = Math.hypot(item.x, item.y) || 1;
  const away = { x: item.x / length, y: item.y / length };
  const side = ITEM_RADIUS + LABEL_GAP;
  const centred = { x: item.x - width / 2, y: item.y - height / 2 };
  const along = (distance: number) => ({
    x: centred.x + away.x * distance,
    y: centred.y + away.y * distance,
  });
  // Outwards only as far as the box needs to clear the round item.
  let clearance = side;
  while (clearance < 200 && touches(along(clearance), size, item, side)) clearance++;
  const topOfAll = Math.min(...items.map((p) => p.y)) - side - height;
  const bottomOfAll = Math.max(...items.map((p) => p.y)) + side;
  // In order of preference.
  const places: Point[] = [
    along(clearance),
    { x: centred.x, y: item.y - side - height },
    { x: centred.x, y: item.y + side },
    { x: item.x + side, y: centred.y },
    { x: item.x - side - width, y: centred.y },
    { x: centred.x, y: topOfAll },
    { x: centred.x, y: bottomOfAll },
  ];

  const clamp = (value: number, low: number, high: number) =>
    Math.min(Math.max(value, low), Math.max(low, high));
  let best = places[0];
  let bestCost = Infinity;
  places.forEach((place, order) => {
    // Slid, if need be, until all of it shows.
    const box = {
      x: clamp(place.x, area.left, area.right - width),
      y: clamp(place.y, area.top, area.bottom - height),
    };
    // Covering its own item is what must never happen.
    let cost = touches(box, size, item, ITEM_RADIUS + 2) ? 1_000_000 : 0;
    items.forEach((other, i) => {
      if (i !== index && touches(box, size, other, ITEM_RADIUS)) cost += 1000;
    });
    if (touches(box, size, { x: 0, y: 0 }, buttonRadius)) cost += 500;
    cost += order;
    if (cost < bestCost) {
      best = box;
      bestCost = cost;
    }
  });
  return best;
}

/** Side of one cell of the grid; items sit in the middle of each. */
const CELL = 2 * ITEM_RADIUS + GAP;
/** Space between the outer cells and the edge of the grid's panel. */
const PANEL_PADDING = 6;
/** Space between the button and the grid's panel. */
const PANEL_GAP = 10;

export function gridColumns(count: number): number {
  return count <= 1 ? 1 : count <= 4 ? 2 : 3;
}

/**
 * Items in rows beside the button, on the inside of the screen, kept within the
 * bounds along the edge. They are in reading order.
 */
export function gridLayout(
  count: number,
  edge: EdgeName,
  bounds: Bounds,
  buttonRadius = 24,
): Point[] {
  if (count <= 0) return [];
  const columns = gridColumns(count);
  const width = columns * CELL;
  const height = Math.ceil(count / columns) * CELL;
  const away = buttonRadius + PANEL_GAP + PANEL_PADDING;
  const room = PANEL_PADDING + MARGIN;
  const along = (length: number, low: number, high: number) =>
    Math.min(Math.max(-length / 2, low + room), Math.max(low + room, high - room - length));
  const sideways = edge === "left" || edge === "right";
  const left = sideways
    ? edge === "left"
      ? away
      : -away - width
    : along(width, bounds.left, bounds.right);
  const top = sideways
    ? along(height, bounds.top, bounds.bottom)
    : edge === "top"
      ? away
      : -away - height;
  return Array.from({ length: count }, (_, i) => ({
    x: left + CELL * ((i % columns) + 0.5),
    y: top + CELL * (Math.floor(i / columns) + 0.5),
  }));
}

/** The panel behind a grid of items, as its top-left corner and size. */
export function gridPanel(items: Point[]): Point & Size {
  const reach = CELL / 2 + PANEL_PADDING;
  const xs = items.map((p) => p.x);
  const ys = items.map((p) => p.y);
  const x = Math.min(...xs) - reach;
  const y = Math.min(...ys) - reach;
  return { x, y, width: Math.max(...xs) + reach - x, height: Math.max(...ys) + reach - y };
}

/**
 * Where a grid's label goes: below the panel, or above it if there is no room.
 * Every item then stays in view.
 */
export function gridLabel(items: Point[], size: Size, area: Bounds): Point {
  const panel = gridPanel(items);
  const below = panel.y + panel.height + LABEL_GAP;
  const y = below + size.height <= area.bottom ? below : panel.y - LABEL_GAP - size.height;
  const x = panel.x + (panel.width - size.width) / 2;
  return {
    x: Math.min(Math.max(x, area.left), Math.max(area.left, area.right - size.width)),
    y: Math.max(y, area.top),
  };
}

/**
 * The item an arrow key moves to in a grid. Left and right follow reading order;
 * up and down stay in their column and wrap around it. From no selection (-1),
 * forwards starts at the first item and back at the last.
 */
export function gridStep(
  index: number,
  key: "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown",
  count: number,
): number {
  const forwards = key === "ArrowRight" || key === "ArrowDown";
  if (index < 0) return forwards ? 0 : count - 1;
  if (key === "ArrowRight" || key === "ArrowLeft") {
    return (index + (forwards ? 1 : -1) + count) % count;
  }
  const columns = gridColumns(count);
  const next = index + (forwards ? columns : -columns);
  if (next >= 0 && next < count) return next;
  const column = index % columns;
  if (forwards) return column;
  // The lowest item of this column.
  return column + columns * Math.floor((count - 1 - column) / columns);
}
