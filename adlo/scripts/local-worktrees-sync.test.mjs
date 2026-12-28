import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import {
  LOCAL_REGISTRY,
  classifyLocalIgnores,
  inspectUnknownLocalPaths,
  planLocalAlignment,
  validateRegistry,
  verifyReferenceTree,
} from "./local-worktrees-sync.mjs";

function fixture(registry = LOCAL_REGISTRY) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "adl-local-policy-"));
  const worktrees = ["main", "slot-1", "slot-2"].map((branch) => {
    const dir = path.join(work, branch);
    fs.mkdirSync(dir, { recursive: true });
    return { branch, path: dir };
  });
  const file = (tree, rel, content) => {
    const target = path.join(tree.path, rel);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, content);
    return target;
  };
  const plan = (registry, options = {}) =>
    planLocalAlignment(registry, worktrees, { classify: () => "gitignore" }, options);
  return { work, worktrees, file, plan };
}

const registry = {
  version: 1,
  rules: [
    {
      id: "docs-roadmap",
      kind: "directory",
      path: "docs/roadmap",
      presence: "all",
      ignore: "gitignore",
      policy: "test",
    },
  ],
};
const cleanup = (testBody) => {
  const ctx = fixture();
  try {
    return testBody(ctx, registry);
  } finally {
    fs.rmSync(ctx.work, { recursive: true, force: true });
  }
};

test("Git ignores a nested repository through its parent rule and preserves parent classification", () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "adl-local-nested-git-"));
  try {
    const tree = path.join(work, "tree");
    fs.mkdirSync(path.join(tree, "references", "nested", ".git"), { recursive: true });
    const init = spawnSync("git", ["-C", tree, "init", "--quiet"], { encoding: "utf8" });
    assert.equal(init.status, 0, init.stderr);
    fs.writeFileSync(path.join(tree, ".gitignore"), "references/\n");
    fs.writeFileSync(
      path.join(tree, "references", "nested", ".git", "HEAD"),
      "ref: refs/heads/main\n",
    );
    fs.writeFileSync(path.join(tree, "references", "nested", "a.txt"), "source\n");
    const result = classifyLocalIgnores(tree, [
      "references/nested",
      "references/nested/.git",
      "references/nested/a.txt",
    ]);
    assert.equal(result["references/nested"], "gitignore");
    assert.equal(result["references/nested/a.txt"], "gitignore");
    assert.equal(result["references/nested/.git"], "gitignore");
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
});

test("classifies tracked, ignored and untracked paths across clean, modified and deleted states", () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "adl-local-tracked-"));
  try {
    const tree = path.join(work, "tree");
    fs.mkdirSync(path.join(tree, "docs"), { recursive: true });
    fs.mkdirSync(path.join(tree, "local"), { recursive: true });
    fs.writeFileSync(path.join(tree, ".gitignore"), "local/\n");
    fs.writeFileSync(path.join(tree, "docs", "a.md"), "tracked\n");
    fs.writeFileSync(path.join(tree, "docs", "deleted.md"), "removed later\n");
    fs.writeFileSync(path.join(tree, "local", "ignored.md"), "ignored\n");
    fs.writeFileSync(path.join(tree, "untracked.txt"), "untracked\n");
    assert.equal(spawnSync("git", ["-C", tree, "init", "--quiet"]).status, 0);
    assert.equal(
      spawnSync("git", ["-C", tree, "add", ".gitignore", "docs/a.md", "docs/deleted.md"]).status,
      0,
    );
    const commit = spawnSync(
      "git",
      [
        "-C",
        tree,
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "--quiet",
        "--no-gpg-sign",
        "-m",
        "init",
      ],
      { encoding: "utf8" },
    );
    assert.equal(commit.status, 0, commit.stderr);
    const result = classifyLocalIgnores(tree, [
      "docs/a.md",
      "docs/deleted.md",
      "docs",
      "local",
      "local/ignored.md",
      "untracked.txt",
    ]);
    assert.equal(result["docs/a.md"], "tracked");
    assert.equal(result["docs/deleted.md"], "tracked");
    assert.equal(result["docs"], "tracked");
    assert.equal(result["local"], "gitignore");
    assert.equal(result["local/ignored.md"], "gitignore");
    assert.equal(result["untracked.txt"], "unclassified");
    fs.mkdirSync(path.join(tree, "untracked-dir"), { recursive: true });
    fs.writeFileSync(path.join(tree, "untracked-dir", "nested.md"), "nested\n");
    fs.writeFileSync(path.join(tree, "docs", "a.md"), "modified\n");
    fs.rmSync(path.join(tree, "docs", "deleted.md"));
    const after = classifyLocalIgnores(tree, [
      "docs/a.md",
      "docs/deleted.md",
      "untracked-dir",
      "untracked-dir/nested.md",
    ]);
    assert.equal(after["docs/a.md"], "tracked");
    assert.equal(after["docs/deleted.md"], "tracked");
    assert.equal(after["untracked-dir"], "unclassified");
    assert.equal(after["untracked-dir/nested.md"], "unclassified");
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
});

test("audit reports policy drift instead of treating a clean tracked unit as unclassified", () => {
  const ctx = fixture();
  try {
    for (const tree of ctx.worktrees) {
      fs.mkdirSync(path.join(tree.path, "docs"), { recursive: true });
      fs.writeFileSync(path.join(tree.path, "docs", "tracked.md"), "same\n");
      assert.equal(spawnSync("git", ["-C", tree.path, "init", "--quiet"]).status, 0);
      assert.equal(spawnSync("git", ["-C", tree.path, "add", "docs/tracked.md"]).status, 0);
      const commit = spawnSync(
        "git",
        [
          "-C",
          tree.path,
          "-c",
          "user.name=Test",
          "-c",
          "user.email=test@example.com",
          "-c",
          "commit.gpgsign=false",
          "commit",
          "--quiet",
          "--no-gpg-sign",
          "-m",
          "init",
        ],
        { encoding: "utf8" },
      );
      assert.equal(commit.status, 0, commit.stderr);
    }
    const trackedRegistry = {
      version: 1,
      rules: [
        {
          id: "tracked-doc",
          kind: "files",
          branches: ["main", "slot-1", "slot-2"],
          presence: "all",
          ignore: "tracked",
          policy: "test",
          entries: [{ path: "docs/tracked.md", root: "main" }],
        },
      ],
    };
    assert.deepEqual(inspectUnknownLocalPaths(ctx.worktrees, trackedRegistry), []);
    const drifted = inspectUnknownLocalPaths(ctx.worktrees, {
      version: 1,
      rules: [{ ...trackedRegistry.rules[0], ignore: "gitignore" }],
    });
    assert.ok(drifted.some((item) => item.includes("main:docs/tracked.md (policy drift")));
  } finally {
    fs.rmSync(ctx.work, { recursive: true, force: true });
  }
});

test("tracked docs-drift unit plans EOL alignment instead of a content conflict", () =>
  cleanup(({ worktrees, file, plan }) => {
    const reg = {
      version: 1,
      rules: [
        {
          id: "docs-drift",
          kind: "files",
          branches: ["main", "slot-1", "slot-2"],
          presence: "all",
          ignore: "tracked",
          eolOnly: true,
          policy: "test",
          entries: [
            { path: "docs/a.md", root: "slot-2" },
            { path: "docs/b.md", root: "slot-2" },
          ],
        },
      ],
    };
    for (const tree of worktrees) {
      file(tree, "docs/a.md", "same\n");
      file(tree, "docs/b.md", "same\n");
    }
    fs.writeFileSync(path.join(worktrees[1].path, "docs/a.md"), "same\r\n");
    const result = plan(reg);
    assert.equal(result.conflicts.length, 0);
    assert.ok(
      result.actions.some(
        (action) =>
          action.reason === "eol" && action.branch === "slot-1" && action.path === "docs/a.md",
      ),
    );
  }));

test("registry rejects unsafe paths, overlap and inconsistent classification", () => {
  const base = registry.rules[0];
  assert.throws(
    () => validateRegistry({ version: 1, rules: [{ ...base, path: "../x" }] }),
    /unsafe/,
  );
  assert.throws(
    () =>
      validateRegistry({ version: 1, rules: [base, { ...base, id: "other", ignore: "tracked" }] }),
    /overlapping/,
  );
  assert.throws(
    () =>
      validateRegistry({
        version: 1,
        rules: [
          base,
          {
            id: "file",
            kind: "files",
            branches: ["slot-1", "slot-2"],
            entries: [{ path: "docs/roadmap/x", root: "slot-1" }],
            ignore: "gitignore",
            presence: "all",
            policy: "x",
          },
        ],
      }),
    /overlapping/,
  );
  assert.throws(() => validateRegistry({ ...registry, version: 2 }), /unsupported/);
  assert.throws(
    () => validateRegistry({ version: 1, rules: [{ ...base, eolOnly: true }] }),
    /invalid eolOnly/,
  );
  assert.ok(validateRegistry() instanceof Set);
});

test("missing shared directories and files are planned on their targets", () =>
  cleanup(({ worktrees, file, plan }, reg) => {
    file(worktrees[2], "docs/roadmap/a.md", "a");
    file(worktrees[2], "docs/roadmap/b.md", "b");
    const { actions, conflicts } = plan(reg);
    assert.equal(conflicts.length, 0);
    assert.ok(
      actions.some(
        (action) =>
          action.branch === "main" &&
          action.path.endsWith("/a.md") &&
          action.reason === "missing-copy",
      ),
    );
    assert.ok(
      actions.some(
        (action) =>
          action.branch === "slot-1" &&
          action.path.endsWith("/a.md") &&
          action.reason === "missing-copy",
      ),
    );
  }));

test("different existing copies produce content review actions", () =>
  cleanup(({ worktrees, file, plan }, reg) => {
    for (const tree of worktrees) file(tree, "docs/roadmap/a.md", "same");
    fs.writeFileSync(path.join(worktrees[1].path, "docs/roadmap/a.md"), "left");
    fs.writeFileSync(path.join(worktrees[0].path, "docs/roadmap/a.md"), "right");
    assert.ok(plan(reg).actions.some((action) => action.reason === "content"));
  }));

test("session-only memory is not searched and bklit is shared while local state is isolated", () => {
  const custom = {
    version: 1,
    rules: [
      {
        ...registry.rules[0],
        id: "memory",
        path: ".workbuddy/memory",
        presence: "session-only",
        ignore: "gitignore",
      },
      {
        ...registry.rules[0],
        id: "reference-bklit",
        path: "references/bklit-ui",
        presence: "all",
        ignore: "gitignore",
      },
    ],
  };
  return cleanup(({ worktrees, file, plan }) => {
    file(worktrees[0], "references/bklit-ui/a.ts", "x");
    file(worktrees[0], "references/bklit-ui/nested/b.ts", "x");
    fs.mkdirSync(path.join(worktrees[0].path, "references/bklit-ui/.git"), { recursive: true });
    file(worktrees[1], ".workbuddy/memory/private.md", "secret");
    const bklit = { version: 1, rules: [custom.rules[1]] };
    const result = plan(bklit);
    assert.ok(result.exclusions.every((item) => item.id !== "memory"));
    assert.ok(
      result.actions.some((action) => action.branch === "slot-1" && action.path.endsWith("/a.ts")),
    );
    assert.ok(
      result.actions.some((action) => action.branch === "slot-2" && action.path.endsWith("/b.ts")),
    );
    assert.ok(result.actions.every((action) => !action.path.split("/").includes(".git")));
    file(worktrees[1], "references/bklit-ui/a.ts", "other");
    assert.ok(plan(bklit).conflicts.some((conflict) => conflict.reason === "content"));
  }, custom);
});

test("reference verification omits nested Git metadata and notices content changes without trusting mtime", () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "adl-reference-tree-"));
  try {
    const source = path.join(work, "source");
    const target = path.join(work, "target");
    fs.mkdirSync(path.join(source, "sub", ".git", "objects"), { recursive: true });
    fs.writeFileSync(path.join(source, "sub", "a.ts"), "source\n");
    fs.writeFileSync(path.join(source, "sub", ".git", "HEAD"), "ref: source\n");
    fs.cpSync(source, target, {
      recursive: true,
      filter: (p) => !p.split(path.sep).includes(".git"),
    });
    assert.equal(fs.existsSync(path.join(target, "sub", ".git")), false);
    assert.equal(verifyReferenceTree(source, target), true);
    fs.writeFileSync(path.join(target, "sub", ".git"), "gitdir: linked\n");
    assert.equal(verifyReferenceTree(source, target), true, "metadata is not content");
    fs.writeFileSync(path.join(target, "sub", "a.ts"), "change\n");
    assert.throws(() => verifyReferenceTree(source, target), /differs/);
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
});

test("reference verification rejects missing, changed or unmanaged files", () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "adl-bklit-verify-"));
  try {
    const source = path.join(work, "source");
    const target = path.join(work, "target");
    fs.mkdirSync(path.join(source, "nested"), { recursive: true });
    fs.writeFileSync(path.join(source, "a.ts"), "same\n");
    fs.writeFileSync(path.join(source, "nested", "b.ts"), "same\n");
    fs.writeFileSync(path.join(source, "nested", ".git"), "gitdir: metadata\n");
    fs.mkdirSync(target);
    assert.throws(() => verifyReferenceTree(source, target), /missing/);
    for (const [rel, content] of [
      ["a.ts", "same\n"],
      ["nested/b.ts", "same\n"],
    ]) {
      fs.mkdirSync(path.dirname(path.join(target, rel)), { recursive: true });
      fs.writeFileSync(path.join(target, rel), content);
    }
    assert.equal(verifyReferenceTree(source, target), true);
    fs.writeFileSync(path.join(target, "nested", ".git"), "gitdir: metadata\n");
    assert.equal(verifyReferenceTree(source, target), true);
    fs.writeFileSync(path.join(target, "nested", "own.ts"), "unmanaged");
    assert.throws(() => verifyReferenceTree(source, target), /nested\/own\.ts/);
    fs.unlinkSync(path.join(target, "nested", "own.ts"));
    fs.writeFileSync(path.join(target, "unrelated-top.ts"), "unmanaged");
    assert.throws(() => verifyReferenceTree(source, target), /unrelated-top\.ts/);
    fs.unlinkSync(path.join(target, "unrelated-top.ts"));
    fs.writeFileSync(path.join(target, "a.ts"), "different");
    assert.throws(() => verifyReferenceTree(source, target), /differs/);
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
});

test("directory collisions are reported instead of writing into a file", () =>
  cleanup(({ worktrees, file, plan }, reg) => {
    file(worktrees[0], "docs/roadmap", "prevent directory creation");
    assert.throws(() => plan(reg), /blocked by a file/);
  }));

test("audits discover unclassified reference projects and report path-level policy drift", () =>
  cleanup(({ worktrees, file }, reg) => {
    for (const tree of worktrees)
      file(tree, "adlo/scripts/local-worktrees-sync.mjs", "placeholder");
    file(worktrees[1], "references/a-new-ref/README.md", "reference");
    const findings = inspectUnknownLocalPaths(worktrees, reg);
    assert.ok(findings.some((item) => item.includes("slot-1:references/a-new-ref")));
  }));

test("single-worktree checkouts (CI and tags) skip sync checks and audit", () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), "adl-local-single-tree-"));
  try {
    const sourceDir = path.dirname(fileURLToPath(import.meta.url));
    const scriptDir = path.join(work, "adlo", "scripts");
    fs.mkdirSync(scriptDir, { recursive: true });
    for (const name of ["local-worktrees-sync.mjs", "skills-digest-cache.mjs"]) {
      fs.copyFileSync(path.join(sourceDir, name), path.join(scriptDir, name));
    }
    const git = (args) => {
      const result = spawnSync("git", ["-C", work, ...args], { encoding: "utf8" });
      assert.equal(result.status, 0, result.stderr);
    };
    git(["init", "--quiet"]);
    git(["add", "adlo/scripts/local-worktrees-sync.mjs", "adlo/scripts/skills-digest-cache.mjs"]);
    git([
      "-c",
      "user.name=Test",
      "-c",
      "user.email=test@example.com",
      "-c",
      "commit.gpgsign=false",
      "commit",
      "--quiet",
      "--no-gpg-sign",
      "-m",
      "init",
    ]);
    const script = path.join(scriptDir, "local-worktrees-sync.mjs");
    const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
    for (const args of [["--check"], ["--audit"]]) {
      const result = run(...args);
      assert.equal(result.status, 0, result.stderr);
      assert.match(result.stdout, /\[local-worktrees\] 只有 1 棵工作树，跳过/);
    }
    git(["checkout", "--quiet", "--detach"]);
    const detached = run("--check");
    assert.equal(detached.status, 0, detached.stderr);
    assert.match(detached.stdout, /\[local-worktrees\] 只有 1 棵工作树，跳过/);
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
});
