import assert from "node:assert/strict";
import { test } from "node:test";
import { buildMenu } from "../src/menu/tree.ts";

const groups = [{ id: "capture" }, { id: "tools" }, { id: "system" }];
const action = (id: string, group?: string) => ({ id, group });

const describe = (entries: ReturnType<typeof buildMenu<ReturnType<typeof action>, { id: string }>>) =>
  entries.map((entry) =>
    entry.kind === "group"
      ? `${entry.group.id}(${entry.actions.map((a) => a.id).join(" ")})`
      : entry.action.id,
  );

test("orders groups as declared and keeps list order inside them", () => {
  const actions = [action("lock", "system"), action("music"), action("shot", "capture"), action("awake", "system")];
  assert.deepEqual(describe(buildMenu(actions, groups)), ["capture(shot)", "system(lock awake)", "music"]);
});

test("leaves out groups with nothing in them", () => {
  assert.deepEqual(describe(buildMenu([action("music")], groups)), ["music"]);
  assert.deepEqual(buildMenu([], groups), []);
});

test("never loses an action that names an unknown group", () => {
  assert.deepEqual(describe(buildMenu([action("odd", "nowhere")], groups)), ["odd"]);
});
