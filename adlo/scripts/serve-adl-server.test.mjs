import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs, pidfilePath, stopServer } from "./serve-adl-server.mjs";

test("parseArgs accepts --stop with an explicit data dir", () => {
  const options = parseArgs(["--stop", "--data-dir", "C:/tmp/adl"]);
  assert.equal(options.stop, true);
  assert.equal(options.dataDir, "C:/tmp/adl");
});

test("parseArgs keeps the existing defaults", () => {
  const options = parseArgs(["--port", "0", "--no-build"]);
  assert.equal(options.stop, false);
  assert.equal(options.port, 0);
  assert.equal(options.noBuild, true);
  assert.equal(options.keep, false);
});

test("parseArgs rejects unknown arguments", () => {
  assert.throws(() => parseArgs(["--stopx"]), /unknown argument/);
});

test("stopServer refuses to act without a pidfile", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "adl-serve-stop-"));
  assert.equal(stopServer(dir), 1);
  assert.equal(fs.existsSync(pidfilePath(dir)), false);
  fs.rmSync(dir, { recursive: true, force: true });
});

test("stopServer clears a stale pidfile when the pid is gone", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "adl-serve-stale-"));
  // 999999 不可能存活：Windows 的 PID 是 4 的倍数，POSIX 上限也远低于该值。
  fs.writeFileSync(pidfilePath(dir), "999999");
  assert.equal(stopServer(dir), 0);
  assert.equal(fs.existsSync(pidfilePath(dir)), false);
  fs.rmSync(dir, { recursive: true, force: true });
});
