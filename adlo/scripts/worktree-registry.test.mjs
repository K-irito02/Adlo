import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

import {
  activeClaimMessages,
  blockingClaims,
  closeActiveSessions,
  depsState,
  formatAge,
  formatForeignSession,
  parseWorktreePorcelain,
  readActiveSessions,
  STALE_AFTER_MS,
  staleClaimNotices,
  staleClaims,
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

const HOUR = 60 * 60 * 1000;
const DAY = 24 * HOUR;

test("STALE_AFTER_MS is the single 24h threshold", () => {
  assert.equal(STALE_AFTER_MS, DAY);
});

test("staleTakeoverHint suggests the default reap once stale (24h)", () => {
  assert.equal(staleTakeoverHint([]), null);
  assert.equal(staleTakeoverHint([{ ageMs: 12 * HOUR }]), null);
  assert.equal(staleTakeoverHint([{ ageMs: STALE_AFTER_MS - 1 }]), null);
  assert.equal(
    staleTakeoverHint([{ ageMs: STALE_AFTER_MS }]),
    "pnpm --dir adlo run worktree:sessions -- --reap",
  );
});

test("blockingClaims and staleClaims partition active claims by the stale flag", () => {
  const fresh = { name: "fresh", stale: false, ageMs: STALE_AFTER_MS - 1 };
  const stale = { name: "stale", stale: true, ageMs: STALE_AFTER_MS };
  assert.deepEqual(
    blockingClaims([fresh, stale]).map(({ name }) => name),
    ["fresh"],
  );
  assert.deepEqual(
    staleClaims([fresh, stale]).map(({ name }) => name),
    ["stale"],
  );
});

test("activeClaimMessages lists blocking claims unless shared", () => {
  const fresh = [{ ageMs: 1 * HOUR, stale: false, name: "old", record: { session: "old" } }];
  const mixed = [
    ...fresh,
    { ageMs: 2 * DAY, stale: true, name: "stale", record: { session: "stale" } },
  ];
  const blocked =
    "[worktree:env] another active session claims this worktree: old; stop unless the user explicitly approved reuse.";
  const action =
    '[worktree:env] after user approval, register this session and share: pnpm --dir adlo run worktree:session -- claim <session-name> --force --note "reuse approved by user"; then rerun with: pnpm --dir adlo run worktree:env -- --allow-shared (or close the old entry after approval: pnpm --dir adlo run worktree:session -- close <old-session> --status done).';
  assert.deepEqual(activeClaimMessages([]), []);
  assert.deepEqual(activeClaimMessages(fresh, { allowShared: true }), []);
  assert.deepEqual(activeClaimMessages(fresh), [blocked, action]);
  assert.deepEqual(activeClaimMessages(mixed), [blocked, action]);
});

test("stale claims no longer block env and surface an advisory notice instead", () => {
  const stale = [
    {
      ageMs: 2 * DAY,
      stale: true,
      name: "old",
      record: { session: "old" },
    },
  ];
  assert.deepEqual(activeClaimMessages(stale), []);
  assert.deepEqual(staleClaimNotices([]), []);
  assert.deepEqual(staleClaimNotices([{ ageMs: 1000, stale: false, name: "new", record: {} }]), []);
  assert.deepEqual(staleClaimNotices(stale), [
    "[worktree:env] NOTE: ignoring stale active claim(s) (not blocking): old (active, 2d stale)",
    "[worktree:env] ask the user before closing; then run: pnpm --dir adlo run worktree:sessions -- --reap",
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

test("readActiveSessions marks stale at exactly the 24h boundary", () => {
  const pool = fs.mkdtempSync(path.join(os.tmpdir(), "adl-registry-boundary-"));
  try {
    const worktree = path.join(pool, "slot-1");
    const sessions = path.join(pool, ".sessions");
    fs.mkdirSync(worktree, { recursive: true });
    fs.mkdirSync(sessions, { recursive: true });
    const file = path.join(sessions, "active.json");
    fs.writeFileSync(
      file,
      JSON.stringify({ session: "active", status: "active", worktree }),
      "utf8",
    );
    const touched = new Date("2026-12-01T00:00:00.000Z");
    fs.utimesSync(file, touched, touched);

    assert.equal(
      readActiveSessions(worktree, touched.getTime() + STALE_AFTER_MS - 1)[0].stale,
      false,
    );
    assert.equal(readActiveSessions(worktree, touched.getTime() + STALE_AFTER_MS)[0].stale, true);
  } finally {
    fs.rmSync(pool, { recursive: true, force: true });
  }
});

test("closeActiveSessions closes only active entries of the target worktree and branch", () => {
  const pool = fs.mkdtempSync(path.join(os.tmpdir(), "adl-registry-close-"));
  try {
    const slot1 = path.join(pool, "slot-1");
    const slot2 = path.join(pool, "slot-2");
    const sessions = path.join(pool, ".sessions");
    fs.mkdirSync(path.join(slot1), { recursive: true });
    fs.mkdirSync(slot2, { recursive: true });
    fs.mkdirSync(sessions, { recursive: true });
    const write = (name, record) =>
      fs.writeFileSync(path.join(sessions, `${name}.json`), JSON.stringify(record), "utf8");
    write("mine", { session: "mine", status: "active", worktree: slot1, branch: "slot-1" });
    write("other-branch", {
      session: "other-branch",
      status: "active",
      worktree: slot1,
      branch: "slot-x",
    });
    write("other-worktree", {
      session: "other-worktree",
      status: "active",
      worktree: slot2,
      branch: "slot-2",
    });
    write("done", { session: "done", status: "done", worktree: slot1, branch: "slot-1" });

    const closed = closeActiveSessions(slot1, { branch: "slot-1", status: "done" });
    assert.deepEqual(
      closed.map((entry) => entry.name),
      ["mine.json"],
    );
    const read = (name) => JSON.parse(fs.readFileSync(path.join(sessions, `${name}.json`), "utf8"));
    assert.equal(read("mine").status, "done");
    assert.equal(read("other-branch").status, "active");
    assert.equal(read("other-worktree").status, "active");
    assert.equal(read("done").status, "done");
  } finally {
    fs.rmSync(pool, { recursive: true, force: true });
  }
});

test("closeActiveSessions skips keep-active sessions when requested", () => {
  const pool = fs.mkdtempSync(path.join(os.tmpdir(), "adl-registry-keep-"));
  try {
    const slot1 = path.join(pool, "slot-1");
    const sessions = path.join(pool, ".sessions");
    fs.mkdirSync(slot1, { recursive: true });
    fs.mkdirSync(sessions, { recursive: true });
    const write = (name, record) =>
      fs.writeFileSync(path.join(sessions, `${name}.json`), JSON.stringify(record), "utf8");
    write("kept", {
      session: "kept",
      status: "active",
      worktree: slot1,
      branch: "slot-1",
      keepActive: true,
    });
    write("normal", { session: "normal", status: "active", worktree: slot1, branch: "slot-1" });

    const closed = closeActiveSessions(slot1, {
      branch: "slot-1",
      status: "done",
      skipKeepActive: true,
    });
    assert.deepEqual(
      closed.map((entry) => entry.name),
      ["normal.json"],
    );
    const read = (name) => JSON.parse(fs.readFileSync(path.join(sessions, `${name}.json`), "utf8"));
    assert.equal(read("kept").status, "active");
    assert.equal(read("normal").status, "done");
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
