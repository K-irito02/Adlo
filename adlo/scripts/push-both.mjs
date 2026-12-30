/**
 * 一次推送两个远程（origin + gitee），只让 pre-push 门禁跑一遍。
 *
 * 用法（在 `adlo/` 或仓库根都可以）：
 *   pnpm run push:both -- main slot-1 slot-2           # 默认等 main 的 GitHub CI 结束
 *   pnpm run push:both -- main slot-1 slot-2 --no-watch-ci
 *   pnpm run push:both -- main slot-1 slot-2 --allow-diverged   # 明确同意推送分叉分支
 *
 * CI 等待：默认对包含 main 的推送等 GitHub CI 到终态（成功 0 / 失败 1 / 读取超时 2）；
 * `--watch-ci` 仍接受为兼容别名，`--no-watch-ci` 显式跳过（CI 结果仍可用 `pnpm run ci:status` 查）。
 *
 * 为什么（2026-11-21 retro）：两个 remote 各自触发一次 pre-push，`check:repo` 与
 * `check:fast` 等门禁会在同一条提交上重复跑（首推约 5 分钟）。这里先按正常流程推
 * 第一个远程（钩子照常执行），成功后第二个远程用 `--no-verify`：两次推送的是
 * 同一批 SHA，门禁结论对第二个远程同样成立。最后用 `ls-remote` 校验两端 SHA。
 *
 * 为什么（2026-12-13 retro）：发版后本地 main 通常落后 Gitee 的 `latest.json` 提交，
 * 旧实现会先跑完全部门禁再被 Gitee 拒绝。现在推之前先用 `ls-remote` 判断落后 / 分叉，
 * 命中就立刻退出并打印对齐命令；两端都已最新时直接返回，不跑门禁。
 *
 * 需要单独远程的钩子行为时继续用 `git push <remote> <branch>`，不要用本脚本。
 *
 * 为什么（2026-12-14 retro）：pre-push 门禁的输出原先随 `stdio: inherit` 全量回显
 * （约 890 行），把会话上下文灌满。现在捕获后只回显尾部并在 `%TEMP%\adl-logs\` 落盘全文。
 */
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { closeActiveSessions, listWorktrees } from "./worktree-registry.mjs";

const REMOTES = ["origin", "gitee"];
export const BACKLOG_WARNING_THRESHOLD = 20;

/** 待推提交积压提示：把「一次推 54 个提交导致 pre-push 跑十几分钟」提前显式告知。 */
export function formatBacklogWarning(
  count,
  branch = "main",
  remote = "origin",
  threshold = BACKLOG_WARNING_THRESHOLD,
) {
  if (!Number.isFinite(count) || count <= threshold) {
    return null;
  }
  return (
    `[push:both] note: ${count} unpushed commits on ${branch} since ${remote}/${branch}; ` +
    "pre-push gate may take several minutes (push after each merge to keep the validated range small)."
  );
}

/** 剥离 git hook 注入的仓库环境变量，避免子进程操作真实仓库的另一种布局。 */
const CLEAN_ENV = { ...process.env };
delete CLEAN_ENV.GIT_DIR;
delete CLEAN_ENV.GIT_WORK_TREE;
delete CLEAN_ENV.GIT_INDEX_FILE;
delete CLEAN_ENV.GIT_PREFIX;

function git(args, options = {}) {
  return spawnSync("git", args, {
    encoding: "utf8",
    env: CLEAN_ENV,
    ...options,
  });
}

function capture(args, cwd) {
  const result = git(args, { cwd });
  if (result.status !== 0) {
    throw new Error(`git ${args.join(" ")} failed: ${result.stderr ?? ""}`);
  }
  return (result.stdout ?? "").trim();
}

/** 远程分支当前指向；网络失败时返回 error 而不是抛异常，调用方按警告继续推。 */
function remoteTip(run, repoRoot, remote, branch) {
  const result = run(["ls-remote", "--heads", remote, `refs/heads/${branch}`], { cwd: repoRoot });
  if (result.status !== 0) {
    return { sha: null, error: (result.stderr ?? "").trim() || `exit ${result.status}` };
  }
  const line = (result.stdout ?? "")
    .split(/\r?\n/)
    .find((row) => row.endsWith(`refs/heads/${branch}`));
  return { sha: line ? line.split(/\s+/)[0] : null, error: null };
}

/**
 * 逐远程、逐分支判位置。
 *
 * 参数语义容易搞反，因此这里只用一种说法：`remoteIsAncestor` = 远程提交是本地祖先
 * （本地领先，可直接推），`localIsAncestor` = 本地提交是远程祖先（本地落后，要先 merge）。
 * 2026-12-13 首次实现把两个实参顺序写反，落后分支被报成领先；`inspectRemotes` 的
 * 注入式用例就是为这一层接线兜底的。
 */
export function inspectRemotes({ repoRoot, targets, shas, run = git }) {
  const checks = [];
  let incomplete = false;
  for (const remote of REMOTES) {
    for (const branch of targets) {
      const localSha = shas.get(branch);
      const tip = remoteTip(run, repoRoot, remote, branch);
      if (tip.error) {
        console.warn(`[push:both] could not inspect ${remote}/${branch}: ${tip.error}`);
        incomplete = true;
        continue;
      }
      const ancestor = (ancestorSha, descendantSha) =>
        run(["merge-base", "--is-ancestor", ancestorSha, descendantSha], { cwd: repoRoot })
          .status === 0;
      checks.push({
        remote,
        branch,
        localSha,
        remoteSha: tip.sha,
        state: classifyRemoteState({
          localSha,
          remoteSha: tip.sha,
          remoteIsAncestor: Boolean(tip.sha) && ancestor(tip.sha, localSha),
          localIsAncestor: Boolean(tip.sha) && ancestor(localSha, tip.sha),
        }),
      });
    }
  }
  return { checks, incomplete };
}

/** 把逐项结果归成三类结论；纯函数，便于对「落后 / 分叉 / 已最新」三个分支做用例。 */
export function summarizeRemoteChecks(checks) {
  return {
    behind: checks.filter((check) => check.state === "behind"),
    diverged: checks.filter((check) => check.state === "diverged"),
    allSame: checks.length > 0 && checks.every((check) => check.state === "same"),
  };
}

/** 打印结论并决定是否继续；返回 false 表示没有可推内容（门禁也没跑）。 */
function checkRemotesMain(repoRoot, targets, shas) {
  const { checks, incomplete } = inspectRemotes({ repoRoot, targets, shas });
  const { behind, diverged, allSame } = summarizeRemoteChecks(checks);
  const short = (sha) => (sha ?? "(missing)").slice(0, 9);
  if (behind.length > 0) {
    for (const check of behind) {
      console.error(
        `[push:both] ${check.remote}/${check.branch} is ahead of local ` +
          `(remote ${short(check.remoteSha)}, local ${short(check.localSha)})`,
      );
    }
    console.error(
      "[push:both] 先对齐再推：`git fetch <remote> && git merge <remote>/<branch>`" +
        "（releases 只把 latest.json 提交到 Gitee，本地通常落后一个提交）。门禁未跑。",
    );
    process.exit(1);
  }
  if (diverged.length > 0) {
    for (const check of diverged) {
      console.error(
        `[push:both] ${check.remote}/${check.branch} diverged ` +
          `(remote ${short(check.remoteSha)}, local ${short(check.localSha)})`,
      );
    }
    console.error("[push:both] 分叉需先 merge / rebase 再推；本脚本不做 force push。门禁未跑。");
    process.exit(1);
  }
  if (!incomplete && allSame) {
    console.log("[push:both] 两端都已在目标提交上，无需推送（门禁未跑）");
    return false;
  }
  const originAhead = checks.find(
    (check) => check.remote === "origin" && check.remoteSha && check.state !== "same",
  );
  if (originAhead) {
    const counted = git(
      ["rev-list", "--count", `${originAhead.remoteSha}..${originAhead.localSha}`],
      { cwd: repoRoot },
    );
    const warning = formatBacklogWarning(
      Number((counted.stdout ?? "").trim()),
      originAhead.branch,
      originAhead.remote,
    );
    if (warning) console.log(warning);
  }
  return true;
}

function currentBranch(repoRoot) {
  const branch = capture(["rev-parse", "--abbrev-ref", "HEAD"], repoRoot);
  if (!branch || branch === "HEAD") {
    throw new Error("detached HEAD：请显式传分支名，例如 `pnpm run push:both -- main`");
  }
  return branch;
}

/** `pnpm run <script> -- <args>` 会把分隔符原样传入；忽略它。 */
export function parseTargets(argv) {
  return argv.filter(
    (arg) =>
      arg !== "--" &&
      arg !== "--help" &&
      arg !== "-h" &&
      arg !== "--allow-diverged" &&
      arg !== "--watch-ci" &&
      arg !== "--no-watch-ci",
  );
}

/** 推送 main 时默认等待 GitHub CI 到终态；`--no-watch-ci` 显式跳过。 */
export function shouldWatchCi(argv, targets) {
  if (argv.includes("--no-watch-ci")) return false;
  if (argv.includes("--watch-ci")) return true;
  return targets.includes("main");
}

/**
 * 目标分支必须解析到同一提交。
 *
 * 为什么（2026-12-10 实测）：先用 `--ff-only` 对齐三树 → 合并/修门禁时又在 main 上多了
 * 一个提交 → 必须重新对齐才能推。分叉推送不会报错，只会让三个远程分支悄悄错位。
 * 返回 null 表示已对齐，否则返回一句可读的差异描述。
 */
export function assertAligned(shas) {
  const unique = new Set(shas.values());
  if (unique.size <= 1) {
    return null;
  }
  const detail = [...shas].map(([branch, sha]) => `${branch}=${sha.slice(0, 9)}`).join(", ");
  return `branch tips differ: ${detail}`;
}

/**
 * 本地分支相对某个远程分支的位置。
 *
 * 为什么（2026-12-13 retro）：`release:publish` 只把 `release/latest.json` 提交到 Gitee，
 * 本地 main 因此落后该提交一版。旧实现先推 origin（跑完整 pre-push 门禁，约 170 s），
 * 再在 Gitee 上被 `fetch first` 拒绝；对齐后重推又要跑一遍门禁。这里把
 * 「落后/分叉」提前判出来，门禁一次都不必跑。
 */
export function classifyRemoteState({ localSha, remoteSha, remoteIsAncestor, localIsAncestor }) {
  if (!remoteSha) return "missing"; // 远程还没有这个分支，推送即创建
  if (remoteSha === localSha) return "same";
  if (remoteIsAncestor) return "ahead"; // 远程是本地祖先：可 fast-forward
  if (localIsAncestor) return "behind"; // 本地是远程祖先：先 merge 远程
  return "diverged";
}

/**
 * 尾行摘要：门禁输出动辄数百行，整段回显会把会话上下文灌满。
 *
 * 为什么（2026-12-14 retro）：发 v0.1.6 时 `push:both` 那一次调用是全轮最大的单次
 * 上下文注入（约 890 行 / 62 k input token）。这里保留行数与尾部，全文落盘备查。
 */
export function summarizePushOutput(text, { tailLines = 25 } = {}) {
  const lines = String(text ?? "")
    .replace(/\r\n/g, "\n")
    .split("\n");
  while (lines.length > 0 && lines[lines.length - 1].trim() === "") lines.pop();
  return { totalLines: lines.length, tail: lines.slice(Math.max(0, lines.length - tailLines)) };
}

/** 落盘完整输出（git push 与 pre-push 门禁都写在里面），回显尾行。 */
function reportPushOutput(label, result) {
  const text = `${result.stdout ?? ""}\n${result.stderr ?? ""}`;
  const { totalLines, tail } = summarizePushOutput(text);
  const stamp = new Date().toISOString().replace(/[:.]/g, "-");
  const logPath = path.join(tmpdir(), "adl-logs", `push-both-${stamp}.log`);
  try {
    mkdirSync(path.dirname(logPath), { recursive: true });
    writeFileSync(logPath, `${label}\nexit=${result.status}\n\n${text}`, "utf8");
  } catch {
    // 落盘失败不阻塞推送：尾行仍会回显。
  }
  console.log(
    `[push:both] ${label}: exit=${result.status}, ${totalLines} lines, full log ${logPath}`,
  );
  if (totalLines > 0) {
    console.log(`[push:both] --- tail ${tail.length}/${totalLines} ---`);
    console.log(tail.join("\n"));
    console.log("[push:both] --- end tail ---");
  }
}

/** 推送成功后自动收口各目标分支的活动会话登记（对应工作树已推到远端）。 */
function autoClosePushedSessions(repoRoot, targets, shas) {
  try {
    const byBranch = new Map(
      listWorktrees(repoRoot)
        .filter((entry) => entry.branch)
        .map((entry) => [entry.branch, entry.path]),
    );
    for (const branch of targets) {
      const worktreePath = byBranch.get(branch);
      if (!worktreePath) continue;
      const sha = shas.get(branch) ?? "";
      const closed = closeActiveSessions(worktreePath, {
        branch,
        status: "done",
        note: `auto-closed after push:both @ ${sha.slice(0, 9)}`,
      });
      for (const entry of closed) {
        console.log(`[push:both] auto-closed session ${entry.record.session} on ${branch} -> done`);
      }
    }
  } catch (error) {
    console.warn(`[push:both] WARN session auto-close failed: ${error.message}`);
  }
}

function main() {
  const argv = process.argv.slice(2);
  if (argv.includes("--help") || argv.includes("-h")) {
    console.log(
      "Usage: node scripts/push-both.mjs [main] [slot-1] [slot-2] [--no-watch-ci] [--allow-diverged]",
    );
    return;
  }
  const allowDiverged = argv.includes("--allow-diverged");
  const branches = parseTargets(argv);
  const implRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
  const repoRoot = capture(["rev-parse", "--show-toplevel"], implRoot);
  const targets = branches.length > 0 ? branches : [currentBranch(repoRoot)];

  const shas = new Map(
    targets.map((branch) => [branch, capture(["rev-parse", "--verify", branch], repoRoot)]),
  );
  const misaligned = assertAligned(shas);
  if (misaligned && !allowDiverged) {
    console.error(`[push:both] ${misaligned}`);
    console.error(
      "[push:both] 所有目标分支必须指向同一提交：先在各自工作树 `git merge --ff-only main`，" +
        "或加 --allow-diverged 明确同意推送分叉。",
    );
    process.exit(1);
  }
  if (misaligned) {
    console.warn(`[push:both] WARNING: pushing diverged branches (${misaligned})`);
  }

  if (!checkRemotesMain(repoRoot, targets, shas)) return;

  REMOTES.forEach((remote, index) => {
    const args = ["push"];
    if (index > 0) {
      // 同一批 SHA 已在第一个远程过门禁；避免重复执行 check:repo 与 check:fast 等门禁。
      args.push("--no-verify");
    }
    args.push(remote, ...targets);
    console.log(`[push:both] git ${args.join(" ")}`);
    // stdin 继续继承（凭据提示仍可交互），stdout/stderr 捕获后只回显尾行。
    const result = git(args, { cwd: repoRoot, stdio: ["inherit", "pipe", "pipe"] });
    reportPushOutput(`${remote} ${targets.join(" ")}`, result);
    if (result.status !== 0) {
      process.exit(result.status ?? 1);
    }
  });

  const expected = shas;
  let failed = false;
  for (const remote of REMOTES) {
    const out = capture(["ls-remote", "--heads", remote, ...targets], repoRoot);
    for (const branch of targets) {
      const line = out.split(/\r?\n/).find((row) => row.endsWith(`refs/heads/${branch}`));
      const remoteSha = line?.split(/\s+/)[0] ?? "(missing)";
      const localSha = expected.get(branch);
      const ok = remoteSha === localSha;
      console.log(
        `[push:both] ${remote} ${branch}: ${remoteSha}${ok ? "" : ` != local ${localSha}`}`,
      );
      failed ||= !ok;
    }
  }
  if (failed) {
    process.exit(1);
  }
  autoClosePushedSessions(repoRoot, targets, shas);
  if (shouldWatchCi(argv, targets)) {
    const targetSha = shas.get(targets[0]);
    const branch = targets.includes("main") ? "main" : null;
    const args = [
      path.join(path.dirname(fileURLToPath(import.meta.url)), "ci-status.mjs"),
      "--watch",
      "--sha",
      targetSha,
    ];
    if (branch) args.push("--branch", branch);
    console.log(
      `[push:both] waiting for GitHub CI on ${targetSha.slice(0, 9)}${branch ? ` (${branch})` : ""}...`,
    );
    const watch = spawnSync(process.execPath, args, {
      cwd: repoRoot,
      stdio: "inherit",
      env: CLEAN_ENV,
    });
    if (watch.status !== 0) {
      process.exit(watch.status ?? 1);
    }
  }
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
