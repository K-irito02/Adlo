import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { findRepoRoot, trackedButIgnored } from "./check-tracked-ignored.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..", "..");

describe("check-tracked-ignored", () => {
  it("returns the tracked-and-ignored paths, trimmed and without blanks", () => {
    const files = trackedButIgnored(() => "docs/secret/a.txt\r\n\r\n  docs/secret/b.txt  \r\n");

    assert.deepEqual(files, ["docs/secret/a.txt", "docs/secret/b.txt"]);
  });

  it("returns an empty list when nothing is both tracked and ignored", () => {
    assert.deepEqual(
      trackedButIgnored(() => ""),
      [],
    );
    assert.deepEqual(
      trackedButIgnored(() => "\n\r\n"),
      [],
    );
  });

  it("finds the repo root from a nested worktree directory", () => {
    const root = findRepoRoot(path.join(repoRoot, "adlo", "scripts"));
    assert.equal(root, repoRoot);
  });

  it("passes against the current repository state", () => {
    // 真实仓库此刻不应存在「已跟踪且被忽略」的文件；出现即说明某次 git rm --cached 没落地。
    const result = spawnSync("git", ["-C", repoRoot, "ls-files", "-ci", "--exclude-standard"], {
      encoding: "utf8",
    });
    assert.equal(result.status, 0, "git ls-files failed");
    const files = (result.stdout ?? "").split(/\r?\n/).filter(Boolean);
    assert.deepEqual(files, []);
  });

  it("documents the .gitignore + tracked conflict in the guard's own docs", () => {
    const source = fs.readFileSync(path.join(here, "check-tracked-ignored.mjs"), "utf8");
    assert.match(source, /git rm -r --cached/);
  });
});
