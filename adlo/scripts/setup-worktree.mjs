/**
 * 工作树一次性初始化：git hooks + CodeGraph 索引 + 第三方技能恢复 + 媒体仓 junction。
 *
 * 用法（任意工作树、任意槽位）：
 *   pnpm --dir adlo run setup:worktree
 *
 * - hooks：`core.hooksPath=.husky` 是**仓库级**配置，一处执行即可覆盖所有工作树。
 * - CodeGraph：索引落在 `adlo/.codegraph/`（已 gitignore），**每个工作树各建一份**
 *   （索引内容跟随该工作树的分支与文件，不能跨工作树共用）。
 * - 第三方技能：`.agents/skills/` 里的第三方技能不入库（见 .gitignore），新克隆
 *   按 `.agents/.skill-lock.json` 从各自上游恢复；已有目录时跳过。
 * - 媒体仓技能：真源在独立仓 `MediaWorkspace`，本仓用 junction 引用（不复制实体）。
 */
import { spawnSync } from "node:child_process";
import { existsSync, lstatSync, mkdirSync, readlinkSync, rmSync, symlinkSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { codegraphIndexState } from "./codegraph-index.mjs";

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { stdio: "inherit", ...options });
  return result.status === 0;
}

function capture(command, args, cwd) {
  const result = spawnSync(command, args, { cwd, encoding: "utf8" });
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(" ")} failed: ${result.stderr ?? ""}`);
  }
  return (result.stdout ?? "").trim();
}

const implRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = capture("git", ["rev-parse", "--show-toplevel"], implRoot);

// 1) git hooks（仓库级，幂等）。Husky 钩子提交在 `.husky/`，工作树共享。
//    根 package.json 的 prepare 会安装 Husky 并把 hooksPath 指到 `.husky`；
//    这里只做幂等兜底。
//    `git config --get` 在未设置时退出码为 1，不能按失败处理。
const hooksProbe = spawnSync("git", ["config", "--get", "core.hooksPath"], {
  cwd: repoRoot,
  encoding: "utf8",
});
const currentHooks = hooksProbe.status === 0 ? (hooksProbe.stdout ?? "").trim() : "";
if (currentHooks === ".husky") {
  console.log("[setup] git hooks already enabled (core.hooksPath=.husky)");
} else {
  run("git", ["config", "core.hooksPath", ".husky"], { cwd: repoRoot });
  console.log("[setup] git hooks enabled: core.hooksPath=.husky");
}

// 1b) 根钩子依赖（husky + lint-staged）缺失时安装一次；prepare 会同步 hooksPath。
if (!existsSync(path.join(repoRoot, "node_modules/lint-staged"))) {
  console.log("[setup] installing root hook dependencies (husky + lint-staged)...");
  if (!run("pnpm", ["--dir", repoRoot, "install"], { cwd: repoRoot, shell: true })) {
    console.warn("[setup] root hook dependencies install failed; run `pnpm install` at repo root.");
  }
}

// 2) CodeGraph 索引（工作树级；缺失时 init，已有但过期时 sync）
// Windows 上 `codegraph` 是 npm 的 .cmd 垫片；当前实现经 shell 调用以解析它。
const indexDir = path.join(implRoot, ".codegraph");
const probe = spawnSync("codegraph --version", { shell: true, encoding: "utf8" });
if (probe.status !== 0) {
  console.warn(
    "[setup] codegraph CLI not found; skipped indexing. Install @colbymchenry/codegraph, then rerun.",
  );
} else if (!existsSync(indexDir)) {
  console.log("[setup] building CodeGraph index for this worktree (first run can take minutes)...");
  const init = spawnSync("codegraph init", { cwd: implRoot, shell: true, stdio: "inherit" });
  console.log(
    init.status === 0
      ? "[setup] CodeGraph index ready"
      : "[setup] codegraph init failed; continuing without index",
  );
} else {
  const state = codegraphIndexState(implRoot);
  if (state.state === "ok") {
    console.log("[setup] CodeGraph index up to date (adlo/.codegraph)");
  } else {
    console.log(
      `[setup] CodeGraph index ${state.state} (${state.reason}); syncing adlo/.codegraph...`,
    );
    const sync = spawnSync("codegraph sync", { cwd: implRoot, shell: true, stdio: "inherit" });
    console.log(
      sync.status === 0
        ? "[setup] CodeGraph index synced"
        : "[setup] codegraph sync failed; continuing with existing index",
    );
  }
}

// 3) 第三方技能（工作树级，幂等）
//    `.gitignore` 只把项目自建技能留在远程；第三方技能按 lock 从上游恢复。
//    全部就位时 restore 只打印一行、不联网，因此日常新建工作树是零成本。
if (process.env.ADL_SKIP_SKILLS_RESTORE === "1") {
  console.log("[setup] skip third-party skill restore (ADL_SKIP_SKILLS_RESTORE=1)");
} else {
  const restore = spawnSync(process.execPath, ["scripts/skills-sync.mjs", "restore"], {
    cwd: implRoot,
    stdio: "inherit",
  });
  if (restore.status !== 0) {
    console.warn(
      "[setup] third-party skill restore failed; run `pnpm --dir adlo run skills:restore` when online.",
    );
  }
}

// 4) 媒体仓技能 junction（工作树级，幂等）
//    媒体类技能（video-shotcraft 等）的真源在独立仓 MediaWorkspace，
//    本仓用 junction 引用，不复制实体（避免每棵树各存 55MB）。
//    用 junction 而非符号链接：git 把符号链接当文件跟踪，且 core.symlinks=false 时
//    新克隆得到的是普通文本文件、技能无法加载；junction 被 git 当目录，天然不入库。
const MEDIA_REPO = process.env.ADL_MEDIA_REPO ?? "E:\\AI-DIGITAL-LIFE\\MediaWorkspace";
const MEDIA_SKILLS = [
  { name: "video-shotcraft", source: path.join(MEDIA_REPO, "skills", "video-shotcraft") },
];
const SKILL_DIRS = [".agents/skills", ".opencode/skills", ".trae/skills"];

function ensureJunction(linkPath, target) {
  if (existsSync(target)) {
    const stat = lstatSync(linkPath, { throwIfNoEntry: false });
    if (stat?.isSymbolicLink()) {
      const current = readlinkSync(linkPath);
      if (path.resolve(current) === path.resolve(target)) {
        return "ok";
      }
      rmSync(linkPath, { force: true });
    } else if (stat) {
      rmSync(linkPath, { recursive: true, force: true });
    }
  }
  mkdirSync(path.dirname(linkPath), { recursive: true });
  symlinkSync(target, linkPath, "junction");
  return "created";
}

if (!existsSync(MEDIA_REPO)) {
  console.warn(`[setup] media repo not found at ${MEDIA_REPO}; skipped media skill junctions.`);
} else {
  for (const { name, source } of MEDIA_SKILLS) {
    if (!existsSync(path.join(source, "SKILL.md"))) {
      console.warn(`[setup] media skill '${name}' missing under ${source}; skipped.`);
      continue;
    }
    const results = [];
    for (const dir of SKILL_DIRS) {
      const linkPath = path.join(repoRoot, dir, name);
      try {
        results.push(`${dir}:${ensureJunction(linkPath, source)}`);
      } catch (error) {
        console.warn(`[setup] failed to link ${linkPath}: ${error.message}`);
      }
    }
    console.log(`[setup] media skill '${name}' junctions -> ${results.join(", ")}`);
  }
}
