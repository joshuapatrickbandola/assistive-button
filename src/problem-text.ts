/** Words for what went wrong. It imports nothing, so it is testable. */

const LONGEST = 300;

/** A short, one-line description of anything that was thrown. */
export function describeError(error: unknown): string {
  const text = error instanceof Error ? error.message : String(error ?? "");
  const line = text.replace(/\s+/g, " ").trim();
  if (!line) return "no reason was given";
  return line.length > LONGEST ? `${line.slice(0, LONGEST - 1)}…` : line;
}
