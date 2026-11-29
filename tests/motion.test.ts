import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { BUMP_HEIGHT, DURATION, KICK, SPRING } from "../src/liquid/motion.ts";
import { Spring } from "../src/liquid/spring.ts";

/** The spec's limit, "about 200ms", with one frame of leeway. */
const LIMIT_MS = 200;
const FRAME_MS = 1000 / 60;
/** What was agreed may run longer, and for how long. */
const EXCEPTIONS: Partial<Record<keyof typeof DURATION, number>> = { absorb: 460 };

/**
 * When a spring was last seen moving: stepped as the director steps it, until it
 * stays within `unseen` of where it ends up.
 */
function movesFor(spring: Spring, unseen: number): number {
  let last = 0;
  for (let time = FRAME_MS; time < 3000; time += FRAME_MS) {
    for (let i = 0; i < 4; i++) spring.step(FRAME_MS / 4000);
    if (Math.abs(spring.value - spring.target) > unseen) last = time;
  }
  return last;
}

test("no fixed-length animation runs longer than agreed", () => {
  for (const [name, length] of Object.entries(DURATION)) {
    const allowed = EXCEPTIONS[name as keyof typeof DURATION] ?? LIMIT_MS;
    assert.ok(length <= allowed, `${name} takes ${length}ms`);
  }
  assert.ok(DURATION.retractSlide < DURATION.retract);
});

test("the springs are still within the limit", () => {
  const bump = new Spring(0, SPRING.bump.stiffness, SPRING.bump.damping);
  bump.target = BUMP_HEIGHT;
  // Under half a pixel of height cannot be seen.
  const grows = movesFor(bump, 0.5);
  assert.ok(grows <= LIMIT_MS + 1, `the bump moves for ${grows}ms`);
  for (const [name, kick] of Object.entries(KICK)) {
    const wobble = new Spring(0, SPRING.wobble.stiffness, SPRING.wobble.damping);
    wobble.kick(kick);
    // 1% of the button's size is about half a pixel.
    const wobbles = movesFor(wobble, 0.01);
    assert.ok(wobbles <= LIMIT_MS + 1, `the ${name} wobble lasts ${wobbles}ms`);
  }
});

test("the stylesheet's animations are within the limit, delays included", () => {
  const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
  const times = (pattern: RegExp) => [...css.matchAll(pattern)].map((found) => Number(found[1]));
  const lengths = times(/(?:animation|transition):[^;]*?(\d+)ms/g);
  const delays = times(/animation-delay:\s*(\d+)ms/g);
  assert.ok(lengths.length > 0 && delays.length > 0);
  const worst = Math.max(...lengths) + Math.max(...delays);
  assert.ok(worst <= LIMIT_MS, `an animation ends after ${worst}ms`);
});
