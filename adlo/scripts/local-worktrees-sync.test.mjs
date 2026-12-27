import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  LOCAL_REGISTRY,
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
