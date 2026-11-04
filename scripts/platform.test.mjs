import { strict as assert } from "node:assert";
import { test } from "node:test";
import { currentPlatform, platforms } from "./platform.mjs";

test("native artifacts use the host contract's three platform names", () => {
  assert.equal(currentPlatform("darwin", "arm64"), "darwin-aarch64");
  assert.equal(currentPlatform("darwin", "x64"), "darwin-x86_64");
  assert.equal(currentPlatform("linux", "x64"), "linux-x86_64");
  assert.throws(() => currentPlatform("win32", "x64"), /Unsupported/);
  assert.equal(Object.keys(platforms).length, 3);
});
