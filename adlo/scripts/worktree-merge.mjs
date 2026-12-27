#!/usr/bin/env node
/**
 * Merge slot branches into the main worktree branch, then align all worktrees.
 *
 * Why: when several slot branches diverge from the same `main` commit, the first
 * merge fast-forwards and the rest need the non-ff flow from the
 * parallel-branch-development skill §5.2 (`merge --no-ff --no-commit`,
 * `docs:index` + `check:repo` before commit, `check:all` on the merge commit,
 * then `worktree:align`). Doing that by hand is a seven-step sequence repeated
 * on every multi-slot integration; this wrapper runs it in order and logs long
 * gates under `%TEMP%/adl-logs/`.
 *
 * Usage:
 *   pnpm --dir adlo run worktree:merge -- main slot-1 slot-2 --message-file <file>
 *   pnpm --dir adlo run worktree:merge -- main slot-1 slot-2 [--skip-check-all] [--no-align]
 *
 * The first branch is the target branch checked out in the main worktree; the
 * remaining branches are merged in argument order. A clean merge is committed
 * with the message file (recommended for CJK) or a default English message.
 */
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { parseWorktreePorcelain } from "./worktree-registry.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "../..");

const CLEAN_ENV = { ...process.env };
for (const key of Object.keys(CLEAN_ENV)) {
  if (key.startsWith("GIT_")) delete CLEAN_ENV[key];
}

const USAGE = [
  "Usage: node scripts/worktree-merge.mjs [--message-file <file>] [--skip-check-all] [--no-align] <main> <slot...>",
  "",
  "  Merge each slot branch into the main worktree branch in order: fast-forward when possible,",
  "  otherwise --no-ff --no-commit + docs:index + check:repo before committing, then check:all",
  "  on the merge commit. Finally runs worktree:align for the same branch list.",
].join("\n");

export function parseArgs(argv) {
  const options = {
    branches: [],
    messageFile: null,
    skipCheckAll: false,
    noAlign: false,
    help: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--") continue;
    if (arg === "--message-file") {
      options.messageFile = argv[(index += 1)] ?? null;
    } else if (arg === "--skip-check-all") {
      options.skipCheckAll = true;
    } else if (arg === "--no-align") {
      options.noAlign = true;
    } else if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else {
      options.branches.push(arg);
    }
  }
  return options;
}

/**
 * Decide how a source branch tip reaches the current main tip.
 * `merged` = already contained; `ff` = main is an ancestor; `no-ff` = tips diverged.
 */
export function classifyMerge({ mainSha, sourceSha, isAncestor }) {
  if (isAncestor(sourceSha, mainSha)) return "merged";
  if (isAncestor(mainSha, sourceSha)) return "ff";
  return "no-ff";
}

export function defaultMergeMessage(branch, mainBranch) {
  return `merge: ${branch} into ${mainBranch}`;
}

/** Keep only the tail of a long gate output; the caller logs the full text. */
export function summarizeTail(text, maxLines = 30) {
  const lines = String(text ?? "")
    .replace(/\r\n/g, "\n")
    .split("\n");
  while (lines.length > 0 && lines[lines.length - 1].trim() === "") lines.pop();
  return { totalLines: lines.length, tail: lines.slice(Math.max(0, lines.length - maxLines)) };
}

function git(args, cwd = repoRoot) {
  return spawnSync("git", args, { cwd, encoding: "utf8", env: CLEAN_ENV });
}

function runGitOrFail(args, cwd, label) {
  const result = git(args, cwd);
  if (result.status !== 0) {
    throw new Error(`${label}: git ${args.join(" ")} failed: ${(result.stderr || "").trim()}`);
  }
  const output = `${result.stdout ?? ""}${result.stderr ?? ""}`.trim();
  if (output) console.log(output);
  return result;
}

function revParse(branch, cwd) {
  const result = git(["rev-parse", "--verify", branch], cwd);
  if (result.status !== 0) {
    throw new Error(`cannot resolve branch ${branch}: ${(result.stderr || "").trim()}`);
  }
  return (result.stdout ?? "").trim();
}

function isClean(worktreePath) {
  const result = git(["status", "--porcelain"], worktreePath);
  return result.status === 0 && (result.stdout ?? "").trim() === "";
}

function writeLogFile(label, text) {
  const logDir = path.join(os.tmpdir(), "adl-logs");
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  const logPath = path.join(logDir, `${label}-${stamp}.log`);
  try {
    fs.mkdirSync(logDir, { recursive: true });
    fs.writeFileSync(logPath, text, "utf8");
  } catch {
    // Logging failure must not hide the gate output; the tail is still printed.
    return "(log write failed)";
  }
  return logPath;
}

function reportOutput(label, text, { maxLines = 30 } = {}) {
  const logPath = writeLogFile(label, text);
  const { totalLines, tail } = summarizeTail(text, maxLines);
  console.log(`[worktree:merge] ${label}: ${totalLines} lines, full log ${logPath}`);
  if (tail.length > 0) console.log(tail.join("\n"));
  return logPath;
}

function runPnpmScript(script, label) {
  const args = ["--dir", "adlo", "run", script];
  const [command, commandArgs] =
    process.platform === "win32"
      ? [process.env.ComSpec ?? "cmd.exe", ["/d", "/s", "/c", `pnpm ${args.join(" ")}`]]
      : ["pnpm", args];
  const result = spawnSync(command, commandArgs, {
    cwd: repoRoot,
    encoding: "utf8",
    env: CLEAN_ENV,
    stdio: "pipe",
  });
  const text = `${result.stdout ?? ""}${result.stderr ?? ""}${
    result.error ? `\n${result.error.message}` : ""
  }`;
  return { status: result.status ?? 1, text, label };
}

function abortHint(mainPath) {
  return `fix the issue and commit, or abort with: git -C "${mainPath}" merge --abort`;
}

function mergeBranch(mainBranch, branch, mainPath, options) {
  const mainSha = revParse(mainBranch, mainPath);
  const sourceSha = revParse(branch, repoRoot);
  const isAncestor = (ancestor, descendant) =>
    git(["merge-base", "--is-ancestor", ancestor, descendant], mainPath).status === 0;
  const action = classifyMerge({ mainSha, sourceSha, isAncestor });

  if (action === "merged") {
    console.log(`[worktree:merge] ${branch} is already in ${mainBranch}, skipped`);
    return false;
  }

  if (action === "ff") {
    console.log(`[worktree:merge] merge --ff-only ${branch} into ${mainBranch}`);
    runGitOrFail(["merge", "--ff-only", "--quiet", branch], mainPath, `merge ${branch}`);
    console.log((git(["show", "--shortstat", "--oneline", "-1"], mainPath).stdout ?? "").trim());
    return false;
  }

  console.log(`[worktree:merge] merge --no-ff --no-commit ${branch} into ${mainBranch}`);
  const merge = git(["merge", "--no-ff", "--no-commit", branch], mainPath);
  if (merge.status !== 0) {
    const conflicted = (
      git(["diff", "--name-only", "--diff-filter=U"], mainPath).stdout ?? ""
    ).trim();
    const detail = `${merge.stdout ?? ""}${merge.stderr ?? ""}`.trim();
    const rows = [
      `merge ${branch} into ${mainBranch} did not complete cleanly`,
      conflicted ? `conflicted files: ${conflicted.split(/\r?\n/).join(", ")}` : detail,
      `resolve conflicts, run docs:index + check:repo, then git commit -F <message-file>; or git -C "${mainPath}" merge --abort`,
    ].filter(Boolean);
    throw new Error(rows.join("\n"));
  }

  const docs = runPnpmScript("docs:index", "docs:index");
  if (docs.status !== 0) {
    reportOutput("docs:index", docs.text);
    throw new Error(
      `docs:index failed; merge of ${branch} is staged but uncommitted. ${abortHint(mainPath)}`,
    );
  }
  console.log(`[worktree:merge] docs:index OK`);

  const repo = runPnpmScript("check:repo", "check:repo");
  if (repo.status !== 0) {
    reportOutput("check:repo", repo.text);
    throw new Error(
      `check:repo failed; merge of ${branch} is staged but uncommitted. ${abortHint(mainPath)}`,
    );
  }
  console.log(`[worktree:merge] check:repo OK`);

  // docs:index may refresh derived README indexes; stage tracked updates before commit.
  const add = git(["add", "-u"], mainPath);
  if (add.status !== 0) {
    throw new Error(`git add -u failed: ${(add.stderr || "").trim()}; ${abortHint(mainPath)}`);
  }

  const commitArgs = ["commit"];
  if (options.messageFile) {
    commitArgs.push("-F", options.messageFile);
  } else {
    commitArgs.push("-m", defaultMergeMessage(branch, mainBranch));
  }
  const commit = spawnSync("git", commitArgs, { cwd: mainPath, encoding: "utf8", env: CLEAN_ENV });
  const commitText = `${commit.stdout ?? ""}${commit.stderr ?? ""}`;
  if (commit.status !== 0) {
    const logPath = reportOutput(`git commit ${branch}`, commitText);
    throw new Error(`merge commit for ${branch} failed (log: ${logPath}); ${abortHint(mainPath)}`);
  }
  const commitSha = revParse("HEAD", mainPath);
  console.log((git(["show", "--shortstat", "--oneline", "-1"], mainPath).stdout ?? "").trim());

  if (options.skipCheckAll) {
    console.warn(
      `[worktree:merge] WARN --skip-check-all: merge commit ${commitSha.slice(0, 9)} not verified by check:all`,
    );
  } else {
    // check:all 含跨工作树本地副本检查（check:skills-worktrees / check:local-docs）。非快进合并后
    // 槽位分支尚未对齐，gitignored 的显式本地副本可能先导致 check:all 失败；
    // 在门禁前先按既有同步脚本对齐这些本地副本（不改变 tracked 文件或分支指向）。
    for (const script of ["skills:worktrees:sync", "local-worktrees:sync"]) {
      console.log(`[worktree:merge] ${script}`);
      const sync = runPnpmScript(script, script);
      if (sync.status !== 0) {
        const logPath = reportOutput(script, sync.text);
        throw new Error(
          `cross-worktree sync ${script} failed on merge commit ${commitSha.slice(0, 9)} (log: ${logPath})`,
        );
      }
      console.log(`[worktree:merge] ${script} OK before check:all`);
    }
    console.log(
      `[worktree:merge] check:all on merge commit ${commitSha.slice(0, 9)} (may take several minutes)`,
    );
    const all = runPnpmScript("check:all", "check:all");
    if (all.status !== 0) {
      const logPath = reportOutput("check:all", all.text);
      throw new Error(
        `check:all failed on merge commit ${commitSha.slice(0, 9)} (log: ${logPath})`,
      );
    }
    const logPath = reportOutput("check:all passed", all.text, { maxLines: 3 });
    console.log(`[worktree:merge] check:all OK (log: ${logPath})`);
  }
  return true;
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    console.log(USAGE);
    return;
  }
  if (options.branches.length < 2) {
    throw new Error(USAGE);
  }
  if (options.messageFile !== null && options.messageFile.trim() === "") {
    throw new Error("--message-file requires a path");
  }
  const messageFile = options.messageFile ? path.resolve(process.cwd(), options.messageFile) : null;
  if (messageFile) {
    if (!fs.existsSync(messageFile) || fs.readFileSync(messageFile, "utf8").trim() === "") {
      throw new Error(`--message-file is missing or empty: ${messageFile}`);
    }
  }

  const listed = git(["worktree", "list", "--porcelain"], repoRoot);
  if (listed.status !== 0) {
    throw new Error(`git worktree list failed: ${(listed.stderr || "").trim()}`);
  }
  const worktrees = parseWorktreePorcelain(listed.stdout ?? "");
  const byBranch = new Map(
    worktrees.filter((entry) => entry.branch).map((entry) => [entry.branch, entry.path]),
  );
  const [mainBranch, ...slots] = options.branches;
  for (const branch of options.branches) {
    if (!byBranch.has(branch)) {
      throw new Error(
        `branch ${branch} has no local worktree (known: ${[...byBranch.keys()].join(", ")})`,
      );
    }
    if (!isClean(byBranch.get(branch))) {
      throw new Error(
        `worktree for ${branch} is not clean: ${byBranch.get(branch)}; commit or stash first`,
      );
    }
  }
  const mainPath = byBranch.get(mainBranch);
  const current = (git(["branch", "--show-current"], mainPath).stdout ?? "").trim();
  if (current !== mainBranch) {
    throw new Error(
      `main worktree ${mainPath} is on ${current || "detached HEAD"}, expected ${mainBranch}`,
    );
  }
  if (git(["rev-parse", "-q", "--verify", "MERGE_HEAD"], mainPath).status === 0) {
    throw new Error(
      `a merge is already in progress in ${mainPath}; finish it or run git merge --abort first`,
    );
  }

  for (const branch of slots) {
    mergeBranch(mainBranch, branch, mainPath, {
      messageFile,
      skipCheckAll: options.skipCheckAll,
    });
  }

  if (!options.noAlign) {
    console.log(`[worktree:merge] align ${options.branches.join(", ")}`);
    const align = spawnSync(
      process.execPath,
      [path.join(scriptDir, "worktree-align.mjs"), ...options.branches],
      { cwd: repoRoot, stdio: "inherit" },
    );
    if (align.status !== 0) {
      throw new Error("worktree:align failed after merge");
    }
  }
  console.log(
    `[worktree:merge] next: pnpm --dir adlo run push:both -- ${options.branches.join(" ")}`,
  );
}

const invoked = process.argv[1] ? path.resolve(process.argv[1]) : "";
if (invoked === fileURLToPath(import.meta.url)) {
  try {
    main();
  } catch (error) {
    console.error(`[worktree:merge] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
