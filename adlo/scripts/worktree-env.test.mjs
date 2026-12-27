import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const scriptsDir = path.dirname(fileURLToPath(import.meta.url));

function copyScriptModules(sourceDir, targetDir) {
  fs.mkdirSync(targetDir, { recursive: true });
  for (const entry of fs.readdirSync(sourceDir, { withFileTypes: true })) {
    const from = path.join(sourceDir, entry.name);
    const to = path.join(targetDir, entry.name);
    if (entry.isDirectory()) {
      copyScriptModules(from, to);
    } else if (/\.(?:mjs|js)$/.test(entry.name)) {
      fs.copyFileSync(from, to);
    }
  }
}

function makeEnvWorktree() {
  const base = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), "adl-env-test-")));
  const pool = path.join(base, "pool-worktrees");
  const worktree = path.join(pool, "slot-1");
  const scripts = path.join(worktree, "adlo", "scripts");
  copyScriptModules(scriptsDir, scripts);
  const sessions = path.join(pool, ".sessions");
  fs.mkdirSync(sessions, { recursive: true });
  const init = spawnSync("git", ["-C", worktree, "init", "-q"], { encoding: "utf8" });
  assert.equal(init.status, 0, init.stderr);
  const branch = spawnSync("git", ["-C", worktree, "symbolic-ref", "HEAD", "refs/heads/slot-1"], {
    encoding: "utf8",
  });
  assert.equal(branch.status, 0, branch.stderr);
  return { base, worktree, sessions, script: path.join(scripts, "worktree-env.mjs") };
}

function writeEnvClaim(fixture, filename, record, ageMs = 0) {
  const file = path.join(fixture.sessions, filename);
  fs.writeFileSync(
    file,
    JSON.stringify({ status: "active", worktree: fixture.worktree, branch: "slot-1", ...record }),
    "utf8",
  );
  if (ageMs > 0) {
    const touched = new Date(Date.now() - ageMs);
    fs.utimesSync(file, touched, touched);
  }
}

function runEnv(fixture, sessionId, env = {}) {
  return spawnSync(process.execPath, [fixture.script], {
    cwd: fixture.worktree,
    encoding: "utf8",
    env: { ...process.env, OPENCODE_SESSION_ID: sessionId, ...env },
  });
}

function writeFakeCodeGraph(fixture, status) {
  const bin = path.join(fixture.base, "fake-bin");
  fs.mkdirSync(bin, { recursive: true });
  const payload = JSON.stringify(status);
  const helper = path.join(bin, "fake-codegraph.mjs");
  fs.writeFileSync(helper, `process.stdout.write(${JSON.stringify(payload)});\n`, "utf8");
  if (process.platform === "win32") {
    fs.writeFileSync(path.join(bin, "codegraph.cmd"), `@node "${helper}" %*\r\n`, "utf8");
  } else {
    const shim = path.join(bin, "codegraph");
    fs.writeFileSync(shim, `#!/bin/sh\nexec node "${helper}" "$@"\n`, "utf8");
    fs.chmodSync(shim, 0o755);
  }
  return `${bin}${path.delimiter}${process.env.PATH ?? ""}`;
}

test("worktree:env ignores stale claims, prefers the own registry and exits 0", () => {
  const fixture = makeEnvWorktree();
  try {
    writeEnvClaim(
      fixture,
      "a-foreign.json",
      { session: "foreign", owner: "other-owner" },
      25 * 60 * 60 * 1000,
    );
    writeEnvClaim(fixture, "z-mine.json", { session: "mine", owner: "self-owner" });
    const result = runEnv(fixture, "self-owner");
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /registry : z-mine\.json/);
    assert.doesNotMatch(result.stdout, /registry : a-foreign\.json/);
    assert.match(result.stderr, /NOTE: ignoring stale active claim\(s\) \(not blocking\)/);
    assert.match(result.stderr, /foreign \(active, 1d stale\)/);
    assert.match(result.stderr, /worktree:sessions -- --reap/);
    assert.doesNotMatch(result.stderr, /another active session claims this worktree/);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("worktree:env blocks fresh foreign claims and exits 2", () => {
  const fixture = makeEnvWorktree();
  try {
    writeEnvClaim(fixture, "old.json", { session: "old", owner: "other-owner" });
    const result = runEnv(fixture, "self-owner");
    assert.equal(result.status, 2, result.stdout);
    assert.match(result.stderr, /another active session claims this worktree: old/);
    assert.doesNotMatch(result.stderr, /ignoring stale active claim/);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("activeClaimMessages gives actionable reuse and close commands", async () => {
  const { activeClaimMessages } = await import("./worktree-registry.mjs");
  const messages = activeClaimMessages(
    [
      { name: "old", record: { session: "old" }, ageMs: 1000, stale: false },
      { name: "stale", record: { session: "stale" }, ageMs: 25 * 60 * 60 * 1000, stale: true },
    ],
    { allowShared: false },
  );
  const text = messages.join("\n");
  assert.match(text, /another active session claims this worktree: old/);
  assert.doesNotMatch(text, /stale/);
  assert.match(text, /worktree:session -- claim <session-name> --force/);
  assert.match(text, /--allow-shared/);
  assert.match(text, /worktree:session -- close <old-session> --status done/);
});

test("worktree:env points a missing slot registry at the claim command and directory", () => {
  const source = fs.readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.match(source, /isPoolWorktree && registry === "missing"/);
  assert.match(source, /worktree:session -- claim/);
  assert.match(source, /worktree:session -- --help/);
  assert.match(source, /sessionsDirFor\(toplevel\)/);
});

test("worktree:env reports stale CodeGraph index and actionable sync command", () => {
  const fixture = makeEnvWorktree();
  try {
    fs.mkdirSync(path.join(fixture.worktree, "adlo", ".codegraph"), { recursive: true });
    const pathEnv = writeFakeCodeGraph(fixture, {
      initialized: true,
      pendingChanges: { added: 2, modified: 1, removed: 0 },
      rebuildInProgress: false,
      worktreeMismatch: null,
      index: { state: "complete" },
    });
    const result = runEnv(fixture, "self-owner", { PATH: pathEnv });
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /hooks\s+: (?:ok|missing) \/ graph : stale/);
    assert.match(result.stdout, /graph index stale \(3 pending change\(s\)\)/);
    assert.match(result.stdout, /codegraph:sync/);
    assert.match(result.stdout, /setup:worktree/);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("worktree:env reports ok when CodeGraph index has no pending changes", () => {
  const fixture = makeEnvWorktree();
  try {
    fs.mkdirSync(path.join(fixture.worktree, "adlo", ".codegraph"), { recursive: true });
    const pathEnv = writeFakeCodeGraph(fixture, {
      initialized: true,
      pendingChanges: { added: 0, modified: 0, removed: 0 },
      rebuildInProgress: false,
      worktreeMismatch: null,
      index: { state: "complete" },
    });
    const result = runEnv(fixture, "self-owner", { PATH: pathEnv });
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /hooks\s+: (?:ok|missing) \/ graph : ok/);
    assert.doesNotMatch(result.stdout, /graph index stale/);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("worktree:env does not launch the local alignment scanner", () => {
  const source = fs.readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.doesNotMatch(source, /local alignment pending\/conflict/);
  assert.match(source, /return table\.join\(/);
  assert.doesNotMatch(source, /spawnSync\(process\.execPath/);
});

test("worktree:env --all surfaces cross-worktree skill drift and fix command", () => {
  const source = fs.readFileSync(new URL("./worktree-env.mjs", import.meta.url), "utf8");
  assert.match(source, /planWorktreeSkills\(worktrees\)/);
  assert.match(source, /skills:worktrees:sync/);
  assert.match(source, /"skills"\.padEnd/);
});
