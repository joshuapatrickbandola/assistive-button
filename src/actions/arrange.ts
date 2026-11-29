/** Puts things in the user's order. No DOM or app calls, so it is testable. */

/**
 * `items` in the order their ids appear in `order`. Those it does not name keep
 * their own order, after the ones it does.
 */
export function inOrder<T>(items: T[], order: string[], id: (item: T) => string): T[] {
  const rank = (item: T) => {
    const at = order.indexOf(id(item));
    return at < 0 ? order.length : at;
  };
  // Sorting is stable, which keeps the unnamed ones as they were.
  return [...items].sort((a, b) => rank(a) - rank(b));
}

/** A copy of `list` with the entry at `from` moved to `to`. */
export function moved<T>(list: T[], from: number, to: number): T[] {
  const copy = [...list];
  const [entry] = copy.splice(from, 1);
  copy.splice(Math.min(Math.max(to, 0), copy.length), 0, entry);
  return copy;
}

/**
 * Where an item being dragged belongs: after every other item whose middle is
 * above the pointer. `middles` are those of the other items, top to bottom.
 */
export function slotFor(middles: number[], pointer: number): number {
  return middles.filter((middle) => middle < pointer).length;
}
