import assert from "node:assert/strict";
import { test } from "node:test";
import { clampPoint, describePixel } from "../src/selector/pixels.ts";

const frame = {
  width: 2,
  height: 2,
  data: new Uint8ClampedArray([0, 0, 0, 255, 255, 8, 160, 255, 1, 2, 3, 255, 9, 9, 9, 255]),
};

test("writes a pixel the same way the app does", () => {
  assert.deepEqual(describePixel(frame, 1, 0), { hex: "#FF08A0", rgb: "rgb(255, 8, 160)" });
  assert.deepEqual(describePixel(frame, 0, 1), { hex: "#010203", rgb: "rgb(1, 2, 3)" });
});

test("keeps a point on the frame", () => {
  assert.deepEqual(clampPoint(frame, -5, 0.9), [0, 0]);
  assert.deepEqual(clampPoint(frame, 1.7, 40), [1, 1]);
});
