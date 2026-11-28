import assert from "node:assert/strict";
import { test } from "node:test";
import { nextRedraw, remainingFraction, timeLabel } from "../src/indicators/time.ts";

test("shows minutes rounded up, then seconds in the last minute", () => {
  assert.equal(timeLabel(25 * 60), "25");
  assert.equal(timeLabel(24 * 60 + 1), "25");
  assert.equal(timeLabel(61), "2");
  assert.equal(timeLabel(60), "1");
  assert.equal(timeLabel(59.2), "1");
  assert.equal(timeLabel(59), "59s");
  assert.equal(timeLabel(0.1), "1s");
  assert.equal(timeLabel(-4), "0s");
});

test("the ring empties from full to nothing", () => {
  assert.equal(remainingFraction(1500, 1500), 1);
  assert.equal(remainingFraction(375, 1500), 0.25);
  assert.equal(remainingFraction(-1, 1500), 0);
  assert.equal(remainingFraction(10, 0), 0);
});

test("redraws on the second, less often during long stretches", () => {
  assert.equal(nextRedraw(30.4, 1500), 420);
  assert.equal(nextRedraw(30, 1500), 1020);
  assert.ok(nextRedraw(1200.5, 1500) >= 4000 && nextRedraw(1200.5, 1500) <= 5020);
});
