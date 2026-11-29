import assert from "node:assert/strict";
import { test } from "node:test";
import { checkSettings, defaultSettings } from "../src/settings-schema.ts";

test("nothing stored means the defaults, with nothing to report", () => {
  for (const stored of [{}, { button: {} }]) {
    const { settings, problems } = checkSettings(stored);
    assert.deepEqual(settings, defaultSettings);
    assert.deepEqual(problems, []);
  }
});

test("the defaults pass their own check", () => {
  const { settings, problems } = checkSettings(structuredClone(defaultSettings));
  assert.deepEqual(settings, defaultSettings);
  assert.deepEqual(problems, []);
});

test("stored values are kept and the rest filled in", () => {
  const { settings, problems } = checkSettings({
    button: { size: 56, edges: { right: "on" } },
    theme: "dark",
    launch: { folders: [{ label: "Work", path: "C:/Work" }] },
  });
  assert.equal(settings.button.size, 56);
  assert.equal(settings.button.edges.right, "on");
  assert.equal(settings.button.edges.left, "auto");
  assert.equal(settings.button.hoverDelayMs, 400);
  assert.equal(settings.theme, "dark");
  assert.deepEqual(settings.launch.folders, [{ label: "Work", path: "C:/Work" }]);
  assert.deepEqual(problems, []);
});

test("wrong types and unknown words get their defaults and are named", () => {
  const { settings, problems } = checkSettings({
    button: { size: "big", edges: { top: "sometimes" } },
    menu: 7,
    theme: "blue",
    clipboardHistory: { enabled: "yes" },
    timer: { focusMinutes: Number.NaN },
  });
  assert.deepEqual(settings, defaultSettings);
  assert.deepEqual(problems.sort(), [
    "button.edges.top",
    "button.size",
    "clipboardHistory.enabled",
    "menu",
    "theme",
    "timer.focusMinutes",
  ]);
});

test("numbers are brought into range", () => {
  const { settings, problems } = checkSettings({
    button: { size: 500, absorbDelayMs: 0 },
    capture: { recording: { fps: 1 } },
  });
  assert.equal(settings.button.size, 72);
  assert.equal(settings.button.absorbDelayMs, 500);
  assert.equal(settings.capture.recording.fps, 5);
  assert.equal(problems.length, 3);
});

test("unusable list entries are dropped and the good ones kept", () => {
  const good = { label: "Site", target: "https://example.com" };
  const { settings, problems } = checkSettings({
    launch: { favorites: [good, { label: "No target" }, "text", null], folders: "none" },
  });
  assert.deepEqual(settings.launch.favorites, [good]);
  assert.deepEqual(settings.launch.folders, []);
  assert.deepEqual(problems.sort(), ["launch.favorites", "launch.folders"]);
});

test("unknown settings are ignored and the defaults are never changed", () => {
  const { settings } = checkSettings({ surprise: true, button: { extra: 1 } });
  assert.deepEqual(settings, defaultSettings);
  settings.launch.folders.push({ label: "x", path: "y" });
  settings.button.size = 40;
  assert.deepEqual(defaultSettings.launch.folders, []);
  assert.equal(defaultSettings.button.size, 48);
});
