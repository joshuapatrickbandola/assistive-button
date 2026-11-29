import assert from "node:assert/strict";
import { test } from "node:test";
import {
  type Bounds,
  type EdgeName,
  gridLabel,
  gridLayout,
  gridPanel,
  gridStep,
  ITEM_RADIUS,
  labelPosition,
  radialLayout,
} from "../src/menu/layout.ts";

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

function distanceToBox(
  point: { x: number; y: number },
  box: { x: number; y: number },
  size: { width: number; height: number },
) {
  const x = Math.min(Math.max(point.x, box.x), box.x + size.width);
  const y = Math.min(Math.max(point.y, box.y), box.y + size.height);
  return Math.hypot(point.x - x, point.y - y);
}

/** The screen as seen from the button, cut down to the overlay window around it. */
function visibleArea(screen: Bounds, dx: number, dy: number): Bounds {
  // Half the overlay window: see `canvas` in controller.rs.
  const half = 370;
  return {
    left: Math.max(screen.left, -half - dx),
    top: Math.max(screen.top, -half - dy),
    right: Math.min(screen.right, half - dx),
    bottom: Math.min(screen.bottom, half - dy),
  };
}

test("a label never covers its own item, however little room there is", () => {
  const screens: [EdgeName, Bounds][] = [
    ...(Object.keys(middleOf) as EdgeName[]).map((e): [EdgeName, Bounds] => [e, middleOf[e]]),
    ["left", { left: -24, top: -64, right: 1896, bottom: 968 }],
    ["left", { left: -24, top: -968, right: 1896, bottom: 64 }],
    ["top", { left: -64, top: -24, right: 1855, bottom: 1008 }],
  ];
  // How far the button is drawn from the window's centre depends on the pull.
  const offsets = [-100, -60, -40, 0, 40, 60, 100];
  let checked = 0;
  for (const [edge, screen] of screens) {
    for (let count = 1; count <= 7; count++) {
      const items = radialLayout(count, edge, screen);
      for (const dx of offsets) {
        for (const dy of offsets) {
          const area = visibleArea(screen, dx, dy);
          for (const size of [
            { width: 45, height: 24 },
            { width: 90, height: 24 },
            { width: 130, height: 24 },
            { width: 140, height: 40 },
          ]) {
            items.forEach((item, index) => {
              const box = labelPosition(items, index, size, area);
              const where = `${edge} x${count} #${index} dx=${dx} dy=${dy} ${size.width}x${size.height}`;
              assert.ok(distanceToBox(item, box, size) >= ITEM_RADIUS, `covers: ${where}`);
              assert.ok(box.x >= area.left && box.x + size.width <= area.right + 0.001, where);
              assert.ok(box.y >= area.top && box.y + size.height <= area.bottom + 0.001, where);
              checked++;
            });
          }
        }
      }
    }
  }
  assert.ok(checked > 10_000);
});

test("the middle item stays clear when there is no room beyond it", () => {
  // The case that was reported: pulled out of the left edge, a long label.
  const items = radialLayout(5, "left", middleOf.left);
  const size = { width: 140, height: 24 };
  const box = labelPosition(items, 2, size, visibleArea(middleOf.left, 60, 0));
  for (const item of items) {
    assert.ok(distanceToBox(item, box, size) >= ITEM_RADIUS);
  }
});

test("away from corners every label stays right beside its own item", () => {
  const offsets = [-100, -60, 0, 60, 100];
  for (const edge of Object.keys(middleOf) as EdgeName[]) {
    for (let count = 1; count <= 7; count++) {
      const items = radialLayout(count, edge, middleOf[edge]);
      for (const dx of offsets) {
        for (const dy of offsets) {
          for (const size of [
            { width: 60, height: 24 },
            { width: 140, height: 24 },
          ]) {
            items.forEach((item, index) => {
              const area = visibleArea(middleOf[edge], dx, dy);
              const box = labelPosition(items, index, size, area);
              // Never so far off that it seems to name a neighbour.
              const gap = distanceToBox(item, box, size) - ITEM_RADIUS;
              assert.ok(gap <= 14, `${edge} x${count} #${index} dx=${dx} dy=${dy} ${size.width}: ${gap}`);
            });
          }
        }
      }
    }
  }
});

test("a label sits just beyond its item when there is room", () => {
  const items = radialLayout(5, "left", middleOf.left);
  const box = labelPosition(items, 2, { width: 60, height: 24 }, visibleArea(middleOf.left, 0, 0));
  assert.ok(box.x > items[2].x + ITEM_RADIUS);
  assert.ok(Math.abs(box.y + 12 - items[2].y) < 1);
});

test("a grid keeps clear of any button, its own items and the screen's end", () => {
  const screens: [EdgeName, Bounds][] = [
    ...(Object.keys(middleOf) as EdgeName[]).map((e): [EdgeName, Bounds] => [e, middleOf[e]]),
    ["left", { left: -24, top: -64, right: 1896, bottom: 968 }],
    ["left", { left: -24, top: -968, right: 1896, bottom: 64 }],
    ["top", { left: -64, top: -24, right: 1855, bottom: 1008 }],
    ["bottom", { left: -1855, top: -1008, right: 64, bottom: 24 }],
  ];
  for (const [edge, screen] of screens) {
    for (const radius of [18, 24, 36]) {
      for (let count = 1; count <= 9; count++) {
        const items = gridLayout(count, edge, screen, radius);
        const where = `${edge} x${count} r${radius}`;
        assert.equal(items.length, count);
        const panel = gridPanel(items);
        assert.ok(distanceToBox({ x: 0, y: 0 }, panel, panel) >= radius + 8, `button: ${where}`);
        assert.ok(panel.x >= screen.left && panel.y >= screen.top, where);
        assert.ok(panel.x + panel.width <= screen.right, where);
        assert.ok(panel.y + panel.height <= screen.bottom, where);
        // It fits the overlay window around the button.
        for (const corner of [panel.x, panel.y, panel.x + panel.width, panel.y + panel.height]) {
          assert.ok(Math.abs(corner) <= 270, `window: ${where} ${corner}`);
        }
        items.forEach((a, i) =>
          items.slice(i + 1).forEach((b) => {
            assert.ok(Math.hypot(a.x - b.x, a.y - b.y) >= 2 * ITEM_RADIUS + 8 - 0.001, where);
          }),
        );
      }
    }
  }
});

test("a grid's label never covers an item", () => {
  for (const edge of Object.keys(middleOf) as EdgeName[]) {
    for (let count = 1; count <= 7; count++) {
      const items = gridLayout(count, edge, middleOf[edge]);
      const size = { width: 140, height: 24 };
      const own = gridLabel(items, size, visibleArea(middleOf[edge], 0, 0));
      for (const item of items) {
        assert.ok(distanceToBox(item, own, size) >= ITEM_RADIUS, `${edge} x${count}`);
      }
    }
  }
});

test("arrows move through a grid by rows and columns", () => {
  // Seven items in three columns: 0 1 2 / 3 4 5 / 6.
  assert.equal(gridStep(-1, "ArrowDown", 7), 0);
  assert.equal(gridStep(-1, "ArrowUp", 7), 6);
  assert.equal(gridStep(2, "ArrowRight", 7), 3);
  assert.equal(gridStep(0, "ArrowLeft", 7), 6);
  assert.equal(gridStep(1, "ArrowDown", 7), 4);
  assert.equal(gridStep(4, "ArrowDown", 7), 1);
  assert.equal(gridStep(6, "ArrowDown", 7), 0);
  assert.equal(gridStep(0, "ArrowUp", 7), 6);
  assert.equal(gridStep(2, "ArrowUp", 7), 5);
  assert.equal(gridStep(4, "ArrowUp", 7), 1);
});
