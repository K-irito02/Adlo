#!/usr/bin/env node
/**
 * vendored crate 源码完整性检查。
 *
 * # 为什么需要它
 *
 * `cargo fmt --all` 会格式化 workspace 里的**所有** crate，包括 vendored 的第三方源码。
 * 而 `cargo fmt` **没有 `--exclude`**（`cargo metadata` 层面就没有这个概念）。
 *
 * vendored 源码必须与上游「逐字可比」，否则升级时无法用新版整体覆盖：diff 里分不清
 * 哪是我们的补丁、哪是 `cargo fmt` 顺手改的格式。2026-12-06 实测：`cargo fmt --all`
 * 之后 `git status crates/fxtranslate` 只剩我自己改的 Cargo.toml 是侥幸，不是机制保证。
 *
 * # 判据
 *
 * 对每个 vendored crate：
 * - 允许改：`Cargo.toml`（lints / features 等下游适配）、`VENDORED.md`（记录来源与补丁）、
 *   `.cargo-config` 之类的构建配置；
 * - 不允许改：`.rs` / `.cpp` / `.h` 等**上游源码**。
 *
 * 只检查**相对本次比对基线**的改动（默认 `HEAD`），所以在 vendored crate 上提交补丁时
 * 需要在该 crate 的 `VENDORED.md` 记录，并把补丁文件登记到下面的 `PATCH_ALLOWED`
 * ——补丁本身应该是极少数、显式记录的改动。
 *
 * 用法：
 *   node scripts/check-vendored-pristine.mjs              # 比 HEAD（pre-commit 口径）
 *   node scripts/check-vendored-pristine.mjs --base main  # 比分支基线
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { createGit, resolveBase, resolveRepoRoot } from "./lib/git-scope.mjs";
import { vendoredCrates } from "./vendored-crates.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = resolveRepoRoot(path.resolve(scriptDir, "../.."));
if (!repoRoot) {
  console.error("[vendored-pristine] not inside a git repo");
  process.exit(1);
}
const git = createGit(repoRoot);

/** 与 crate 无关的适配文件（相对 crate 根）：包元数据、来源记录、crates.io 打包残留。 */
const COMMON_ALLOWED = [
  "Cargo.toml",
  "Cargo.toml.orig",
  "Cargo.lock",
  "VENDORED.md",
  ".cargo-ok",
  ".cargo_vcs_info.json",
];

/**
 * 按 crate 登记的补丁文件（crate 仓库相对路径 → 允许改的 crate 相对路径）。
 *
 * 只登记真实打过补丁的文件：把 `src/lib.rs` 之类的文件名放进全局名单，会让未来新增的
 * 任意 vendored crate 静默豁免同名上游文件。新增补丁时同步更新该 crate 的 `VENDORED.md`。
 */
const PATCH_ALLOWED = {
  // 补丁 3：运行时 CPU 门禁，见 crates/fxtranslate/VENDORED.md。
  "adlo/crates/fxtranslate": ["src/gemm.rs", "src/lib.rs"],
  // 补丁 1–2：外挂 conpty.dll 加载入口，见 crates/rust-pty/VENDORED.md。
  "adlo/crates/rust-pty": ["src/windows/conpty.rs", "src/windows.rs", "src/lib.rs"],
};

/**
 * 是否属于「上游源码」——这些文件被改就说明 fmt/手改动了 vendored 内容。
 *
 * `crate` 是 vendored crate 的仓库相对路径；不传时只认 crate 无关的适配文件。
 */
export function isUpstreamSource(relPath, crate) {
  if (COMMON_ALLOWED.includes(relPath)) {
    return false;
  }
  if (crate && (PATCH_ALLOWED[crate] ?? []).includes(relPath)) {
    return false;
  }
  return /\.(rs|cpp|h|hpp|cc|c|js|mjs|json|md|toml)$/i.test(relPath);
}

/**
 * 某个 git 变更状态是否构成「改了上游源码」。
 *
 * 只认 `M`（内容修改）：
 * - `A`（新增）：首次引入 vendored crate 时源码全是新增，属于「导入原文」；
 * - `D`（删除）：由 review 判断；
 * - 重命名等其它：不在本检查意图内。
 *
 * 2026-12-06 实测踩过坑：初版用 `--name-status` 含 A，把首次入库的
 * 全部 .hpp/.rs 当成被改动误报。
 */
export function isUpstreamModification(statusLetter) {
  return statusLetter === "M";
}

function parseBase(argv) {
  const index = argv.indexOf("--base");
  if (index >= 0 && argv[index + 1]) {
    return argv[index + 1];
  }
  const inline = argv.find((arg) => arg.startsWith("--base="));
  return inline ? inline.slice("--base=".length) : "HEAD";
}

/**
 * 该路径是否已存在于 `base` 的树里。
 *
 * `git cat-file -e <rev>:<path>` 存在则退出 0；不存在抛非零（execFileSync 会 throw），
 * 这里统一收敛成布尔。
 */
function existsInBase(base, file) {
  try {
    git(["cat-file", "-e", `${base}:${file}`]);
    return true;
  } catch {
    return false;
  }
}

/** 列出相对 `base` 改动过的文件（含未跟踪），限定在 vendored crate 内。 */
function changedVendoredFiles(base) {
  const out = new Set();
  for (const crate of vendoredCrates()) {
    // 已跟踪文件的**内容修改**。`--diff-filter=M` 只看 modified：
    // - A（added）：首次引入 vendored crate 时源码全是新增，
    //   这是「导入原文」而不是「改了原文」，不该判为违规；
    // - D/删除同理不是「改动上游源码内容」的问题（会在 review 里看到）。
    const diff = git(["diff", "--name-only", "--diff-filter=M", base, "--", crate]);
    for (const line of diff.split(/\r?\n/)) {
      const rel = line.trim();
      if (rel) {
        out.add(rel);
      }
    }
    // 未跟踪文件：只有**已存在于 base 的上游文件**被重新创建才算改动。
    // vendored crate 首次入库时的大量未跟踪源码属于导入，跳过。
    const untracked = git(["ls-files", "--others", "--exclude-standard", "--", crate]);
    for (const rel of untracked.split(/\r?\n/)) {
      const file = rel.trim();
      if (file && existsInBase(base, file)) {
        out.add(file);
      }
    }
  }
  return [...out];
}

function main() {
  const { base: rawBase } = resolveBase(git, parseBase(process.argv.slice(2)));
  const base = rawBase;
  const crates = vendoredCrates();
  if (crates.length === 0) {
    console.log("[vendored-pristine] 没有登记的 vendored crate，跳过");
    return;
  }

  const problems = [];
  for (const file of changedVendoredFiles(base)) {
    const crate = crates.find((c) => file === c || file.startsWith(`${c}/`));
    if (!crate) {
      continue;
    }
    const rel = file.slice(crate.length + 1);
    if (!isUpstreamSource(rel, crate)) {
      continue;
    }
    problems.push(`${file}（${crate} 的上游源码）`);
  }

  if (problems.length > 0) {
    console.error(`[vendored-pristine] base=${base} 检测到 vendored 上游源码被改动：`);
    for (const problem of problems) {
      console.error(`  - ${problem}`);
    }
    console.error(
      "[vendored-pristine] vendored 源码必须与上游逐字可比，否则无法用新版整体覆盖升级。\n" +
        "  常见原因：跑了 `cargo fmt --all`（它没有 --exclude，会格式化所有 crate）。\n" +
        "  处置：`git checkout -- <上面的文件>` 还原；确实需要打补丁时，在该 crate 的 VENDORED.md\n" +
        "  记录，并把补丁文件加进 scripts/check-vendored-pristine.mjs 的 PATCH_ALLOWED（按 crate 登记）。",
    );
    process.exit(1);
  }
  console.log(`[vendored-pristine] OK (base=${base}, ${crates.length} 个 vendored crate)`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
