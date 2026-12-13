/**
 * 一次推送两个远程（origin + gitee），只让 pre-push 门禁跑一遍。
 *
 * 用法（在 `adlo/` 或仓库根都可以）：
 *   pnpm run push:both -- main slot-1 slot-2
 *   pnpm run push:both              # 只推当前分支
 *   pnpm run push:both -- main slot-1 --allow-diverged   # 明确同意推送分叉分支
 *
 * 为什么（2026-11-21 retro）：两个 remote 各自触发一次 pre-push，`check:repo` +
 * `check:changed` 会在同一条提交上重复跑（首推约 5 分钟）。这里先按正常流程推
 * 第一个远程（钩子照常执行），成功后第二个远程用 `--no-verify`：两次推送的是
 * 同一批 SHA，门禁结论对第二个远程同样成立。最后用 `ls-remote` 校验两端 SHA。
 *
 * 为什么（2026-12-13 retro）：发版后本地 main 通常落后 Gitee 的 `latest.json` 提交，
 * 旧实现会先跑完全部门禁再被 Gitee 拒绝。现在推之前先用 `ls-remote` 判断落后 / 分叉，
 * 命中就立刻退出并打印对齐命令；两端都已最新时直接返回，不跑门禁。
 *
 * 需要单独远程的钩子行为时继续用 `git push <remote> <branch>`，不要用本脚本。
 */
import { spawnSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REMOTES = ["origin", "gitee"];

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
function remoteTip(repoRoot, remote, branch) {
  const result = git(["ls-remote", "--heads", remote, `refs/heads/${branch}`], { cwd: repoRoot });
  if (result.status !== 0) {
    return { sha: null, error: (result.stderr ?? "").trim() || `exit ${result.status}` };
  }
  const line = (result.stdout ?? "")
    .split(/\r?\n/)
    .find((row) => row.endsWith(`refs/heads/${branch}`));
  return { sha: line ? line.split(/\s+/)[0] : null, error: null };
}

function isAncestor(repoRoot, ancestor, descendant) {
  return git(["merge-base", "--is-ancestor", ancestor, descendant], { cwd: repoRoot }).status === 0;
}

/** 推之前逐远程核对：落后/分叉立刻停，不跑门禁；两端都已最新则直接返回。 */
function checkRemotes(repoRoot, targets, shas) {
  const checks = [];
  let incomplete = false;
  for (const remote of REMOTES) {
    for (const branch of targets) {
      const localSha = shas.get(branch);
      const tip = remoteTip(repoRoot, remote, branch);
      if (tip.error) {
        console.warn(`[push:both] could not inspect ${remote}/${branch}: ${tip.error}`);
        incomplete = true;
        continue;
      }
      checks.push({
        remote,
        branch,
        localSha,
        remoteSha: tip.sha,
        state: classifyRemoteState({
          localSha,
          remoteSha: tip.sha,
          remoteIsAncestor: Boolean(tip.sha) && isAncestor(repoRoot, localSha, tip.sha),
          localIsAncestor: Boolean(tip.sha) && isAncestor(repoRoot, tip.sha, localSha),
        }),
      });
    }
  }

  const short = (sha) => (sha ?? "(missing)").slice(0, 9);
  const behind = checks.filter((check) => check.state === "behind");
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
  const diverged = checks.filter((check) => check.state === "diverged");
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
  if (!incomplete && checks.length > 0 && checks.every((check) => check.state === "same")) {
    console.log("[push:both] 两端都已在目标提交上，无需推送（门禁未跑）");
    return false;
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
  return argv.filter((arg) => arg !== "--" && arg !== "--allow-diverged");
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

function main() {
  const argv = process.argv.slice(2);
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

  if (!checkRemotes(repoRoot, targets, shas)) return;

  REMOTES.forEach((remote, index) => {
    const args = ["push"];
    if (index > 0) {
      // 同一批 SHA 已在第一个远程过门禁；避免重复执行 check:repo + check:changed。
      args.push("--no-verify");
    }
    args.push(remote, ...targets);
    console.log(`[push:both] git ${args.join(" ")}`);
    const result = git(args, { cwd: repoRoot, stdio: "inherit" });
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
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
