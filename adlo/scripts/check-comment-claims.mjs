/**
 * 日常门禁：新增/修改的**代码注释**里出现绝对断言或计数断言时失败。
 *
 * 为什么（2026-11-21 retro）：P4 R1 多轮审查的后半场大量在核「注释说 X、代码是 Y」，
 * 每轮成本 = 4 个子代理 + 全量快照。`review-snapshot` 的 claims 门禁是确认制
 * （勾选后放行），不会在写注释时提醒；这里把同一套启发式提前到 `check:changed`，
 * 让作者当场改措辞或加 `claim-allow` 证据。
 *
 * 用法：
 *   node scripts/check-comment-claims.mjs [--base <ref>] [--verbose]
 *
 * 范围：`git diff -U0 --diff-filter=ACMR <base>` 的新增行 + 未跟踪文件；
 * 只看注释行，`.md` 交给 P5 文档审查。行尾 `// claim-allow: <理由>` 显式放行。
 */
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { changedFiles, createGit, resolveBase, resolveRepoRoot } from "./lib/git-scope.mjs";
import {
  formatClaim,
  parseDiffClaims,
  scanFileClaims,
  splitDiffByFile,
} from "./comment-claims.mjs";
import { isThirdPartySkillPath } from "./third-party-skills.mjs";
import { isVendoredCratePath } from "./vendored-crates.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const implRoot = path.resolve(scriptDir, "..");

// 第三方技能是上游治理内容，不是产品代码；其一致性由 check-agent-dirs 与
// check-context-budget 治理。注释断言门禁只覆盖产品代码，避免上游技能的英文
// 说明性注释会显著增加日常门禁噪声。
//
// vendored crate（见 scripts/vendored-crates.mjs）同理：那部分源码必须与上游
// 逐字可比才能直接覆盖升级，而上游英文注释把绝对化措辞当常规用语，逐条改写会让 fork 不可同步。 claim-allow: 这是对「为何豁免」的说明，不是对代码行为的断言
// vendored 代码的许可/来源由各自 VENDORED.md 记录，我们对其打的补丁仍走正常评审。

function parseArgs(argv) {
  const parsed = { base: null, verbose: false, help: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--base") {
      parsed.base = argv[i + 1] ?? null;
      i += 1;
    } else if (arg.startsWith("--base=")) {
      parsed.base = arg.slice("--base=".length);
    } else if (arg === "--verbose") {
      parsed.verbose = true;
    } else if (arg === "--help" || arg === "-h") {
      parsed.help = true;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return parsed;
}

function readFileBestEffort(repoRoot, file) {
  try {
    return readFileSync(path.join(repoRoot, file), "utf8");
  } catch {
    return null;
  }
}

// vendored 第三方资源（如官方 libghostty-vt 头文件/许可/说明）保持上游原文，
// 其英文绝对化措辞不是第一方代码注释，豁免此门禁。 claim-allow: 上游随包资产，逐字可比由 VENDORED.md 与校验测试维护
function isVendoredResourcePath(relativePath) {
  const normalized = String(relativePath).replace(/\\/g, "/");
  const root = "adlo/src-tauri/resources/libghostty-vt/";
  return normalized.startsWith(root);
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.help) {
    console.log("usage: node scripts/check-comment-claims.mjs [--base <ref>] [--verbose]");
    return;
  }
  const repoRoot = resolveRepoRoot(implRoot);
  if (!repoRoot) {
    console.error("[comment-claims] not inside a git repo");
    process.exit(1);
  }
  const git = createGit(repoRoot);
  const { base } = resolveBase(git, options.base);
  const { tracked: changed, untracked } = changedFiles(git, base);

  const hits = [];
  for (const chunk of splitDiffByFile(git(["diff", "-U0", "--diff-filter=ACMR", base]))) {
    if (
      chunk.file.endsWith(".md") ||
      isThirdPartySkillPath(chunk.file) ||
      isVendoredCratePath(chunk.file) ||
      isVendoredResourcePath(chunk.file)
    ) {
      continue;
    }
    hits.push(...parseDiffClaims(chunk.text, chunk.file, readFileBestEffort(repoRoot, chunk.file)));
  }
  for (const file of untracked) {
    if (
      file.endsWith(".md") ||
      isThirdPartySkillPath(file) ||
      isVendoredCratePath(file) ||
      isVendoredResourcePath(file)
    ) {
      continue;
    }
    const content = readFileBestEffort(repoRoot, file);
    if (content !== null) {
      hits.push(...scanFileClaims(content, file));
    }
  }

  if (options.verbose) {
    console.log(
      `[comment-claims] base=${base} changed=${changed.length} untracked=${untracked.length}`,
    );
  }
  if (hits.length === 0) {
    console.log("[comment-claims] ok");
    return;
  }
  console.error("[comment-claims] 新增注释里有无法从代码直接证明的断言：");
  for (const hit of hits.slice(0, 50)) {
    console.error(`  - ${formatClaim(hit)}`);
  }
  if (hits.length > 50) {
    console.error(`  … 其余 ${hits.length - 50} 条省略`);
  }
  console.error(
    '[comment-claims] 改写为可验证表述（“当前实现…”/“本用例覆盖…”），或在该行加 "claim-allow: <证据>"。',
  );
  process.exit(1);
}

main();
