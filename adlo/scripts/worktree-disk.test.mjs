import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import {
  cleanLogPath,
  cleanWorktree,
  describeWorktree,
  directorySize,
  formatBytes,
  migrateLegacyState,
  parseArgs,
  readLastCleanEvent,
  recordCleanEvent,
  removePath,
  selectWorktrees,
  usageText,
} from "./worktree-disk.mjs";
import { INSTANCE_STATE_DIRNAME } from "./instance-id.mjs";
import { devExecutables } from "./dev-instance.mjs";

test("formatBytes picks a readable unit", () => {
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(1536), "1.5 KB");
  assert.equal(formatBytes(1.25 * 1024 ** 3), "1.3 GB");
});

test("parseArgs defaults to a read-only report over all worktrees", () => {
  assert.deepEqual(parseArgs([]), {
    current: false,
    only: [],
    clean: false,
    dryRun: false,
    includeNodeModules: false,
    includeInstanceState: false,
    force: false,
    help: false,
  });
  assert.equal(parseArgs(["--clean", "--include-node-modules"]).includeNodeModules, true);
  // Legacy alias keeps its old meaning: dependencies stay.
  assert.equal(parseArgs(["--clean", "--keep-node-modules"]).includeNodeModules, false);
  assert.throws(() => parseArgs(["--nope"]), /unknown option/);
});

test("parseArgs collects --only selectors and rejects the --current mix", () => {
  assert.deepEqual(parseArgs(["--only", "main,slot-1"]).only, ["main", "slot-1"]);
  assert.deepEqual(parseArgs(["--only", "main", "--only", "slot-2"]).only, ["main", "slot-2"]);
  assert.deepEqual(parseArgs(["--only", "main, main"]).only, ["main"]);
  // pnpm 会把 `a,b,c` 转发成单个含空格的参数；空格分隔必须等价于逗号分隔。
  assert.deepEqual(parseArgs(["--only", "main slot-1 slot-2"]).only, ["main", "slot-1", "slot-2"]);
  assert.deepEqual(parseArgs(["--only", " main,\tslot-1\nslot-2 "]).only, [
    "main",
    "slot-1",
    "slot-2",
  ]);
  assert.throws(() => parseArgs(["--only"]), /--only needs a value/);
  assert.throws(() => parseArgs(["--only", "--clean"]), /--only needs a value/);
  assert.throws(() => parseArgs(["--only", "main", "--current"]), /exclusive/);
});

test("selectWorktrees picks by branch, directory name, or path", () => {
  const trees = [
    { path: "E:/ws", branch: "main" },
    { path: "E:/ws-worktrees/slot-1", branch: "slot-1" },
    { path: "E:/ws-worktrees/slot-2", branch: "slot-2" },
  ];
  assert.deepEqual(selectWorktrees(trees, []), trees);
  assert.deepEqual(
    selectWorktrees(trees, ["main", "slot-1"]).map((tree) => tree.branch),
    ["main", "slot-1"],
  );
  assert.deepEqual(
    selectWorktrees(trees, ["slot-2"]).map((tree) => tree.branch),
    ["slot-2"],
  );
  assert.deepEqual(
    selectWorktrees(trees, ["E:/ws-worktrees/slot-2"]).map((tree) => tree.branch),
    ["slot-2"],
  );
  assert.deepEqual(
    selectWorktrees(trees, ["slot-2", "main"]).map((tree) => tree.branch),
    ["main", "slot-2"],
  );
  assert.throws(
    () => selectWorktrees(trees, ["nope"]),
    /unknown worktree selector: nope \(available: main, slot-1, slot-2\)/,
  );
});

test("directorySize sums nested files without following symlinks", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-disk-"));
  try {
    fs.mkdirSync(path.join(root, "nested"), { recursive: true });
    fs.writeFileSync(path.join(root, "a.txt"), "abc");
    fs.writeFileSync(path.join(root, "nested", "b.txt"), "de");
    assert.deepEqual(directorySize(root), { bytes: 5, files: 2 });
    assert.deepEqual(directorySize(path.join(root, "missing")), { bytes: 0, files: 0 });
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("removePath removes a tree and reports whether it existed", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-rm-"));
  const victim = path.join(root, "target");
  fs.mkdirSync(victim);
  fs.writeFileSync(path.join(victim, "x"), "x");
  assert.equal(removePath(victim), true);
  assert.equal(fs.existsSync(victim), false);
  assert.equal(removePath(victim), false);
  fs.rmSync(root, { recursive: true, force: true });
});

test("clean events append in order and the latest one reads back", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-cleanlog-"));
  try {
    assert.equal(readLastCleanEvent(root), null);
    recordCleanEvent(root, { at: "2026-11-25T00:00:00.000Z", tree: "main", plannedBytes: 10 });
    recordCleanEvent(root, { at: "2026-11-25T01:00:00.000Z", tree: "slot-1", plannedBytes: 20 });
    const log = cleanLogPath(path.join(root, "adlo"));
    assert.equal(fs.readFileSync(log, "utf8").trim().split("\n").length, 2);
    assert.equal(readLastCleanEvent(root).tree, "slot-1");
    assert.equal(readLastCleanEvent(root).plannedBytes, 20);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("clean log survives a corrupted last line", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-cleanlog-"));
  try {
    recordCleanEvent(root, { at: "2026-11-25T00:00:00.000Z", tree: "main" });
    fs.appendFileSync(cleanLogPath(path.join(root, "adlo")), "{not json\n", "utf8");
    assert.equal(readLastCleanEvent(root), null);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

/** Minimal fake worktree: `<root>/adlo/{target,.adl-instance,node_modules}`. */
function makeFakeWorktree() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-wt-"));
  const adlo = path.join(root, "adlo");
  fs.mkdirSync(path.join(adlo, "target", "debug"), { recursive: true });
  fs.writeFileSync(devExecutables(adlo).app, "x");
  fs.mkdirSync(path.join(adlo, INSTANCE_STATE_DIRNAME), { recursive: true });
  fs.writeFileSync(path.join(adlo, INSTANCE_STATE_DIRNAME, "locator.json"), "{}");
  fs.mkdirSync(path.join(adlo, "node_modules", "pkg"), { recursive: true });
  fs.writeFileSync(path.join(adlo, "node_modules", "pkg", "index.js"), "x");
  return { root, adlo };
}

test("cleanWorktree defaults to deleting target/ only", () => {
  const { root, adlo } = makeFakeWorktree();
  try {
    const targetBytes = directorySize(path.join(adlo, "target")).bytes;
    cleanWorktree(root, parseArgs(["--clean"]));
    assert.equal(fs.existsSync(path.join(adlo, "target")), false);
    assert.equal(fs.existsSync(path.join(adlo, "node_modules")), true);
    assert.equal(fs.existsSync(path.join(adlo, INSTANCE_STATE_DIRNAME)), true);
    const event = readLastCleanEvent(root);
    assert.equal(event.deleted.join(","), "target");
    assert.equal(event.plannedBytes, targetBytes);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("describeWorktree only measures node_modules and state when asked", () => {
  const { root } = makeFakeWorktree();
  try {
    const lazy = describeWorktree(root);
    assert.equal(lazy.target.bytes > 0, true);
    assert.equal(lazy.state.skipped, true);
    assert.equal(lazy.nodeModules.skipped, true);

    const measured = describeWorktree(root, {
      measureNodeModules: true,
      measureInstanceState: true,
    });
    assert.equal(measured.state.skipped, false);
    assert.deepEqual(measured.state.bytes, 2);
    assert.equal(measured.state.files, 1);
    assert.equal(measured.nodeModules.skipped, false);
    assert.equal(measured.nodeModules.bytes > 0, true);

    const unmeasured = describeWorktree(root, { measureTarget: false });
    assert.equal(unmeasured.target.bytes, 0);
    assert.equal(unmeasured.target.files, 0);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("cleanWorktree skips fresh foreign claims but ignores stale claims", () => {
  const pool = fs.mkdtempSync(path.join(os.tmpdir(), "adl-wtpool-"));
  const wtRoot = path.join(pool, "pool-worktrees");
  const root = path.join(wtRoot, "slot-1");
  const adlo = path.join(root, "adlo");
  const sessions = path.join(wtRoot, ".sessions");
  const previousOwner = process.env.OPENCODE_SESSION_ID;
  const logs = [];
  const originalLog = console.log;
  try {
    fs.mkdirSync(path.join(adlo, "target", "debug"), { recursive: true });
    fs.writeFileSync(devExecutables(adlo).app, "x");
    fs.mkdirSync(sessions, { recursive: true });
    const claim = path.join(sessions, "old.json");
    fs.writeFileSync(
      claim,
      JSON.stringify({ session: "old", status: "active", worktree: root, owner: "other-owner" }),
      "utf8",
    );
    process.env.OPENCODE_SESSION_ID = "self-owner";
    console.log = (...args) => logs.push(args.join(" "));

    const fresh = cleanWorktree(root, parseArgs(["--clean"]));
    assert.equal(fresh.skipped, true);
    assert.equal(fs.existsSync(path.join(adlo, "target")), true);
    assert.match(logs.join("\n"), /claimed by active session \(old\)/);

    logs.length = 0;
    const staleAt = new Date(Date.now() - 25 * 60 * 60 * 1000);
    fs.utimesSync(claim, staleAt, staleAt);
    const stale = cleanWorktree(root, parseArgs(["--clean"]));
    assert.equal(stale.skipped, false);
    assert.equal(fs.existsSync(path.join(adlo, "target")), false);
    assert.match(logs.join("\n"), /ignoring stale claim\(s\) \(old\)/);
  } finally {
    console.log = originalLog;
    if (previousOwner === undefined) {
      delete process.env.OPENCODE_SESSION_ID;
    } else {
      process.env.OPENCODE_SESSION_ID = previousOwner;
    }
    fs.rmSync(pool, { recursive: true, force: true });
  }
});

test("cleanWorktree skips when the adlo-rune dev image is locked", () => {
  const { root, adlo } = makeFakeWorktree();
  const locked = devExecutables(adlo).app;
  const originalOpenSync = fs.openSync;
  const logs = [];
  const originalLog = console.log;
  try {
    fs.openSync = (file, ...args) => {
      if (path.resolve(String(file)) === path.resolve(locked)) {
        const error = new Error("resource busy or locked");
        error.code = "EBUSY";
        throw error;
      }
      return originalOpenSync(file, ...args);
    };
    console.log = (...args) => logs.push(args.join(" "));
    const result = cleanWorktree(root, parseArgs(["--clean"]));
    assert.equal(result.skipped, true);
    assert.equal(fs.existsSync(path.join(adlo, "target")), true);
    assert.match(logs.join("\n"), /dev image locked/);
  } finally {
    fs.openSync = originalOpenSync;
    console.log = originalLog;
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("worktree:disk --help documents skips, stale claims and --force approval", () => {
  const help = usageText();
  assert.match(help, /--force/);
  assert.match(help, /user approval/i);
  assert.match(help, /locked dev image/i);
  assert.match(help, /stale claim/i);
  assert.match(help, /skipped/i);
  assert.match(help, /node_modules\/ and \.adl-instance\//);
  assert.match(help, /existing unmeasured directories show —/);
  assert.match(help, /missing\s+directories show 0 B/i);
  assert.match(help, /--dry-run.*names without scanning/i);
});

test("cleanWorktree includes node_modules and instance state only when asked", () => {
  const { root, adlo } = makeFakeWorktree();
  try {
    cleanWorktree(
      root,
      parseArgs(["--clean", "--include-node-modules", "--include-instance-state"]),
    );
    assert.equal(fs.existsSync(path.join(adlo, "target")), false);
    assert.equal(fs.existsSync(path.join(adlo, "node_modules")), false);
    // The clean-event log recreates a bare .adl-instance/ holding only the trace.
    assert.equal(fs.existsSync(path.join(adlo, INSTANCE_STATE_DIRNAME, "locator.json")), false);
    assert.equal(
      readLastCleanEvent(root).deleted.sort().join(","),
      ".adl-instance,node_modules,target",
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("cleanWorktree --dry-run deletes nothing and prints payload names without sizes", () => {
  const { root, adlo } = makeFakeWorktree();
  const logs = [];
  const scanned = [];
  const originalLog = console.log;
  const originalReaddir = fs.readdirSync;
  try {
    console.log = (...args) => logs.push(args.join(" "));
    fs.readdirSync = (...args) => {
      scanned.push(String(args[0]));
      return originalReaddir(...args);
    };
    cleanWorktree(root, parseArgs(["--clean", "--dry-run"]));
    fs.readdirSync = originalReaddir;
    assert.equal(directorySize(path.join(adlo, "target")).bytes > 0, true);
    assert.equal(readLastCleanEvent(root), null);
    const targetPrefix = path.join(adlo, "target");
    assert.equal(
      scanned.some((dir) => dir === targetPrefix || dir.startsWith(`${targetPrefix}${path.sep}`)),
      false,
      scanned.join("\n"),
    );
    const text = logs.join("\n");
    assert.match(text, /DRY-RUN .*would delete target/);
    assert.doesNotMatch(text, /\d+(?:\.\d+)?\s+(?:B|KB|MB|GB)\b/);
  } finally {
    fs.readdirSync = originalReaddir;
    console.log = originalLog;
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("migrateLegacyState moves target/adl-instance out before target/ is deleted", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-legacy-"));
  const adlo = path.join(root, "adlo");
  try {
    fs.mkdirSync(path.join(adlo, "target", "adl-instance"), { recursive: true });
    fs.writeFileSync(path.join(adlo, "target", "adl-instance", "locator.json"), "{}");
    assert.equal(migrateLegacyState(adlo, path.join(adlo, "target")), true);
    assert.equal(fs.existsSync(path.join(adlo, INSTANCE_STATE_DIRNAME, "locator.json")), true);
    // Second run has nothing to migrate.
    assert.equal(migrateLegacyState(adlo, path.join(adlo, "target")), false);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
