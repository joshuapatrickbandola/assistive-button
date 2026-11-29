import assert from "node:assert/strict";
import { test } from "node:test";
import { describeError } from "../src/problem-text.ts";

test("errors and plain text are described on one line", () => {
  assert.equal(describeError(new Error("the device\r\n  is gone ")), "the device is gone");
  assert.equal(describeError("Windows denied access to it."), "Windows denied access to it.");
});

test("something thrown without a reason still says something", () => {
  for (const nothing of [undefined, null, "", "  \n", new Error("")]) {
    assert.equal(describeError(nothing), "no reason was given");
  }
});

test("a very long reason is cut short", () => {
  const long = describeError("x".repeat(5000));
  assert.equal(long.length, 300);
  assert.ok(long.endsWith("…"));
});
