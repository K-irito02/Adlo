import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import {
  activeClaimMessages,
  depsState,
  formatAge,
  formatForeignSession,
  parseWorktreePorcelain,
  readActiveSessions,
  staleTakeoverHint,
  summarizeSessions,
} from "./worktree-registry.mjs";

const PORCELAIN = [
  "worktree E:/wt/SourceWorkspace",
  "HEAD 1234567890abcdef",
  "branch refs/heads/main",
  "",
  "worktree E:/wt/SourceWorkspace-worktrees/slot-1",
  "HEAD abcdef1234567890",
  "branch refs/heads/slot-1",
  "",
  "worktree E:/wt/detached",
  "HEAD fedcba9876543210",
  "detached",
  "",
].join("\n");

test("parseWorktreePorcelain keeps path, branch, short head and detached flag", () => {
  const entries = parseWorktreePorcelain(PORCELAIN);
  assert.equal(entries.length, 3);
  assert.deepEqual(entries[0], {
    path: "E:/wt/SourceWorkspace",
    branch: "main",
    head: "1234567",
    detached: false,
  });
  assert.equal(entries[1].branch, "slot-1");
  assert.equal(entries[2].branch, null);
  assert.equal(entries[2].detached, true);
});

test("summarizeSessions reports none and stale counts", () => {
  assert.equal(summarizeSessions([]), "—");
  assert.equal(
    summarizeSessions([
      { stale: false, ageMs: 1000 },
      { stale: true, ageMs: 2 * 24 * 60 * 60 * 1000 },
    ]),
    "2 active, 2d stale",
  );
});

test("formatAge switches from hours to days", () => {
  assert.equal(formatAge(30 * 60 * 1000), "just now");
  assert.equal(formatAge(5 * 60 * 60 * 1000), "5h");
  assert.equal(formatAge(3 * 24 * 60 * 60 * 1000), "3d");
});

test("formatForeignSession always shows the active age", () => {
  assert.equal(
    formatForeignSession({
      record: { session: "previous" },
      name: "previous",
      ageMs: 22.9 * 60 * 60 * 1000,
      stale: false,
    }),
    "previous (active, 22h)",
  );
  assert.equal(
    formatForeignSession({
      record: { session: "previous" },
      name: "previous",
      ageMs: 2 * 24 * 60 * 60 * 1000,
      stale: true,
    }),
    "previous (active, 2d stale)",
  );
});

test("staleTakeoverHint only suggests a reap at the 12h boundary", () => {
  assert.equal(staleTakeoverHint([]), null);
  assert.equal(staleTakeoverHint([{ ageMs: 12 * 60 * 60 * 1000 - 1 }]), null);
  assert.equal(
    staleTakeoverHint([{ ageMs: 12 * 60 * 60 * 1000 }]),
    "pnpm --dir adlo run worktree:sessions -- --reap --older-than 12h",
  );
  assert.equal(
    staleTakeoverHint([{ ageMs: 22.9 * 60 * 60 * 1000 }]),
    "pnpm --dir adlo run worktree:sessions -- --reap --older-than 22h",
  );
});

test("activeClaimMessages gates the hint on blocked, non-shared claims", () => {
  const session = [{ ageMs: 1 * 60 * 60 * 1000, name: "old", record: { session: "old" } }];
  const blocked =
    "[worktree:env] another active session claims this worktree: old; stop unless the user explicitly approved reuse.";
  const action =
    '[worktree:env] after user approval, register this session and share: pnpm --dir adlo run worktree:session -- claim <session-name> --force --note "reuse approved by user"; then rerun with: pnpm --dir adlo run worktree:env -- --allow-shared (or close the old entry after approval: pnpm --dir adlo run worktree:session -- close <old-session> --status done).';
  assert.deepEqual(activeClaimMessages([]), []);
  assert.deepEqual(activeClaimMessages(session, { allowShared: true }), []);
  assert.deepEqual(activeClaimMessages(session), [blocked, action]);
  assert.deepEqual(activeClaimMessages([{ ...session[0], ageMs: 12 * 60 * 60 * 1000 }]), [
    blocked,
    action,
    "[worktree:env] hint: if that session is stale, ask the user, then run: pnpm --dir adlo run worktree:sessions -- --reap --older-than 12h",
  ]);
});

test("readActiveSessions only returns active entries claiming this worktree", () => {
  const pool = fs.mkdtempSync(path.join(os.tmpdir(), "adl-registry-"));
  try {
    const worktree = path.join(pool, "slot-1");
    const sessions = path.join(pool, ".sessions");
    fs.mkdirSync(worktree, { recursive: true });
    fs.mkdirSync(sessions, { recursive: true });

    const activeFile = path.join(sessions, "active.json");
    fs.writeFileSync(
      activeFile,
      JSON.stringify({
        session: "active",
        status: "active",
        worktree: worktree.replaceAll("\\", "/"),
      }),
      "utf8",
    );
    const old = new Date(Date.now() - 2 * 24 * 60 * 60 * 1000);
    fs.utimesSync(activeFile, old, old);

    fs.writeFileSync(
      path.join(sessions, "done.json"),
      JSON.stringify({ session: "done", status: "done", worktree }),
      "utf8",
    );
    fs.writeFileSync(
      path.join(sessions, "other.json"),
      JSON.stringify({ session: "other", status: "active", worktree: path.join(pool, "slot-2") }),
      "utf8",
    );

    const active = readActiveSessions(worktree);
    assert.equal(active.length, 1);
    assert.equal(active[0].record.session, "active");
    assert.equal(active[0].stale, true);
  } finally {
    fs.rmSync(pool, { recursive: true, force: true });
  }
});

test("depsState distinguishes ok / stale / missing lock snapshots", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-deps-"));
  try {
    fs.writeFileSync(path.join(root, "pnpm-lock.yaml"), "a");
    assert.equal(depsState(root), "missing");

    fs.mkdirSync(path.join(root, "node_modules", ".pnpm"), { recursive: true });
    fs.writeFileSync(path.join(root, "node_modules", ".pnpm", "lock.yaml"), "a");
    assert.equal(depsState(root), "ok");

    fs.writeFileSync(path.join(root, "pnpm-lock.yaml"), "b");
    assert.equal(depsState(root), "stale");

    fs.mkdirSync(path.join(root, "adlo"), { recursive: true });
    fs.writeFileSync(path.join(root, "adlo", "pnpm-lock.yaml"), "c");
    assert.equal(depsState(root), "missing");
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("depsState accepts pnpm 12 lockfiles with a package-manager preamble", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "adl-deps-pnpm12-"));
  try {
    const installed = "lockfileVersion: '9.0'\n\nimporters:\n";
    const preamble = "---\npackageManagerDependencies:\n  pnpm:\n    specifier: 12.29.0\n---\n";
    fs.mkdirSync(path.join(root, "node_modules", ".pnpm"), { recursive: true });
    fs.writeFileSync(path.join(root, "node_modules", ".pnpm", "lock.yaml"), installed);
    fs.writeFileSync(path.join(root, "pnpm-lock.yaml"), preamble + installed);
    assert.equal(depsState(root), "ok");

    fs.writeFileSync(path.join(root, "node_modules", ".pnpm", "lock.yaml"), "other\n");
    assert.equal(depsState(root), "stale");
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
