/** Names for things chosen by their path. No DOM, so testable. */

/** Programs and shortcuts are known by their names without the ending. */
const PROGRAM = /\.(exe|lnk|url|bat|cmd|msc)$/i;

export function nameFromPath(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  return (parts[parts.length - 1] ?? "").replace(PROGRAM, "");
}
