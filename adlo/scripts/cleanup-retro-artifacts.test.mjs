import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { cleanupRetroArtifacts } from "./cleanup-retro-artifacts.mjs";

function touchOld(file, daysAgo, now) {
  const at = new Date(now.getTime() - daysAgo * 24 * 60 * 60 * 1000);
  utimesSync(file, at, at);
}

test("cleans repo logs, test artifacts and playwright dirs while keeping the latest server log", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-cleanup-retro-"));
  const now = new Date("2026-12-24T12:00:00.000Z");
  try {
    mkdirSync(join(root, ".adl-logs"), { recursive: true });
    mkdirSync(join(root, "adlo", ".adl-logs"), { recursive: true });
    mkdirSync(join(root, "test-artifacts", "nested"), { recursive: true });
    mkdirSync(join(root, ".playwright-cli"), { recursive: true });
    mkdirSync(join(root, "adlo", "frontend", ".playwright-cli"), { recursive: true });
    writeFileSync(join(root, ".adl-logs", "debug-logs-browser.txt"), "debug");
    writeFileSync(join(root, ".adl-logs", "terminal-logs-old.txt"), "old");
    touchOld(join(root, ".adl-logs", "terminal-logs-old.txt"), 9, now);
    writeFileSync(join(root, ".adl-logs", "terminal-logs-new.txt"), "new");

    const latestServer = join(root, "adlo", ".adl-logs", "adl-server-logs-2026-12-24_100000.txt");
    const olderServer = join(root, "adlo", ".adl-logs", "adl-server-logs-2026-12-23_100000.txt");
    writeFileSync(latestServer, "latest");
    writeFileSync(olderServer, "older");
    touchOld(latestServer, 1, now);
    touchOld(olderServer, 2, now);
    writeFileSync(join(root, "adlo", ".adl-logs", "debug-logs.txt"), "debug");
    writeFileSync(join(root, "adlo", ".adl-logs", "terminal-logs-old.txt"), "old");
    touchOld(join(root, "adlo", ".adl-logs", "terminal-logs-old.txt"), 8, now);

    writeFileSync(join(root, "test-artifacts", "old.log"), "old");
    touchOld(join(root, "test-artifacts", "old.log"), 4, now);
    writeFileSync(join(root, "test-artifacts", "nested", "recent.log"), "recent");
    writeFileSync(join(root, ".playwright-cli", "state.json"), "{}");
    writeFileSync(join(root, "adlo", "frontend", ".playwright-cli", "shot.png"), "x");

    const dry = cleanupRetroArtifacts({ repoRoot: root, apply: false, now });
    assert.equal(dry.removed, 0);
    assert.equal(existsSync(latestServer), true);
    assert.ok(dry.actions.length >= 8);

    const applied = cleanupRetroArtifacts({ repoRoot: root, apply: true, now });
    assert.equal(applied.errors.length, 0);
    assert.equal(applied.keptServerLog, "adlo/.adl-logs/adl-server-logs-2026-12-24_100000.txt");
    assert.equal(existsSync(latestServer), true);
    assert.equal(existsSync(olderServer), false);
    assert.equal(existsSync(join(root, "adlo", ".adl-logs", "debug-logs.txt")), false);
    assert.equal(existsSync(join(root, "adlo", ".adl-logs", "terminal-logs-old.txt")), false);
    assert.equal(existsSync(join(root, ".adl-logs", "debug-logs-browser.txt")), false);
    assert.equal(existsSync(join(root, ".adl-logs", "terminal-logs-old.txt")), false);
    assert.equal(existsSync(join(root, ".adl-logs", "terminal-logs-new.txt")), true);
    assert.equal(existsSync(join(root, "test-artifacts", "old.log")), false);
    assert.equal(existsSync(join(root, "test-artifacts", "nested", "recent.log")), true);
    assert.equal(existsSync(join(root, ".playwright-cli")), false);
    assert.equal(existsSync(join(root, "adlo", "frontend", ".playwright-cli")), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("temp cleanup only removes entries matching explicit prefixes", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-cleanup-repo-"));
  const temp = mkdtempSync(join(tmpdir(), "adl-cleanup-temp-"));
  try {
    mkdirSync(join(temp, "p6-probe-dir"));
    writeFileSync(join(temp, "p6-probe-dir", "x.txt"), "x");
    writeFileSync(join(temp, "p6-probe.log"), "x");
    writeFileSync(join(temp, "keep-me.txt"), "keep");
    const result = cleanupRetroArtifacts({
      repoRoot: root,
      apply: true,
      tempDir: temp,
      tempPrefixes: ["p6-"],
    });
    assert.equal(result.actions.length, 2);
    assert.equal(existsSync(join(temp, "p6-probe-dir")), false);
    assert.equal(existsSync(join(temp, "p6-probe.log")), false);
    assert.equal(existsSync(join(temp, "keep-me.txt")), true);
  } finally {
    rmSync(root, { recursive: true, force: true });
    rmSync(temp, { recursive: true, force: true });
  }
});
