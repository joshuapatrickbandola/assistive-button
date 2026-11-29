import assert from "node:assert/strict";
import { test } from "node:test";
import { type KeyPress, pressed } from "../src/preferences/accelerator.ts";

const press = (code: string, ...held: ("ctrl" | "alt" | "shift" | "meta")[]): KeyPress => ({
  code,
  ctrlKey: held.includes("ctrl"),
  altKey: held.includes("alt"),
  shiftKey: held.includes("shift"),
  metaKey: held.includes("meta"),
});

test("a key with modifiers becomes a shortcut in a fixed order", () => {
  const cases: [KeyPress, string][] = [
    [press("KeyB", "alt", "ctrl"), "Ctrl+Alt+B"],
    [press("Digit7", "shift", "ctrl"), "Ctrl+Shift+7"],
    [press("Space", "ctrl", "alt"), "Ctrl+Alt+Space"],
    [press("ArrowUp", "meta", "shift"), "Shift+Super+ArrowUp"],
    [press("Numpad3", "alt"), "Alt+Numpad3"],
    [press("BracketLeft", "ctrl"), "Ctrl+BracketLeft"],
  ];
  for (const [keys, value] of cases) {
    assert.deepEqual(pressed(keys), { kind: "shortcut", value });
  }
});

test("function keys work on their own", () => {
  assert.deepEqual(pressed(press("F8")), { kind: "shortcut", value: "F8" });
  assert.deepEqual(pressed(press("F24", "shift")), { kind: "shortcut", value: "Shift+F24" });
});

test("typing keys need Ctrl, Alt or Windows", () => {
  assert.deepEqual(pressed(press("KeyB")), { kind: "needs-modifier" });
  assert.deepEqual(pressed(press("KeyB", "shift")), { kind: "needs-modifier" });
});

test("modifiers alone are not finished, and unknown keys are refused", () => {
  for (const code of ["ControlLeft", "AltRight", "ShiftLeft", "MetaLeft"]) {
    assert.deepEqual(pressed(press(code, "ctrl")), { kind: "incomplete" });
  }
  for (const code of ["CapsLock", "ContextMenu", "F25", "IntlBackslash", ""]) {
    assert.deepEqual(pressed(press(code, "ctrl")), { kind: "unsupported" });
  }
});
