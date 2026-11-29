/** Arranges the flat action list into what the menu shows. No DOM, so testable. */
import { inOrder } from "../actions/arrange.ts";

export interface Grouped {
  group?: string;
}

export type MenuEntry<A, G> = { kind: "group"; group: G; actions: A[] } | { kind: "action"; action: A };

/** What the menu's order knows an entry by. */
export function entryId(entry: MenuEntry<{ id?: string }, { id: string }>): string {
  return entry.kind === "group" ? entry.group.id : (entry.action.id ?? "");
}

/**
 * Groups come first, in the order of `groups`, each with its actions in list
 * order; a group without actions is left out. Ungrouped actions follow. An
 * action naming an unknown group is treated as ungrouped, so it is never lost.
 * `order` names groups and ungrouped actions to put elsewhere.
 */
export function buildMenu<A extends Grouped & { id?: string }, G extends { id: string }>(
  actions: A[],
  groups: G[],
  order: string[] = [],
): MenuEntry<A, G>[] {
  const known = new Set(groups.map((group) => group.id));
  const grouped = groups.flatMap((group): MenuEntry<A, G>[] => {
    const members = actions.filter((action) => action.group === group.id);
    return members.length ? [{ kind: "group", group, actions: members }] : [];
  });
  const loose = actions
    .filter((action) => !action.group || !known.has(action.group))
    .map((action): MenuEntry<A, G> => ({ kind: "action", action }));
  return inOrder([...grouped, ...loose], order, entryId);
}
