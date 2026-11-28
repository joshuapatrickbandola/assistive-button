import assert from "node:assert/strict";
import { test } from "node:test";
import { type Bounds, type EdgeName, ITEM_RADIUS, radialLayout } from "../src/menu/layout.ts";

/** The screen as seen from a button resting on `edge`, far from the corners. */
const middleOf: Record<EdgeName, Bounds> = {
  left: { left: -24, top: -500, right: 1896, bottom: 500 },
  right: { left: -1896, top: -500, right: 24, bottom: 500 },
  top: { left: -900, top: -24, right: 900, bottom: 1000 },
  bottom: { left: -900, top: -1000, right: 900, bottom: 24 },
};

function check(points: { x: number; y: number }[], bounds: Bounds, label: string) {
  for (const [i, a] of points.entries()) {
    assert.ok(a.x - ITEM_RADIUS >= bounds.left && a.x + ITEM_RADIUS <= bounds.right, label);
    assert.ok(a.y - ITEM_RADIUS >= bounds.top && a.y + ITEM_RADIUS <= bounds.bottom, label);
    for (const b of points.slice(i + 1)) {
      assert.ok(Math.hypot(a.x - b.x, a.y - b.y) >= 2 * ITEM_RADIUS, `${label}: overlap`);
    }
    // Clear of the button itself.
    assert.ok(Math.hypot(a.x, a.y) >= 24 + ITEM_RADIUS, label);
  }
}

test("fans inwards from every edge without overlapping or leaving the screen", () => {
  for (const edge of Object.keys(middleOf) as EdgeName[]) {
    for (let count = 1; count <= 5; count++) {
      const points = radialLayout(count, edge, middleOf[edge]);
      assert.equal(points.length, count);
      check(points, middleOf[edge], `${edge} x${count}`);
    }
  }
});

test("a single item points straight inwards", () => {
  const [point] = radialLayout(1, "left", middleOf.left);
  assert.ok(point.x > 70 && Math.abs(point.y) < 1);
});

test("items read top to bottom on side edges and left to right on the others", () => {
  for (const edge of ["left", "right"] as const) {
    const ys = radialLayout(3, edge, middleOf[edge]).map((p) => p.y);
    assert.deepEqual(ys, [...ys].sort((a, b) => a - b), edge);
  }
  for (const edge of ["top", "bottom"] as const) {
    const xs = radialLayout(3, edge, middleOf[edge]).map((p) => p.x);
    assert.deepEqual(xs, [...xs].sort((a, b) => a - b), edge);
  }
});

test("turns away from corners", () => {
  // Resting as close to each end of an edge as the button is allowed to.
  const corners: [EdgeName, Bounds][] = [
    ["left", { left: -24, top: -64, right: 1896, bottom: 1015 }],
    ["left", { left: -24, top: -1015, right: 1896, bottom: 64 }],
    ["right", { left: -1896, top: -64, right: 24, bottom: 1015 }],
    ["top", { left: -64, top: -24, right: 1855, bottom: 1056 }],
    ["top", { left: -1855, top: -24, right: 64, bottom: 1056 }],
  ];
  for (const [edge, bounds] of corners) {
    // Up to seven, the most a group needs with its Back item.
    for (let count = 1; count <= 7; count++) {
      const points = radialLayout(count, edge, bounds);
      assert.equal(points.length, count);
      check(points, bounds, `${edge} corner x${count} ${JSON.stringify(bounds)}`);
    }
  }
});

test("fits a full ring of seven along an edge", () => {
  for (const edge of Object.keys(middleOf) as EdgeName[]) {
    check(radialLayout(7, edge, middleOf[edge]), middleOf[edge], `${edge} x7`);
  }
});

test("keeps every item within the window's reach", () => {
  const tight: Bounds = { left: -24, top: -64, right: 1896, bottom: 968 };
  for (let count = 1; count <= 7; count++) {
    for (const point of radialLayout(count, "left", tight)) {
      assert.ok(Math.hypot(point.x, point.y) + ITEM_RADIUS <= 124, `x${count}`);
    }
  }
});

test("still places every item when they cannot all fit comfortably", () => {
  assert.equal(radialLayout(12, "left", middleOf.left).length, 12);
  assert.equal(radialLayout(3, "left", { left: 0, top: 0, right: 0, bottom: 0 }).length, 3);
  assert.deepEqual(radialLayout(0, "left", middleOf.left), []);
});
