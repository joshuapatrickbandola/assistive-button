import assert from "node:assert/strict";
import { test } from "node:test";
import { progressFraction } from "../src/media/progress.ts";

const track = { playing: true, position: 30, duration: 120 };

test("moves on from the reported position", () => {
  assert.equal(progressFraction(track, 0), 0.25);
  assert.equal(progressFraction(track, 30), 0.5);
});

test("stays between empty and full", () => {
  assert.equal(progressFraction(track, 500), 1);
  assert.equal(progressFraction({ ...track, position: -5 }, 0), 0);
});

test("draws nothing without a playing track of known length", () => {
  assert.equal(progressFraction(null, 0), null);
  assert.equal(progressFraction({ ...track, playing: false }, 0), null);
  assert.equal(progressFraction({ ...track, duration: 0 }, 0), null);
  assert.equal(progressFraction({ ...track, duration: Number.NaN }, 0), null);
});
