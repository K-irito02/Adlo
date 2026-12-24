import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync, unlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import {
  changedFiles,
  cleanGitEnv,
  createGit,
  parseAddedLines,
  parseBaseArg,
  parseBaseCli,
  resolveBase,
  resolveRepoRoot,
} from "./lib/git-scope.mjs";
import { resolveCssStyleLockTargets } from "../frontend/scripts/changed-gate-plan.mjs";

function initTempRepo() {
  const dir = mkdtempSync(path.join(tmpdir(), "adlo-git-scope-"));
  const run = (...args) =>
    execFileSync("git", ["-C", dir, ...args], {
      encoding: "utf8",
      env: cleanGitEnv(),
      stdio: ["ignore", "pipe", "pipe"],
    }).trim();
  run("init", "-q");
  run("config", "user.email", "test@example.com");
  run("config", "user.name", "Adlo Test");
  run("config", "core.autocrlf", "false");
  return {
    dir,
    run,
    cleanup: () => rmSync(dir, { recursive: true, force: true }),
  };
}

test("parseAddedLines maps additions to new-file line numbers across hunks", () => {
  const diff = [
    "diff --git a/x b/x",
    "--- a/x",
    "+++ b/x",
    "@@ -1,2 +10,3 @@",
    "-old",
    "+one",
    "+two",
    " context",
    "+three",
    "\\ No newline at end of file",
    "@@ -20,1 +30,2 @@",
    " keep",
    "+four",
  ].join("\r\n");
  assert.deepEqual(parseAddedLines(diff), [
    { line: 10, text: "one" },
    { line: 11, text: "two" },
    { line: 13, text: "three" },
    { line: 31, text: "four" },
  ]);
});

test("parseAddedLines treats header and deletion lines as non-additions", () => {
  const diff = ["@@ -1,2 +1,3 @@", " context", "+added-one", "-gone", "+added-two"].join("\n");
  assert.deepEqual(parseAddedLines(diff), [
    { line: 2, text: "added-one" },
    { line: 3, text: "added-two" },
  ]);
});

test("cleanGitEnv drops hook-injected GIT_* variables and keeps the rest", () => {
  const cleaned = cleanGitEnv({
    PATH: "/bin",
    GIT_DIR: "x",
    GIT_WORK_TREE: "y",
    GIT_INDEX_FILE: "z",
    GIT_PREFIX: "w",
    GIT_OBJECT_DIRECTORY: "o",
    CUSTOM: "keep",
  });
  assert.deepEqual(cleaned, { PATH: "/bin", CUSTOM: "keep" });
});

test("createGit pins repo root, quotepath, maxBuffer and a clean environment", () => {
  const calls = [];
  const git = createGit("C:/repo", {
    env: { PATH: "p", GIT_DIR: "x", GIT_WORK_TREE: "y", GIT_INDEX_FILE: "z", GIT_PREFIX: "w" },
    maxBuffer: 1234,
    runner: (args, options) => {
      calls.push({ args, options });
      return { status: 0, stdout: "  value  \n", stderr: "" };
    },
  });
  assert.equal(git(["rev-parse", "HEAD"]), "value");
  assert.equal(git(["diff", "-U0"], { trim: false }), "  value  \n");
  assert.deepEqual(calls[0].args, [
    "-C",
    "C:/repo",
    "-c",
    "core.quotepath=false",
    "rev-parse",
    "HEAD",
  ]);
  assert.equal(calls[0].options.encoding, "utf8");
  assert.equal(calls[0].options.maxBuffer, 1234);
  assert.equal(calls[0].options.env.PATH, "p");
  for (const key of ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"]) {
    assert.equal(calls[0].options.env[key], undefined);
  }
});

test("parseBaseArg accepts --base <ref> and --base=<ref>, rejects bad CLI input", () => {
  assert.equal(parseBaseArg([]), null);
  assert.equal(parseBaseArg(["--base", "HEAD"]), "HEAD");
  assert.equal(parseBaseArg(["--base=origin/main"]), "origin/main");
  assert.equal(parseBaseArg(["--base", "HEAD~1", "--base=main"]), "main");
  assert.throws(() => parseBaseArg(["--base"]), /--base needs a ref/);
  assert.throws(() => parseBaseArg(["--base="]), /--base needs a ref/);
  assert.throws(() => parseBaseArg(["--base", "--skip-tests"]), /--base needs a ref/);
  assert.throws(() => parseBaseArg(["--unknown"]), /unknown argument: --unknown/);
});

test("parseBaseCli parses --base plus declared boolean flags and help aliases", () => {
  assert.deepEqual(parseBaseCli([]), { base: null, flags: {}, help: false });
  assert.deepEqual(
    parseBaseCli(["--base", "HEAD", "--verbose"], {
      booleans: { verbose: "--verbose" },
      help: ["-h", "--help"],
    }),
    { base: "HEAD", flags: { verbose: true }, help: false },
  );
  assert.deepEqual(
    parseBaseCli(["--verbose", "--base=origin/main", "--help"], {
      booleans: { verbose: "--verbose" },
      help: ["-h", "--help"],
    }),
    { base: "origin/main", flags: { verbose: true }, help: true },
  );
  assert.deepEqual(
    parseBaseCli(["-h"], { booleans: { verbose: "--verbose" }, help: ["-h", "--help"] }),
    { base: null, flags: { verbose: false }, help: true },
  );
  assert.equal(parseBaseArg(["--base=main"]), "main");
  assert.throws(
    () => parseBaseCli(["--base", "--verbose"], { booleans: { verbose: "--verbose" } }),
    /--base needs a ref/,
  );
  assert.throws(() => parseBaseCli(["--base="]), /--base needs a ref/);
  assert.throws(() => parseBaseCli(["--verbose"]), /unknown argument: --verbose/);
  assert.throws(
    () => parseBaseCli(["--help", "--bogus"], { help: ["--help"] }),
    /unknown argument/,
  );
  assert.throws(() => parseBaseCli(["--base", "HEAD", "extra"]), /unknown argument: extra/);
});

test("createGit throws on failure unless the caller opts into optional failure", () => {
  const git = createGit("/repo", {
    env: {},
    runner: () => ({ status: 128, stdout: "", stderr: "fatal: bad revision\n" }),
  });
  assert.throws(() => git(["rev-parse", "--verify", "nope"]), /fatal: bad revision/);
  assert.equal(git(["rev-parse", "--verify", "nope"], { optional: true }), null);
});

test("resolveRepoRoot walks up to the .git marker", () => {
  const repo = initTempRepo();
  try {
    const nested = path.join(repo.dir, "adlo", "frontend", "scripts");
    mkdirSync(nested, { recursive: true });
    assert.equal(resolveRepoRoot(nested), repo.dir);
  } finally {
    repo.cleanup();
  }
});

test("changedFiles returns raw non-ASCII paths, tracked modifications and untracked files", () => {
  const repo = initTempRepo();
  try {
    writeFileSync(path.join(repo.dir, "seed.txt"), "seed\n");
    const sourceDir = path.join(repo.dir, "adlo");
    mkdirSync(sourceDir, { recursive: true });
    writeFileSync(path.join(sourceDir, "文件.txt"), "one\n");
    writeFileSync(path.join(sourceDir, "删除.txt"), "gone\n");
    repo.run("add", "-A");
    repo.run("commit", "-q", "-m", "base");
    const base = repo.run("rev-parse", "HEAD");

    writeFileSync(path.join(sourceDir, "文件.txt"), "two\n");
    unlinkSync(path.join(sourceDir, "删除.txt"));
    writeFileSync(path.join(sourceDir, "新文件.ts"), "export const x = 1;\n");
    writeFileSync(path.join(sourceDir, "new file.ts"), "export const y = 2;\n");

    const git = createGit(repo.dir);
    const changed = changedFiles(git, base, { detailed: true });
    assert.ok(changed.tracked.includes("adlo/文件.txt"));
    assert.ok(!changed.tracked.some((file) => file.includes("删除.txt")));
    assert.ok(changed.untracked.includes("adlo/新文件.ts"));
    assert.ok(changed.untracked.includes("adlo/new file.ts"));
    assert.deepEqual([...changed.files].sort(), [
      "adlo/new file.ts",
      "adlo/文件.txt",
      "adlo/新文件.ts",
    ]);
    assert.ok(changed.files.every((file) => !file.includes("\\") && !file.includes('"')));
    assert.equal(changed.statusEntries.get("adlo/文件.txt"), null);
    assert.equal(changed.statusEntries.get("adlo/删除.txt"), "<deleted>");
    assert.equal(changed.statusEntries.get("adlo/新文件.ts"), null);
    assert.equal(changed.statusEntries.get("adlo/new file.ts"), null);
    assert.deepEqual(
      [...changed.statusEntries.keys()].sort(),
      ["adlo/new file.ts", "adlo/删除.txt", "adlo/文件.txt", "adlo/新文件.ts"].sort(),
    );

    const allStatuses = changedFiles(git, base, { diffFilter: null, detailed: true });
    assert.ok(allStatuses.tracked.includes("adlo/删除.txt"));
    assert.equal(allStatuses.statusEntries.get("adlo/删除.txt"), "<deleted>");

    const legacy = changedFiles(git, base);
    assert.equal("statusEntries" in legacy, false);
    assert.deepEqual(legacy.tracked, ["adlo/文件.txt"]);
  } finally {
    repo.cleanup();
  }
});

test("changedFiles makes two git calls and parses -z rename/copy/delete status records", () => {
  const calls = [];
  const git = createGit("C:/repo", {
    env: {},
    runner: (args) => {
      calls.push(args);
      if (args.includes("diff")) {
        return {
          status: 0,
          stdout: "R100\0old.ts\0new.ts\0C075\0src.ts\0copy.ts\0D\0gone.ts\0",
          stderr: "",
        };
      }
      return { status: 0, stdout: "untracked.ts\0", stderr: "" };
    },
  });
  const result = changedFiles(git, "base", { detailed: true });
  assert.equal(calls.length, 2);
  const diffArgs = calls[0];
  assert.ok(diffArgs.includes("--name-status"));
  assert.ok(diffArgs.includes("-z"));
  assert.ok(diffArgs.includes("--diff-filter=ACMRD"));
  assert.ok(calls[1].includes("ls-files"));
  assert.ok(calls[1].includes("-z"));
  assert.deepEqual(result.tracked, ["new.ts", "copy.ts"]);
  assert.deepEqual(result.untracked, ["untracked.ts"]);
  assert.deepEqual(result.files, ["new.ts", "copy.ts", "untracked.ts"]);
  assert.deepEqual(
    [...result.statusEntries.entries()],
    [
      ["new.ts", null],
      ["copy.ts", null],
      ["gone.ts", "<deleted>"],
      ["untracked.ts", null],
    ],
  );

  const withDeletions = changedFiles(git, "base", { diffFilter: null, detailed: true });
  assert.deepEqual(withDeletions.tracked, ["new.ts", "copy.ts", "gone.ts"]);
});

test("frontend-prefixed git ls-files pathspec discovers nested CSS style-lock tests", () => {
  const repo = initTempRepo();
  try {
    const startupTest = path.join(
      repo.dir,
      "adlo",
      "frontend",
      "src",
      "app",
      "components",
      "__tests__",
      "StartupOverlay.css.test.ts",
    );
    const otherTest = path.join(repo.dir, "adlo", "frontend", "src", "styles", "主题.css.test.ts");
    const appSource = path.join(repo.dir, "adlo", "frontend", "src", "app", "App.tsx");
    mkdirSync(path.dirname(startupTest), { recursive: true });
    mkdirSync(path.dirname(otherTest), { recursive: true });
    writeFileSync(startupTest, "// css lock\n");
    writeFileSync(otherTest, "// css lock\n");
    writeFileSync(appSource, "export {};\n");
    repo.run("add", "-A");
    repo.run("commit", "-q", "-m", "style locks");

    const git = createGit(repo.dir);
    const output = git(["ls-files", "adlo/frontend/src/**/*.css.test.ts"]);
    assert.deepEqual(resolveCssStyleLockTargets(output, "adlo/frontend/"), [
      "src/app/components/__tests__/StartupOverlay.css.test.ts",
      "src/styles/主题.css.test.ts",
    ]);
  } finally {
    repo.cleanup();
  }
});

test("resolveBase uses merge-base origin/HEAD then origin/main, explicit refs, and HEAD fallback", () => {
  const repo = initTempRepo();
  try {
    writeFileSync(path.join(repo.dir, "a.txt"), "1\n");
    repo.run("add", "-A");
    repo.run("commit", "-q", "-m", "base");
    const base = repo.run("rev-parse", "HEAD");
    writeFileSync(path.join(repo.dir, "a.txt"), "2\n");
    repo.run("add", "-A");
    repo.run("commit", "-q", "-m", "head");
    const head = repo.run("rev-parse", "HEAD");

    const git = createGit(repo.dir);
    assert.deepEqual(resolveBase(git, base), { base, fallback: null });
    assert.throws(() => resolveBase(git, "does-not-exist"));
    assert.deepEqual(resolveBase(git, null), { base: "HEAD", fallback: "HEAD" });
    assert.deepEqual(resolveBase(git, "merge-base"), { base: "HEAD", fallback: "HEAD" });

    repo.run("update-ref", "refs/remotes/origin/main", head);
    assert.deepEqual(resolveBase(git, null), { base: head, fallback: null });

    repo.run("update-ref", "refs/remotes/origin/HEAD", base);
    assert.deepEqual(resolveBase(git, null), { base, fallback: null });
    assert.deepEqual(resolveBase(git, "auto"), { base, fallback: null });
  } finally {
    repo.cleanup();
  }
});

test("check:changed fails loudly when --base HEAD has no changes", () => {
  const repo = initTempRepo();
  try {
    writeFileSync(path.join(repo.dir, "seed.txt"), "seed\n");
    repo.run("add", "-A");
    repo.run("commit", "-q", "-m", "seed");
    const script = fileURLToPath(new URL("../frontend/scripts/check-changed.mjs", import.meta.url));
    const result = spawnSync(process.execPath, [script, "--base", "HEAD"], {
      cwd: repo.dir,
      encoding: "utf8",
      env: cleanGitEnv(),
    });
    assert.notEqual(result.status, 0);
    assert.match(result.stderr, /base resolves to HEAD and the working tree has no changes/);
  } finally {
    repo.cleanup();
  }
});
