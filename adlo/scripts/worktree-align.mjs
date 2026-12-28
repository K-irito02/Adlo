#!/usr/bin/env node
/**
 * Fast-forward align local git worktree branches in one serial command:
 * identify the most advanced branch (or take --from), merge it into main first,
 * then merge main into the remaining branch worktrees, verify all tips match,
 * and run the skills worktree sync/check.
 *
 * Usage:
 *   pnpm --dir adlo run worktree:align -- main slot-1 slot-2
 *   pnpm --dir adlo run worktree:align -- main slot-1 slot-2 --from slot-1
 *   pnpm --dir adlo run worktree:align -- main slot-1 slot-2 --verify
 *   pnpm --dir adlo run worktree:align -- main slot-1 slot-2 --no-skills-sync
 */
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { closeActiveSessions, parseWorktreePorcelain } from "./worktree-registry.mjs";

export function formatVerifyFailure(output, logPath, maxLines = 40) {
  const tail = output.trim().split(/\r?\n/).filter(Boolean).slice(-maxLines).join("\n");
  return `[worktree:align] main check:repo failed (log: ${logPath})${tail ? `\n${tail}` : ""}`;
}

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "../..");

export function parseArgs(argv) {
  const options = { branches: [], from: null, skipSkillsSync: false, verify: false, help: false };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--") continue;
    if (arg === "--from") {
      options.from = argv[(index += 1)] ?? null;
    } else if (arg === "--no-skills-sync") {
      options.skipSkillsSync = true;
    } else if (arg === "--verify") {
      options.verify = true;
    } else if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else {
      options.branches.push(arg);
    }
  }
  return options;
}

/**
 * Pick the fast-forward source among aligned/stacked branches.
 * `isAncestor(a, b)` checks whether commit a is an ancestor of b.
 */
export function pickSourceBranch(tips, isAncestor, explicitSource = null) {
  const entries = [...tips.entries()];
  if (entries.length === 0) {
    return { error: "no branches selected" };
  }
  if (explicitSource) {
    if (!tips.has(explicitSource)) {
      return {
        error: `--from ${explicitSource} must be one of: ${entries.map(([name]) => name).join(", ")}`,
      };
    }
    const sourceSha = tips.get(explicitSource);
    const blockers = entries.filter(
      ([branch, sha]) => branch !== explicitSource && !isAncestor(sha, sourceSha),
    );
    if (blockers.length > 0) {
      return {
        error: `--from ${explicitSource} is not a descendant of: ${blockers
          .map(([branch, sha]) => `${branch}=${sha.slice(0, 9)}`)
          .join(", ")}`,
      };
    }
    return {
      branch: explicitSource,
      sha: sourceSha,
      alreadyAligned: entries.every(([, sha]) => sha === sourceSha),
    };
  }
  const candidates = entries.filter(([, sha]) =>
    entries.every(([, other]) => isAncestor(other, sha)),
  );
  if (candidates.length === 0) {
    return {
      error: `branch tips diverged: ${entries
        .map(([branch, sha]) => `${branch}=${sha.slice(0, 9)}`)
        .join(
          ", ",
        )}; merge into main with \`pnpm --dir adlo run worktree:merge -- main <slot...> --message-file <file>\` (manual steps: .agents/skills/parallel-branch-development/SKILL.md §5.2), or pass --from <branch> when one tip is an ancestor`,
    };
  }
  const [branch, sha] = candidates[0];
  return {
    branch,
    sha,
    alreadyAligned: new Set(entries.map(([, tip]) => tip)).size === 1,
  };
}

function git(args, cwd = repoRoot) {
  return spawnSync("git", args, { cwd, encoding: "utf8" });
}

function runOrFail(args, cwd, label) {
  const result = spawnSync("git", args, { cwd, encoding: "utf8", stdio: "pipe" });
  if (result.status !== 0) {
    throw new Error(`${label}: git ${args.join(" ")} failed: ${(result.stderr || "").trim()}`);
  }
  const output = `${result.stdout ?? ""}${result.stderr ?? ""}`.trim();
  if (output) console.log(output);
}

function revParse(branch) {
  const result = git(["rev-parse", "--verify", branch]);
  if (result.status !== 0) {
    throw new Error(`cannot resolve branch ${branch}: ${(result.stderr || "").trim()}`);
  }
  return (result.stdout ?? "").trim();
}

function isClean(worktreePath) {
  const result = git(["status", "--porcelain"], worktreePath);
  return result.status === 0 && (result.stdout ?? "").trim() === "";
}

/** 对齐后自动收口：slot 分支记 merged（并入 main），main 记 done。 */
function autoCloseAlignedSessions(branches, byBranch, mainBranch, sha) {
  for (const branch of branches) {
    const worktreePath = byBranch.get(branch);
    if (!worktreePath) continue;
    const status = branch === mainBranch ? "done" : "merged";
    try {
      const closed = closeActiveSessions(worktreePath, {
        branch,
        status,
        mergedInto: mainBranch,
        mergeCommit: sha,
        note: `auto-closed after worktree:align @ ${sha.slice(0, 9)}`,
      });
      for (const entry of closed) {
        console.log(
          `[worktree:align] auto-closed session ${entry.record.session} on ${branch} -> ${status}`,
        );
      }
    } catch (error) {
      console.warn(
        `[worktree:align] WARN session auto-close failed on ${branch}: ${error.message}`,
      );
    }
  }
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    console.log(
      [
        "Usage: node scripts/worktree-align.mjs [--from <branch>] [--verify] [--no-skills-sync] <main> <slot...>",
        "Diverged tips are not auto-merged: follow .agents/skills/parallel-branch-development/SKILL.md §5.2",
        "(merge --no-ff in main, resolve conflicts, gate), then rerun align.",
      ].join("\n"),
    );
    return;
  }
  const listed = git(["worktree", "list", "--porcelain"]);
  if (listed.status !== 0) {
    throw new Error(`git worktree list failed: ${(listed.stderr || "").trim()}`);
  }
  const worktrees = parseWorktreePorcelain(listed.stdout ?? "");
  const byBranch = new Map(
    worktrees.filter((entry) => entry.branch).map((entry) => [entry.branch, entry.path]),
  );
  const branches = options.branches.length > 0 ? options.branches : [...byBranch.keys()];
  if (branches.length === 0) {
    throw new Error("no branches to align");
  }
  for (const branch of branches) {
    if (!byBranch.has(branch)) {
      throw new Error(
        `branch ${branch} has no local worktree (known: ${[...byBranch.keys()].join(", ")})`,
      );
    }
    const worktreePath = byBranch.get(branch);
    if (!isClean(worktreePath)) {
      throw new Error(
        `worktree for ${branch} is not clean: ${worktreePath}; commit or stash first`,
      );
    }
  }

  const tips = new Map(branches.map((branch) => [branch, revParse(branch)]));
  const isAncestor = (ancestor, descendant) =>
    git(["merge-base", "--is-ancestor", ancestor, descendant]).status === 0;
  const chosen = pickSourceBranch(tips, isAncestor, options.from);
  if (chosen.error) {
    throw new Error(chosen.error);
  }

  const mainBranch = branches[0];
  const mainPath = byBranch.get(mainBranch);
  if (revParse(mainBranch) !== chosen.sha) {
    console.log(
      `[worktree:align] merge --ff-only ${chosen.branch} (${chosen.sha.slice(0, 9)}) into ${mainBranch}`,
    );
    runOrFail(["merge", "--ff-only", "--quiet", chosen.branch], mainPath, `merge ${mainBranch}`);
  }
  for (const branch of branches.slice(1)) {
    if (revParse(branch) === chosen.sha) continue;
    const worktreePath = byBranch.get(branch);
    console.log(`[worktree:align] merge --ff-only ${mainBranch} into ${branch}`);
    runOrFail(["merge", "--ff-only", "--quiet", mainBranch], worktreePath, `merge ${branch}`);
  }

  const finalTips = new Map(branches.map((branch) => [branch, revParse(branch)]));
  const drifted = [...finalTips].filter(([, sha]) => sha !== chosen.sha);
  if (drifted.length > 0) {
    throw new Error(
      `alignment verification failed: ${drifted
        .map(([branch, sha]) => `${branch}=${sha.slice(0, 9)}`)
        .join(", ")} != ${chosen.sha.slice(0, 9)}`,
    );
  }
  for (const branch of branches) {
    if (!isClean(byBranch.get(branch))) {
      throw new Error(`worktree for ${branch} is dirty after merge`);
    }
  }
  autoCloseAlignedSessions(branches, byBranch, mainBranch, chosen.sha);
  console.log(`[worktree:align] OK (${branches.join(", ")} @ ${chosen.sha.slice(0, 9)})`);
  const tip = git(["show", "--shortstat", "--oneline", "-1"], mainPath);
  if (tip.status === 0 && (tip.stdout ?? "").trim()) {
    console.log((tip.stdout ?? "").trim());
  }

  for (const [name, args, timeout] of [
    ...(options.skipSkillsSync ? [] : [["skills-worktrees-sync.mjs", ["--check"], 30_000]]),
    ["local-worktrees-sync.mjs", ["--check"], 30_000],
    ["local-worktrees-sync.mjs", ["--audit"], 30_000],
  ]) {
    const label = `${name} ${args.join(" ")}`;
    console.log(`[worktree:align] checking ${label}`);
    const result = spawnSync(process.execPath, [path.join(scriptDir, name), ...args], {
      cwd: repoRoot,
      encoding: "utf8",
      timeout,
      killSignal: "SIGKILL",
    });
    if (result.status === 1 && args.includes("--check")) {
      console.warn(
        `[worktree:align] ${label}: drift/conflict; local content is not merged. Preview/sync explicitly, then rerun.`,
      );
    } else if (result.status !== 0) {
      throw new Error(
        `${label} verification failed (${result.status ?? result.error?.code})${result.error ? `\n${result.error.message}` : result.stderr ? `\n${result.stderr}` : ""}`,
      );
    }
  }
  if (options.verify) {
    const implPath = path.join(mainPath, "adlo");
    console.log(`[worktree:align] verify main (check:repo) in ${implPath}`);
    const gateEnv = { ...process.env };
    for (const key of Object.keys(gateEnv)) {
      if (key.startsWith("GIT_")) delete gateEnv[key];
    }
    // Windows 用 cmd /c 显式启动，避免 `shell: true + args` 的 Node DEP0190 警告。
    const [command, args] =
      process.platform === "win32"
        ? [process.env.ComSpec ?? "cmd.exe", ["/d", "/s", "/c", "pnpm run check:repo"]]
        : ["pnpm", ["run", "check:repo"]];
    const result = spawnSync(command, args, {
      cwd: implPath,
      stdio: "pipe",
      encoding: "utf8",
      env: gateEnv,
    });
    const logDir = path.join(os.tmpdir(), "adl-logs");
    const verifyLog = path.join(logDir, "worktree-align-verify.log");
    fs.mkdirSync(logDir, { recursive: true });
    const output = `${result.stdout ?? ""}${result.stderr ?? ""}${
      result.error ? `\n${result.error.message}` : ""
    }`;
    fs.writeFileSync(verifyLog, output, "utf8");
    if (result.status !== 0) {
      console.error(formatVerifyFailure(output, verifyLog));
      throw new Error("main check:repo failed after alignment");
    }
    console.log(`[worktree:align] verify OK (main check:repo passed; log: ${verifyLog})`);
  }
  console.log(
    "[worktree:align] gate: push:both default waits for main pre-push gate + GitHub CI; " +
      "when merging without pushing, use --verify",
  );
  console.log(`[worktree:align] next: pnpm --dir adlo run push:both -- ${branches.join(" ")}`);
}

const invoked = process.argv[1] ? path.resolve(process.argv[1]) : "";
if (invoked === fileURLToPath(import.meta.url)) {
  try {
    main();
  } catch (error) {
    console.error(`[worktree:align] ${error.message}`);
    process.exit(1);
  }
}
