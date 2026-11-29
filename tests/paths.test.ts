import assert from "node:assert/strict";
import { test } from "node:test";
import { nameFromPath } from "../src/preferences/paths.ts";

test("a chosen path suggests a name", () => {
  const cases = [
    [String.raw`C:\Program Files\App\app.exe`, "app"],
    ["C:/Users/me/Desktop/Mail.LNK", "Mail"],
    ["C:\\Users\\me\\my.folder\\", "my.folder"],
    [String.raw`D:\notes.txt`, "notes.txt"],
    ["D:\\", "D:"],
    // Only the ending after a real dot is taken off.
    [String.raw`C:\Tools\myexe`, "myexe"],
    ["", ""],
  ];
  for (const [path, name] of cases) assert.equal(nameFromPath(path), name);
});
