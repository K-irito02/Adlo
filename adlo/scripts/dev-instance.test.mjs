import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { devExecutables, findLockedDevExecutables } from "./dev-instance.mjs";

test("devExecutables points at the Rune shell and adl-server debug images", () => {
  const root = path.resolve("E:/tmp/adl-instance-example");
  const suffix = process.platform === "win32" ? ".exe" : "";
  assert.deepEqual(devExecutables(root), {
    app: path.join(root, "target", "debug", `adlo-rune${suffix}`),
    server: path.join(root, "target", "debug", `adl-server${suffix}`),
  });
});

test("findLockedDevExecutables reports only the locked dev image", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-instance-locked-"));
  const { app, server } = devExecutables(root);
  const originalOpenSync = fs.openSync;
  try {
    fs.mkdirSync(path.dirname(app), { recursive: true });
    fs.writeFileSync(app, "x");
    fs.writeFileSync(server, "x");
    fs.openSync = (file, ...args) => {
      if (path.resolve(String(file)) === path.resolve(app)) {
        const error = new Error("resource busy or locked");
        error.code = "EBUSY";
        throw error;
      }
      return originalOpenSync(file, ...args);
    };
    assert.deepEqual(findLockedDevExecutables(root), [app]);
  } finally {
    fs.openSync = originalOpenSync;
    fs.rmSync(root, { recursive: true, force: true });
  }
});
