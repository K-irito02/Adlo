import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  classifyActiveClaims,
  delegatedCommitHint,
  isCodePath,
  parseArgs,
  remainingActiveHint,
} from "./worktree-session.mjs";

const scriptsDir = path.dirname(fileURLToPath(import.meta.url));
const SESSION_MODULES = ["worktree-session.mjs", "worktree-registry.mjs"];

function makeSessionWorktree() {
  const base = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), "adl-session-test-")));
  const pool = path.join(base, "pool-worktrees");
  const worktree = path.join(pool, "slot-1");
  const scripts = path.join(worktree, "adlo", "scripts");
  fs.mkdirSync(scripts, { recursive: true });
  for (const name of SESSION_MODULES) {
    fs.copyFileSync(path.join(scriptsDir, name), path.join(scripts, name));
  }
  const sessions = path.join(pool, ".sessions");
  fs.mkdirSync(sessions, { recursive: true });
  const init = spawnSync("git", ["-C", worktree, "init", "-q"], { encoding: "utf8" });
  assert.equal(init.status, 0, init.stderr);
  const branch = spawnSync(
    "git",
    ["-C", worktree, "symbolic-ref", "HEAD", "refs/heads/slot-test"],
    {
      encoding: "utf8",
    },
  );
  assert.equal(branch.status, 0, branch.stderr);
  return { base, worktree, sessions, script: path.join(scripts, "worktree-session.mjs") };
}

function writeSessionClaim(fixture, { session = "old", ageMs = 0 } = {}) {
  const file = path.join(fixture.sessions, `${session}.json`);
  fs.writeFileSync(
    file,
    JSON.stringify({
      session,
      status: "active",
      worktree: fixture.worktree,
      branch: "slot-test",
      owner: "other-owner",
    }),
    "utf8",
  );
  if (ageMs > 0) {
    const touched = new Date(Date.now() - ageMs);
    fs.utimesSync(file, touched, touched);
  }
}

function runSessionCommand(fixture, args, env = {}) {
  return spawnSync(process.execPath, [fixture.script, ...args], {
    cwd: fixture.worktree,
    encoding: "utf8",
    env: { ...process.env, OPENCODE_SESSION_ID: "", ...env },
  });
}

test("code commits require a worktree session; docs/rules do not", () => {
  for (const file of [
    "adlo/frontend/src/app/App.tsx",
    "adlo/crates/server/src/main.rs",
    "adlo/scripts/worktree-session.mjs",
    "adlo/package.json",
    "adlo/frontend/package.json",
    "adlo/Cargo.toml",
    "adlo/pnpm-lock.yaml",
    ".husky/pre-commit",
  ]) {
    assert.equal(isCodePath(file), true, file);
  }
  for (const file of [
    "docs/architecture/reviews/README.md",
    "adlo/docs/architecture/x.md",
    ".agents/rules/commands.md",
    "README.md",
    "adlo/frontend/src/styles/vendor/x.css.md",
  ]) {
    assert.equal(isCodePath(file), false, file);
  }
});

test("classifyActiveClaims separates own and foreign active entries", () => {
  const active = [
    { name: "old", record: { session: "old", owner: "other" } },
    { name: "mine", record: { session: "mine", owner: "self" } },
  ];
  const split = classifyActiveClaims(active, "self");
  assert.deepEqual(
    split.self.map((entry) => entry.name),
    ["mine"],
  );
  assert.deepEqual(
    split.foreign.map((entry) => entry.name),
    ["old"],
  );
  assert.deepEqual(classifyActiveClaims(active, ""), { self: [], foreign: [] });
});

test("delegatedCommitHint prints commit-only owner env for subagent retries", () => {
  assert.equal(delegatedCommitHint([]), null);
  assert.match(
    delegatedCommitHint([{ name: "mine", record: { owner: "ses_parent" } }]),
    /OPENCODE_SESSION_ID=ses_parent \(commit-only env\)/,
  );
});

test("remainingActiveHint tells how to retire leftover active claims", () => {
  assert.deepEqual(remainingActiveHint([]), []);
  const hint = remainingActiveHint([{ name: "old", record: { session: "old" } }]);
  assert.match(hint[0], /other active claim\(s\) remain: old/);
  assert.match(hint[1], /worktree:session -- close <old-session> --status done/);
  assert.match(hint[2], /worktree:sessions -- --stale-only/);
});

test("claim ignores stale claims as blockers", () => {
  const fixture = makeSessionWorktree();
  try {
    writeSessionClaim(fixture, { session: "old", ageMs: 25 * 60 * 60 * 1000 });
    const result = runSessionCommand(fixture, ["claim", "new"]);
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /ignoring stale claim\(s\) for conflict check: old/);
    assert.match(result.stdout, /claimed new on slot-test/);
    assert.equal(fs.existsSync(path.join(fixture.sessions, "new.json")), true);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("check ignores stale claims and prints the reap hint", () => {
  const fixture = makeSessionWorktree();
  try {
    writeSessionClaim(fixture, { session: "old", ageMs: 25 * 60 * 60 * 1000 });
    const result = runSessionCommand(fixture, ["check"], { OPENCODE_SESSION_ID: "self-owner" });
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /NOTE: ignoring stale active claim: old/);
    assert.match(result.stdout, /worktree:sessions -- --reap/);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("fresh foreign claims still block claim and check", () => {
  const fixture = makeSessionWorktree();
  try {
    writeSessionClaim(fixture, { session: "old", ageMs: 0 });
    const claim = runSessionCommand(fixture, ["claim", "new"]);
    assert.equal(claim.status, 1);
    assert.match(claim.stderr, /already claimed by old/);
    assert.equal(fs.existsSync(path.join(fixture.sessions, "new.json")), false);

    const check = runSessionCommand(fixture, ["check"], { OPENCODE_SESSION_ID: "self-owner" });
    assert.equal(check.status, 1);
    assert.match(check.stderr, /foreign active claim\(s\) on this worktree: old/);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("parseArgs accepts --keep-active for multi-commit sessions", () => {
  assert.equal(parseArgs(["claim", "x", "--keep-active"]).keepActive, true);
  assert.equal(parseArgs(["claim", "x"]).keepActive, false);
});

test("claim --keep-active survives post-commit auto-close until explicit close", () => {
  const fixture = makeSessionWorktree();
  try {
    const claim = runSessionCommand(fixture, ["claim", "multi", "--keep-active"], {
      OPENCODE_SESSION_ID: "self-owner",
    });
    assert.equal(claim.status, 0, claim.stderr);
    const auto = runSessionCommand(fixture, [
      "auto-close",
      "--note",
      "auto-closed after commit abc1234",
    ]);
    assert.equal(auto.status, 0, auto.stderr);
    assert.match(auto.stdout, /kept active session multi on slot-test/);
    let record = JSON.parse(fs.readFileSync(path.join(fixture.sessions, "multi.json"), "utf8"));
    assert.equal(record.status, "active");
    assert.equal(record.keepActive, true);

    const closed = runSessionCommand(fixture, ["close", "multi", "--status", "done"]);
    assert.equal(closed.status, 0, closed.stderr);
    record = JSON.parse(fs.readFileSync(path.join(fixture.sessions, "multi.json"), "utf8"));
    assert.equal(record.status, "done");
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("help commands and --help request usage output", () => {
  for (const argv of [["--help"], ["-h"], ["help"]]) {
    const parsed = parseArgs(argv);
    assert.equal(parsed.help, true, argv.join(" "));
    assert.equal(parsed.command, "help", argv.join(" "));
  }
  assert.equal(parseArgs(["claim", "x", "--help"]).help, true);
});

test("auto-close closes the current worktree branch's active session and records closure", () => {
  const fixture = makeSessionWorktree();
  try {
    writeSessionClaim(fixture, { session: "old" });
    const result = runSessionCommand(fixture, [
      "auto-close",
      "--status",
      "done",
      "--note",
      "auto-closed after commit abc1234",
    ]);
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /auto-closed old as done on slot-test/);
    const record = JSON.parse(fs.readFileSync(path.join(fixture.sessions, "old.json"), "utf8"));
    assert.equal(record.status, "done");
    assert.equal(record.closure, "auto-closed after commit abc1234");
    assert.ok(record.endedAt);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("auto-close merged status stores merge metadata", () => {
  const fixture = makeSessionWorktree();
  try {
    writeSessionClaim(fixture, { session: "old" });
    const result = runSessionCommand(fixture, [
      "auto-close",
      "--status",
      "merged",
      "--merge-commit",
      "abc1234",
    ]);
    assert.equal(result.status, 0, result.stderr);
    const record = JSON.parse(fs.readFileSync(path.join(fixture.sessions, "old.json"), "utf8"));
    assert.equal(record.status, "merged");
    assert.equal(record.mergedInto, "main");
    assert.equal(record.mergeCommit, "abc1234");
    assert.ok(record.mergedAt);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});

test("check mentions the recently auto-closed session so the next commit can reclaim", () => {
  const fixture = makeSessionWorktree();
  try {
    writeSessionClaim(fixture, { session: "old" });
    const closed = runSessionCommand(fixture, [
      "auto-close",
      "--note",
      "auto-closed after commit abc1234",
    ]);
    assert.equal(closed.status, 0, closed.stderr);
    fs.mkdirSync(path.join(fixture.worktree, "adlo", "src-tauri"), { recursive: true });
    fs.writeFileSync(path.join(fixture.worktree, "adlo", "src-tauri", "app.rs"), "fn main() {}\n");
    const add = spawnSync("git", ["add", "adlo/src-tauri/app.rs"], {
      cwd: fixture.worktree,
      encoding: "utf8",
    });
    assert.equal(add.status, 0, add.stderr);

    const result = runSessionCommand(fixture, ["check"], { OPENCODE_SESSION_ID: "self-owner" });
    assert.equal(result.status, 1);
    assert.match(result.stderr, /no active session for this worktree/);
    assert.match(result.stderr, /last session old auto-closed after commit abc1234/);
    assert.match(result.stderr, /worktree:session -- claim old/);
  } finally {
    fs.rmSync(fixture.base, { recursive: true, force: true });
  }
});
