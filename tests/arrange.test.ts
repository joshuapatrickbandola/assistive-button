import assert from "node:assert/strict";
import { test } from "node:test";
import { inOrder, moved, slotFor } from "../src/actions/arrange.ts";
import { buildMenu, entryId } from "../src/menu/tree.ts";
import { checkSettings } from "../src/settings-schema.ts";

const same = (item: string) => item;

test("named items come in the named order and the rest keep theirs", () => {
  assert.deepEqual(inOrder(["a", "b", "c", "d"], ["c", "a"], same), ["c", "a", "b", "d"]);
  assert.deepEqual(inOrder(["a", "b"], [], same), ["a", "b"]);
  // Names of things that no longer exist change nothing.
  assert.deepEqual(inOrder(["a", "b"], ["gone", "b"], same), ["b", "a"]);
});

test("moving keeps every entry and stays inside the list", () => {
  const list = ["a", "b", "c"];
  assert.deepEqual(moved(list, 0, 2), ["b", "c", "a"]);
  assert.deepEqual(moved(list, 2, 0), ["c", "a", "b"]);
  assert.deepEqual(moved(list, 1, 9), ["a", "c", "b"]);
  assert.deepEqual(moved(list, 1, -3), ["b", "a", "c"]);
  assert.deepEqual(list, ["a", "b", "c"]);
});

test("the first ring can be reordered, groups and single actions alike", () => {
  const actions = [{ id: "shot", group: "capture" }, { id: "dark", group: "system" }, { id: "music" }];
  const groups = [{ id: "capture" }, { id: "system" }];
  assert.deepEqual(buildMenu(actions, groups).map(entryId), ["capture", "system", "music"]);
  assert.deepEqual(buildMenu(actions, groups, ["music", "system"]).map(entryId), [
    "music",
    "system",
    "capture",
  ]);
});

test("stored action lists keep their text and drop the rest", () => {
  const { settings, problems } = checkSettings({
    actions: { disabled: ["system.lock", 5, null], order: "capture", menuOrder: ["music"] },
  });
  assert.deepEqual(settings.actions.disabled, ["system.lock"]);
  assert.deepEqual(settings.actions.order, []);
  assert.deepEqual(settings.actions.menuOrder, ["music"]);
  assert.deepEqual(problems.sort(), ["actions.disabled", "actions.order"]);
});

test("a dragged item goes after the ones above the pointer", () => {
  const middles = [10, 30, 50];
  assert.deepEqual([0, 11, 40, 99].map((y) => slotFor(middles, y)), [0, 1, 2, 3]);
  assert.equal(slotFor([], 5), 0);
});
