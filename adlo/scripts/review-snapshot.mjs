/**
 * 审查快照生成器（root-cause-to-close P4 用）。
 *
 * 一条命令完成：解析 base → `git add -N` 未跟踪文件 → 每文件写 diff 快照 →
 * 写 changed-files / commits 清单。取代手工拼 `git diff` 的三种典型事故：
 * - `--output` 写在 `--` 之后会被当成 pathspec（不写文件、整段 diff 进 stdout）；
 * - 未跟踪文件不进 `git diff`（漏审新文件）；
 * - 空 diff 静默通过。
 *
 * 用法：
 *   node scripts/review-snapshot.mjs [--base <ref>] [--out <dir>] [--phase r1|r2] [--rev <N>]
 *     [--allow-untracked] [--allow-claims] [--allow-empty-scopes] [--exclude-generated] [--include-docs]
 * 默认 base = merge-base(origin/HEAD, HEAD)，无远端时 HEAD；out = 仓库根 .review-diffs。
 * 快照按阶段命名：`<safe>-<phase>-rev<N>.diff`，清单 `manifest-<phase>-rev<N>.md`；
 * 同一文件的新鲜度只比较本阶段最新 rev（门控同步如此），历史 rev 无需重生。
 * `--exclude-generated` 不给生成物写 diff（仍列进 changed-files 与 manifest），
 * 用于动辄数 MB 的生成数据；生成物由对应生成器与漂移门禁负责。
 * 默认排除文档（`docs/**`、根治理文档、`.agents|.opencode|.trae/**`）：P4 只审代码，
 * 文档事实与措辞由 P5 统一同步；确需一并审查时传 `--include-docs`。
 *
 * 未跟踪的纯数字名 / `.tmp/.log/.out/.bak` 会被拒绝（审查子代理临时产物）。
 * 新增注释里的绝对断言必须先在 claims-ack-<phase>-rev<N>.md 逐条标 [x]，否则退出码为 1。
 * 新增/改名的 JS·TS 与 Rust 用例先在 tests-ack-<phase>-rev<N>.md 写清「删掉哪一行修复会让它变红」，
 * 否则退出码为 1（`--allow-tests` 只在用例确已做过删除性推演时放行）。
 */
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { findLatestProgressFile, hasP3P4Approval } from "./check-review-gate.mjs";
import { parseDiffClaims } from "./comment-claims.mjs";
import { ROOT_DOC_FILES } from "./root-docs.mjs";
import { buildReviewState, writeReviewState } from "./lib/review-state.mjs";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..", "..");

function git(args) {
  const result = spawnSync("git", args, { cwd: repoRoot, encoding: "utf8" });
  if (result.status !== 0) {
    throw new Error(`git ${args.join(" ")} failed: ${(result.stderr || "").trim()}`);
  }
  return (result.stdout || "").trim();
}

function splitLines(text) {
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
}

function scopesMetaPath(outDir) {
  return path.join(outDir, "scopes.meta.json");
}

function writeScopesMeta(outDir) {
  fs.writeFileSync(
    scopesMetaPath(outDir),
    `${JSON.stringify(
      {
        sessionId: process.env.OPENCODE_SESSION_ID || null,
        updatedAt: new Date().toISOString(),
      },
      null,
      2,
    )}\n`,
    "utf8",
  );
}

/** 自动复用 outDir/scopes.json 时，拒绝其它会话留下的残留 scopes。 */
export function resolveAutoScopesFile(outDir, root = repoRoot, env = process.env) {
  const outScopes = path.join(outDir, "scopes.json");
  if (fs.existsSync(outScopes)) {
    const sessionId = env.OPENCODE_SESSION_ID || null;
    let owned = !sessionId;
    if (sessionId && fs.existsSync(scopesMetaPath(outDir))) {
      try {
        const meta = JSON.parse(fs.readFileSync(scopesMetaPath(outDir), "utf8"));
        owned = meta?.sessionId === sessionId;
      } catch {
        owned = false;
      }
    }
    if (owned) {
      return outScopes;
    }
    console.warn(
      `[review-snapshot] ignoring stale ${path.relative(root, outScopes)} not owned by the current session; pass --scopes explicitly to override`,
    );
  }
  const repoScopes = path.join(root, ".review-scopes.json");
  return fs.existsSync(repoScopes) ? repoScopes : null;
}

/** 文件名 → Windows/POSIX 安全快照名（保持可读：只替换分隔符与保留字符）。 */
export function safeSnapshotName(file) {
  return file.replace(/[\\/:*?"<>|]/g, "_");
}

/** 生成物：`*.generated.ts` / `*.generated.css` 与 `generated/` 目录。 */
export function isGeneratedArtifact(file) {
  const normalized = file.replace(/\\/g, "/");
  return (
    /\.generated\.(?:ts|tsx|js|jsx|css)$/i.test(normalized) ||
    /(?:^|\/)generated\//i.test(normalized)
  );
}

/**
 * 单文件归属匹配：精确路径、`dir/**` 前缀、或含 `*` 的简单 glob。
 * 用途见 `--scopes`：每个文件只应属于一个审查 scope。
 */
export function matchesScopePattern(file, pattern) {
  const f = file.replace(/\\/g, "/");
  const p = pattern.replace(/\\/g, "/");
  if (p.endsWith("/**")) {
    const prefix = p.slice(0, -2);
    return f === prefix.slice(0, -1) || f.startsWith(prefix);
  }
  if (p.includes("*")) {
    const escaped = p
      .split("**")
      .map((segment) =>
        segment
          .split("*")
          .map((part) => part.replace(/[.+?^${}()|[\]\\]/g, "\\$&"))
          .join("[^/]*"),
      )
      .join(".*");
    return new RegExp(`^${escaped}$`).test(f);
  }
  return f === p;
}

/**
 * 解析 `--scopes`：已存在的路径优先按 JSON 文件读取，否则按内联 JSON 解析。JSON 形状：
 *   { "<scope>": ["path/exact.ts", "path/dir/**", "path/*.rs"], ... }
 */
/** True when an explicit `--scopes` argument points at the snapshot-owned `outDir/scopes.json`. */
export function scopesInputTargetsSnapshotScopesFile(value, outDir, root = repoRoot) {
  if (!value) return false;
  const trimmed = String(value).trim();
  if (!trimmed || trimmed.startsWith("{")) return false;
  return path.resolve(root, trimmed) === path.resolve(outDir, "scopes.json");
}

export function parseScopesInput(value, root = repoRoot) {
  const trimmed = value.trim();
  const scopesPath = path.resolve(root, trimmed);
  let text = trimmed;
  if (fs.existsSync(scopesPath)) {
    try {
      text = fs.readFileSync(scopesPath, "utf8");
    } catch (error) {
      throw new Error(`failed to read --scopes ${scopesPath}: ${error.message}`);
    }
  }

  let scopeMap;
  try {
    scopeMap = JSON.parse(text);
  } catch (error) {
    throw new Error(`invalid --scopes JSON: ${error.message}`);
  }
  if (!scopeMap || typeof scopeMap !== "object" || Array.isArray(scopeMap)) {
    throw new Error("--scopes must be a JSON object mapping scope → paths");
  }
  return scopeMap;
}

/**
 * 从 scope map 构建归属表。返回每个 scope 命中的文件、重复归属（同一文件命中多个
 * scope）与未归属文件。重复归属必须阻断：两个子代理会重复审同一行并互相触发复审。
 */
export function buildScopeOwnership(files, scopeMap) {
  const entries = [];
  const owners = new Map();
  for (const [scope, patterns] of Object.entries(scopeMap)) {
    if (!Array.isArray(patterns) || patterns.some((pattern) => typeof pattern !== "string")) {
      throw new Error(`scope "${scope}" must be an array of path strings`);
    }
    const matched = files.filter((file) =>
      patterns.some((pattern) => matchesScopePattern(file, pattern)),
    );
    entries.push({ scope, files: matched });
    for (const file of matched) {
      owners.set(file, [...(owners.get(file) ?? []), scope]);
    }
  }
  const duplicates = [...owners.entries()]
    .filter(([, scopes]) => scopes.length > 1)
    .map(([file, scopes]) => ({ file, scopes }));
  const unowned = files.filter((file) => !owners.has(file));
  return { entries, duplicates, unowned };
}

/**
 * 内置默认 scope 映射（无 --scopes / scopes.json / .review-scopes.json 时使用）。
 * 按对象顺序优先匹配：前面的专用 scope 覆盖后面较宽的兜底 scope；
 * 默认模式不做重复归属校验，也不要求每个 scope 都命中文件。
 */
export const DEFAULT_REVIEW_SCOPES = {
  telemetry: ["adlo/crates/adl-logging/**"],
  scripts: ["adlo/scripts/**"],
  "rune-app": ["adlo/rune-app/**"],
  resources: ["adlo/resources/**"],
  rust: ["adlo/crates/**", "adlo/browser-engine/**"],
  repo: ["**"],
};

/** 按 `DEFAULT_REVIEW_SCOPES` 顺序把每个文件归属到首个命中的 scope，只返回非空 scope。 */
export function buildDefaultScopeOwnership(files, defaultScopes = DEFAULT_REVIEW_SCOPES) {
  const buckets = new Map(Object.keys(defaultScopes).map((scope) => [scope, []]));
  for (const file of files) {
    let owner = null;
    for (const [scope, patterns] of Object.entries(defaultScopes)) {
      if (patterns.some((pattern) => matchesScopePattern(file, pattern))) {
        owner = scope;
        break;
      }
    }
    if (!owner) {
      throw new Error(`no built-in default scope matched ${file}`);
    }
    buckets.get(owner).push(file);
  }
  const entries = [...buckets.entries()]
    .filter(([, scopedFiles]) => scopedFiles.length > 0)
    .map(([scope, scopedFiles]) => ({ scope, files: scopedFiles }));
  return { entries, duplicates: [], unowned: [] };
}

/**
 * 未归属文件 → 建议的目录 glob（按父目录聚合，`dir/**`）。
 *
 * 归属按目录圈定后，修复轮新增的同级文件会自动跟随 owner；失败时直接给出可粘贴的
 * glob 比只列文件名更省一轮（2026-12-09 实测：两次快照因新增测试/样式文件白跑）。
 */
export function suggestScopeGlobs(files) {
  const counts = new Map();
  for (const file of files) {
    const dir = file.replace(/\\/g, "/").split("/").slice(0, -1).join("/") || ".";
    counts.set(dir, (counts.get(dir) ?? 0) + 1);
  }
  return [...counts.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .map(([dir]) => `${dir}/**`);
}

/** 未归属文件的可粘贴 --scopes JSON 片段（默认追加为独立 scope，避免与既有 scope 交叉归属）。 */
export function suggestScopeSnippet(files, scopeName = "additional-scope") {
  const globs = suggestScopeGlobs(files);
  if (globs.length === 0) return null;
  return JSON.stringify({ [scopeName]: globs }, null, 2);
}

/** 文档/治理文件：P4 不审（P5 统一同步），避免文档措辞把审查轮次拖长。 */
// 清单真源见 `root-docs.mjs`：根文档增删只改那里，三个门禁脚本自动跟随。
const ROOT_DOC_SET = new Set(ROOT_DOC_FILES);

export function isDocsArtifact(file) {
  const normalized = file.replace(/\\/g, "/");
  return (
    normalized.startsWith("docs/") ||
    normalized.startsWith(".agents/") ||
    normalized.startsWith(".opencode/") ||
    normalized.startsWith(".trae/") ||
    normalized === "adlo/AGENTS.md" ||
    normalized === "adlo/README.md" ||
    normalized === "adlo/CONTRIBUTING.md" ||
    ROOT_DOC_SET.has(normalized)
  );
}

/** 最新阶段报告是否仍带非零「需修复项」（用于 unchanged scope 的定向确认提示）。 */
export function latestReportNeedsConfirmation(outDir, phase, scope) {
  if (!fs.existsSync(outDir)) return false;
  const escaped = scope.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = new RegExp(`^${escaped}-${phase}-rev(\\d+)(?:-report)?\\.md$`);
  let latest = null;
  for (const name of fs.readdirSync(outDir)) {
    const matched = pattern.exec(name);
    if (!matched) continue;
    const rev = Number(matched[1]);
    if (!latest || rev > latest.rev) latest = { rev, name };
  }
  if (!latest) return false;
  const text = fs.readFileSync(path.join(outDir, latest.name), "utf8");
  const matches = [...text.matchAll(/^[ \t]*(?:[-*+][ \t]+)?需修复项[ \t]*[:：][ \t]*(.*)$/gmu)];
  const value = matches.at(-1)?.[1]?.trim() ?? "";
  return !/^0(?:[ \t]*[（(][^\r\n]*[）)])?$/u.test(value);
}

/** 阶段边界提醒：P4 每 2 个 review rev 或进入 R2 时先落盘再 handoff。 */
export function phaseHandoffReminder(phase, rev) {
  if (phase !== "r2" && !(Number.isInteger(rev) && rev >= 2)) return null;
  return (
    `[review-snapshot] handoff 提醒（必做）：已到 ${phase} rev${rev}（rev≥2 或进入 R2）；` +
    `先运行 \`pnpm --dir adlo run review:handoff -- --progress <progress.md> --dir <out> --phase ${phase} --rev ${rev} --write\` 把当前 rev、报告、未关闭项与下一步落盘，` +
    "再 handoff / 开新会话继续，不等 token 压缩（见 p4-workflow §4e）。"
  );
}

export function parseArgs(argv) {
  const options = {
    base: null,
    out: ".review-diffs",
    rev: 1,
    phase: "r1",
    help: false,
    allowUntracked: false,
    allowUnowned: false,
    allowClaims: false,
    allowTests: false,
    allowEmptyScopes: false,
    excludeGenerated: false,
    includeDocs: false,
    verbose: false,
    progress: null,
    scopes: null,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--help" || arg === "-h") {
      options.help = true;
      continue;
    }
    if (arg === "--allow-untracked") {
      options.allowUntracked = true;
      continue;
    }
    if (arg === "--allow-unowned") {
      options.allowUnowned = true;
      continue;
    }
    if (arg === "--allow-claims") {
      options.allowClaims = true;
      continue;
    }
    if (arg === "--allow-tests") {
      options.allowTests = true;
      continue;
    }
    if (arg === "--allow-empty-scopes") {
      options.allowEmptyScopes = true;
      continue;
    }
    if (arg === "--exclude-generated") {
      options.excludeGenerated = true;
      continue;
    }
    if (arg === "--include-docs") {
      options.includeDocs = true;
      continue;
    }
    if (arg === "--verbose" || arg === "-v") {
      options.verbose = true;
      continue;
    }
    const next = () => {
      const value = argv[i + 1];
      if (value === undefined) {
        throw new Error(`missing value for ${arg}`);
      }
      i += 1;
      return value;
    };
    if (arg === "--base") {
      options.base = next();
    } else if (arg === "--out") {
      options.out = next();
    } else if (arg === "--phase") {
      const phase = next();
      if (phase !== "r1" && phase !== "r2") {
        throw new Error("--phase must be r1 or r2");
      }
      options.phase = phase;
    } else if (arg === "--rev") {
      const rev = Number(next());
      if (!Number.isInteger(rev) || rev <= 0) {
        throw new Error("--rev must be a positive integer");
      }
      options.rev = rev;
    } else if (arg === "--progress") {
      options.progress = next();
    } else if (arg === "--scopes") {
      options.scopes = next();
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

/**
 * Decide whether the default base is forced without consulting remotes.
 *
 * A dirty worktree is the normal P4 fix loop: defaulting to merge-base would
 * silently include committed files from earlier sessions on the branch, so use
 * HEAD and review only this uncommitted round. Explicit `--base` takes precedence.
 */
export function selectSnapshotBase({ explicit = null, uncommittedChanges = false } = {}) {
  if (explicit) {
    return { base: explicit, mode: "explicit" };
  }
  if (uncommittedChanges) {
    return { base: "HEAD", mode: "uncommitted" };
  }
  return null;
}

export function describeSnapshotBasePolicy({ base, mode }) {
  if (mode === "explicit") {
    return "手动指定（--base）";
  }
  if (mode === "uncommitted") {
    return "自动：工作区有未提交改动，按 HEAD 取本轮差异；需包含已提交的分支改动时显式传 --base merge-base";
  }
  if (mode === "merge-base") {
    return "自动：工作区干净，取 merge-base(origin/HEAD 或 origin/main, HEAD)";
  }
  return `自动：缺少可用远端基线，回落 HEAD（${base}）`;
}

/** `--base merge-base` / `auto` follow the shared repository default strategy. */
export function usesSnapshotMergeBase(explicit) {
  return explicit === "merge-base" || explicit === "auto";
}

function resolveMergeBase() {
  const hasOriginHead = spawnSync("git", ["rev-parse", "--verify", "origin/HEAD"], {
    cwd: repoRoot,
    encoding: "utf8",
  });
  if (hasOriginHead.status === 0) {
    return {
      base: git(["merge-base", "origin/HEAD", "HEAD"]),
      mode: "merge-base",
    };
  }
  console.warn(
    "[review-snapshot] origin/HEAD unavailable; trying origin/main / falling back to HEAD",
  );
  const hasOriginMain = spawnSync("git", ["rev-parse", "--verify", "origin/main"], {
    cwd: repoRoot,
    encoding: "utf8",
  });
  if (hasOriginMain.status === 0) {
    return {
      base: git(["merge-base", "origin/main", "HEAD"]),
      mode: "merge-base",
    };
  }
  return { base: "HEAD", mode: "fallback" };
}

function resolveBase(explicit, { uncommittedChanges = false } = {}) {
  if (usesSnapshotMergeBase(explicit)) {
    return resolveMergeBase();
  }
  const selected = selectSnapshotBase({ explicit, uncommittedChanges });
  if (selected) {
    if (selected.mode === "explicit") {
      git(["rev-parse", "--verify", selected.base]);
    }
    return selected;
  }
  return resolveMergeBase();
}

function worktreeHasUncommittedChanges() {
  return Boolean(git(["status", "--porcelain", "--untracked-files=normal"]));
}

/**
 * 审查子代理曾把临时输出重定向到 `adlo/rune-app/11` / `12`，随后被
 * `git add -N` 带进快照。这里只拦“纯数字名 / 临时扩展名”这类高置信度产物；
 * 正常新增源码不受影响。误报时用 `--allow-untracked`。
 */
const TEMP_BASENAME_PATTERN = /^\d+$|\.(?:tmp|log|out|bak)$/i;

export function findSuspiciousUntracked(files) {
  return files.filter((file) => {
    const normalized = file.replace(/\\/g, "/");
    const base = normalized.split("/").at(-1) ?? "";
    return TEMP_BASENAME_PATTERN.test(base);
  });
}

function stageIntentToAdd(allowUntracked) {
  const untracked = splitLines(git(["ls-files", "--others", "--exclude-standard"]));
  if (untracked.length === 0) {
    return [];
  }
  const suspicious = findSuspiciousUntracked(untracked);
  if (suspicious.length > 0 && !allowUntracked) {
    throw new Error(
      [
        "refusing to snapshot suspicious untracked files:",
        ...suspicious.map((file) => `  - ${file}`),
        "Move temporary output to $env:TEMP or .review-diffs/tmp, or pass --allow-untracked.",
      ].join("\n"),
    );
  }
  // 分批避免 Windows 命令行长度上限。
  for (let i = 0; i < untracked.length; i += 50) {
    git(["add", "-N", "--", ...untracked.slice(i, i + 50)]);
  }
  return untracked;
}

/**
 * 从本轮快照里挑出「新增注释 + 断言类措辞」的行，写 `claims-<phase>-rev<N>.md`。
 *
 * 为什么需要：R1/R2 的后半场经常全在核「注释说 X、代码是 Y」。压到审查发现前，
 * 让作者先自读一遍最便宜；这是启发式（只覆盖代码注释，不覆盖文档散文），
 * 未在 claims-ack-<phase>-rev<N>.md 逐条确认时阻断快照生成（`--allow-claims` 可放行）。
 * `kind`: `absolute`（必然/唯一…）或 `numeric`（计数/上限，容易随实现漂移）。
 */
export function collectClaimHints(files, outDir, phase, rev) {
  const hints = [];
  for (const file of files) {
    // Markdown prose belongs to P5 docs review; this heuristic targets code comments.
    if (file.endsWith(".md")) {
      continue;
    }
    const diffPath = path.join(outDir, `${safeSnapshotName(file)}-${phase}-rev${rev}.diff`);
    if (!fs.existsSync(diffPath)) {
      continue;
    }
    let fileContent = null;
    try {
      fileContent = fs.readFileSync(path.join(repoRoot, file), "utf8");
    } catch {
      // Deleted / unreadable file: fall back to the added-lines block-comment state.
    }
    for (const hit of parseDiffClaims(fs.readFileSync(diffPath, "utf8"), file, fileContent)) {
      hints.push(hit);
    }
  }
  const claimsPath = path.join(outDir, `claims-${phase}-rev${rev}.md`);
  const ackPath = path.join(outDir, `claims-ack-${phase}-rev${rev}.md`);
  if (hints.length === 0) {
    // 同 rev 重新生成且已无断言：清掉上一轮的 claims/ack，避免审查代理读取过期清单
    // （本仓实测：修复措辞后 rev1 的旧 claims 文件留在目录里，导致一次假阳性复审）。
    fs.rmSync(claimsPath, { force: true });
    fs.rmSync(ackPath, { force: true });
    return { hints: [], count: 0 };
  }
  const absolute = hints.filter((hit) => hit.kind === "absolute");
  const numeric = hints.filter((hit) => hit.kind === "numeric");
  const section = (title, items) =>
    items.length === 0
      ? []
      : [
          `## ${title}`,
          "",
          ...items.slice(0, 100).map((hit) => `- ${hit.file}:${hit.line} — ${hit.text}`),
          "",
        ];
  const body = [
    `# 待自读的断言 — rev${rev}`,
    "",
    "派发审查前逐条自读：它与**最终代码**相符吗？能由某个测试或分支证明吗？不能就降级措辞或改成不写具体计数。",
    "",
    ...section("绝对断言（必然/唯一/不可达/always/never…）", absolute),
    ...section("数字断言（计数/上限/通过数——最容易随实现漂移）", numeric),
  ].join("\n");
  fs.writeFileSync(claimsPath, body, "utf8");
  return { hints, count: hints.length };
}

function claimKey(hit) {
  return `${hit.file}:${hit.line}`;
}

/** Ack 文件里每个 claim 必须有一行 `- [x] file:line — evidence`。 */
export function validateClaimAck(ackText, hints) {
  const lines = ackText.split(/\r?\n/);
  const missing = hints.filter(
    (hit) => !lines.some((line) => line.includes(claimKey(hit)) && /\[x\]/i.test(line)),
  );
  return { ok: missing.length === 0, missing };
}

/**
 * 写/补 ack 模板：同一 rev 重新生成时保留已勾选条目，并跨 rev / 跨 phase 携带——
 * 本仓实测：同一条断言（DUP_NODES 注释中的「同名…path+depth 相同」）跨 rev1..rev8 措辞不变，
 * 但 claims-ack 按 rev 独立落盘导致每轮都要重抄；改后按 `file:line` 与断言文本双向匹配
 * 已有的 ack（R1 与 R2 的清单通常只差 phase 前缀，没必要重勾一遍）。
 * 只补新增未勾选项，已勾选条目逐条保留。
 */
export function writeClaimAckTemplate(ackPath, phase, rev, hints) {
  let existing = "";
  try {
    existing = fs.readFileSync(ackPath, "utf8");
  } catch {
    existing = "";
  }
  const existingKeys = new Set();
  const existingChecked = new Set();
  const existingCheckedText = new Map();
  for (const line of existing.split(/\r?\n/)) {
    const m = /^-\s*\[(x| )\]\s+(\S+)\s*—\s*(.*)$/.exec(line);
    if (!m) {
      const loose = /^-\s*\[(x| )\]\s+(\S+)/.exec(line);
      if (loose) {
        existingKeys.add(loose[2]);
        if (/x/i.test(loose[1])) {
          existingChecked.add(loose[2]);
        }
      }
      continue;
    }
    existingKeys.add(m[2]);
    if (/x/i.test(m[1])) {
      existingChecked.add(m[2]);
      existingCheckedText.set(m[2], (m[3] ?? "").trim());
    }
  }
  const priorText = new Set();
  const priorCheckedKeys = new Set();
  const priorEvidence = new Map();
  const outDir = path.dirname(ackPath);
  try {
    for (const name of fs.readdirSync(outDir)) {
      // 跨 rev 与跨 phase 都携带：同一断言在 R1 / R2 的 ack 文件里各存一份，
      // 重复手抄没有意义。
      if (!/^claims-ack-(?:r1|r2)-rev\d+\.md$/.test(name)) {
        continue;
      }
      const candidate = path.join(outDir, name);
      if (path.resolve(candidate) === path.resolve(ackPath)) {
        continue;
      }
      for (const line of fs.readFileSync(candidate, "utf8").split(/\r?\n/)) {
        const m2 = /^-\s*\[(x| )\]\s+(\S+)(?:\s+—\s+(.+))?$/.exec(line);
        if (!m2 || !/x/i.test(m2[1])) {
          continue;
        }
        // 证据文本可能被人工改写成解释（如「删除性推演会变红」），不能只靠它
        // 判断 carry；`file:line` 是 claims 的稳定键（行号漂移时仍由文本兜底）。
        priorCheckedKeys.add(m2[2]);
        if (m2[3]) {
          const evidence = m2[3].trim();
          priorText.add(evidence);
          priorEvidence.set(m2[2], evidence);
        }
      }
    }
  } catch {
    // outDir 不可读（部分测试场景）—— 退化为不跨 rev 携带
  }
  const body = [];
  body.push(`# Claims ack — rev${rev}`);
  body.push("");
  body.push(
    "派发审查前逐条自读：它与**最终代码**相符吗？能由某个测试或分支证明吗？不能就降级措辞或改成不写具体计数。跨 rev / 跨 phase 同 key 或同文案断言会自动沿用已勾选记录。",
  );
  body.push("");
  for (const hit of hints) {
    const key = claimKey(hit);
    const carry =
      !existingChecked.has(key) && (priorCheckedKeys.has(key) || priorText.has(hit.text));
    const checked = existingChecked.has(key) || carry;
    const CARRIED_SUFFIX = "（carried over from previous rev）";
    const suffix = checked && !existingChecked.has(key) ? CARRIED_SUFFIX : "";
    // 人工写下的证据优先于断言原文：脚本重写模板时曾把「- [x] file:line — 证据：…」
    // 覆写成断言原文，审查方因此看不到放行理由（2026-11-14 retro）。
    // 跨 rev 携带的证据里可能已经带过 carried 后缀；先剥掉再决定是否追加，
    // 否则会逐轮累积成「（carried…）（carried…）…」（2026-11-21 retro）。
    const custom = (existingCheckedText.get(key) ?? priorEvidence.get(key) ?? "")
      .split(CARRIED_SUFFIX)
      .join("")
      .trim();
    const keepCustom = custom.length > 0 && !custom.startsWith(hit.text);
    body.push(`- ${checked ? "[x]" : "[ ]"} ${key} — ${keepCustom ? custom : hit.text}${suffix}`);
  }
  body.push("");
  fs.writeFileSync(ackPath, body.join("\n"), "utf8");
}

/**
 * 与上一 rev 的 claims 比对并打印：identical → 提示 ack carry-over 有效，无需重新勾选；
 * 有新增/变更行 → 列出，提醒逐条重验（line 漂移、措辞变化都会使 carry 失配，模板会漏勾）。
 * 这是「绑定 claims 与 ack」的可见性补充——carry 本身已由 writeClaimAckTemplate 按 file:line+文本双向匹配。
 */
function reportClaimsDelta(outDir, phase, rev) {
  let prev = 0;
  try {
    for (const name of fs.readdirSync(outDir)) {
      const m = new RegExp(`^claims-${phase}-rev(\\d+)\\.md$`).exec(name);
      if (m && Number(m[1]) < rev) {
        prev = Math.max(prev, Number(m[1]));
      }
    }
  } catch {
    return;
  }
  if (prev === 0) {
    return;
  }
  const readBullets = (revNo) => {
    try {
      return new Set(
        fs
          .readFileSync(path.join(outDir, `claims-${phase}-rev${revNo}.md`), "utf8")
          .split(/\r?\n/)
          .filter((line) => line.startsWith("- "))
          .map((line) => line.trim()),
      );
    } catch {
      return null;
    }
  };
  const prevSet = readBullets(prev);
  const curSet = readBullets(rev);
  if (!prevSet || !curSet) {
    return;
  }
  if (prevSet.size === curSet.size && [...curSet].every((b) => prevSet.has(b))) {
    console.log(
      `[review-snapshot] claims identical to rev${prev} — carried ack applies; no new [x] required`,
    );
    return;
  }
  const added = [...curSet].filter((b) => !prevSet.has(b));
  console.warn(
    `[review-snapshot] claims changed vs rev${prev}: ${added.length} new/changed line(s) — re-check ack:`,
  );
  for (const b of added) {
    console.warn(`  + ${b}`);
  }
}

/**
 * 新增/改名用例的「删掉修复会变红吗」自检清单。
 *
 * 为什么需要：R1 后半场有一类反复出现的 finding —— 用例只锁包装层或删掉修复仍全绿，
 * 主表因此连续几轮都在报同一类「假回归保护」（本仓实测：一个事项的 6 轮 R1 里约 8 条属此类）。
 * 压到审查发现前：生成 `tests-<phase>-rev<N>.md` + `tests-ack-...md`，作者逐条写清
 * 「删掉哪一行修复会让该用例变红」，未填满时阻断快照生成（`--allow-tests` 可放行）。
 * 解析 JS/TS 测试标题与 Rust `#[test]` / `#[tokio::test]` 函数名。
 */
const TEST_FILE_PATTERN = /\.(?:test|spec)\.(?:ts|tsx|mts|js|jsx|mjs)$/i;
const RUST_SOURCE_PATTERN = /\.rs$/i;

function collectRustTestNames(entries) {
  const names = [];
  let pendingTest = false;
  for (const { text, added } of entries) {
    const trimmed = text.trim();
    const inline =
      /^\s*#\[(?:test|tokio::test)(?:\s*\([^)]*\))?\]\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(/.exec(
        text,
      );
    if (inline) {
      if (added) names.push(inline[1]);
      pendingTest = false;
      continue;
    }
    if (/^#\[(?:test|tokio::test)(?:\s*\([^)]*\))?\]\s*$/.test(trimmed)) {
      pendingTest = true;
      continue;
    }
    if (!pendingTest) continue;
    if (trimmed === "" || trimmed.startsWith("//") || trimmed.startsWith("#[")) continue;
    const matched =
      /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(/.exec(text);
    pendingTest = false;
    if (matched && added) names.push(matched[1]);
  }
  return names;
}

/** 从新增行抽 Rust 测试函数名（单测可直接传 added lines）。 */
export function extractRustTestNames(addedLines) {
  return collectRustTestNames(addedLines.map((text) => ({ text, added: true })));
}

/** 从 diff 抽 Rust 测试函数名：属性行可为上下文，仅当函数定义行在新增侧时收录。 */
export function extractRustTestNamesFromDiff(diffText) {
  const entries = [];
  for (const line of String(diffText ?? "").split(/\r?\n/)) {
    if (
      line.startsWith("+++") ||
      line.startsWith("---") ||
      line.startsWith("@@") ||
      line.startsWith("diff ") ||
      line.startsWith("index ")
    ) {
      continue;
    }
    if (line.startsWith("+")) {
      entries.push({ text: line.slice(1), added: true });
    } else if (line.startsWith(" ")) {
      entries.push({ text: line.slice(1), added: false });
    }
  }
  return collectRustTestNames(entries);
}

function skipQuotedText(text, start) {
  const quote = text[start];
  if (quote !== "'" && quote !== '"' && quote !== "`") return -1;
  for (let index = start + 1; index < text.length; index += 1) {
    if (text[index] === "\\") {
      index += 1;
      continue;
    }
    if (text[index] === quote) return index + 1;
  }
  return -1;
}

function readQuotedText(text, start) {
  const end = skipQuotedText(text, start);
  if (end < 0) return null;
  const quote = text[start];
  const raw = text.slice(start + 1, end - 1);
  const value = raw.replace(/\\(['"`\\])/g, "$1");
  if (quote === "`" && value.includes("${")) return null;
  return value;
}

/** 解析参数化用例 `it.each(table)(title, fn)` / `test.for(table)(title, fn)` 的标题（table 与标题都可跨行）。 */
function extractParameterizedTitle(text, openParenIndex) {
  let depth = 0;
  let index = openParenIndex;
  for (; index < text.length; index += 1) {
    const ch = text[index];
    if (ch === "'" || ch === '"' || ch === "`") {
      const next = skipQuotedText(text, index);
      if (next < 0) return null;
      index = next - 1;
      continue;
    }
    if (ch === "(") {
      depth += 1;
    } else if (ch === ")") {
      depth -= 1;
      if (depth === 0) {
        index += 1;
        break;
      }
    }
  }
  if (depth !== 0) return null;
  while (index < text.length && /\s/.test(text[index])) index += 1;
  if (text[index] !== "(") return null;
  index += 1;
  while (index < text.length && /\s/.test(text[index])) index += 1;
  const title = readQuotedText(text, index);
  return title === null ? null : title.trim();
}

/** 从 diff 的新增行里抽用例标题（兼容单行、多行 `it.each`/`test.each` 表与 prettier 折行）。 */
export function extractTestTitles(addedLines) {
  const titles = [];
  for (let index = 0; index < addedLines.length; index += 1) {
    const line = addedLines[index];
    const parameterized = /\b(?:it|test)(?:\.\w+)*\.(?:each|for)\s*\(/.exec(line);
    if (parameterized) {
      const openParenIndex = parameterized.index + parameterized[0].length - 1;
      const title = extractParameterizedTitle(addedLines.slice(index).join("\n"), openParenIndex);
      if (title) {
        titles.push(title);
      }
      continue;
    }
    const inline = /\b(?:it|test)(?:\.\w+)?\([^'"`\n]*?(['"`])((?:\\.|(?!\1).)+)\1/.exec(line);
    if (inline) {
      titles.push(inline[2].trim());
      continue;
    }
    // prettier 折行：`it(` 单独一行，标题在下一行。
    if (
      /\b(?:it|test)(?:\.\w+)?\(.*\(\s*$/.test(line) ||
      /\b(?:it|test)(?:\.\w+)?\(\s*$/.test(line)
    ) {
      const next = addedLines[index + 1] ?? "";
      const folding = /^\s*(['"`])((?:\\.|(?!\1).)+)\1/.exec(next);
      if (folding) {
        titles.push(folding[2].trim());
      }
    }
  }
  return titles;
}

function normalizedTestDeclarationLine(line) {
  const titles = extractTestTitles([line]);
  if (titles.length === 0) return null;
  return line.replace(/(['"`])((?:\\.|(?!\1).)+)\1/, '"__TITLE__"');
}

function parseDiffHunkPairs(diffText) {
  const hunks = [];
  let current = null;
  for (const line of String(diffText ?? "").split(/\r?\n/)) {
    if (line.startsWith("@@")) {
      if (current) hunks.push(current);
      current = { removed: [], added: [] };
      continue;
    }
    if (!current || line.startsWith("---") || line.startsWith("+++")) continue;
    if (line.startsWith("-")) current.removed.push(line.slice(1));
    else if (line.startsWith("+")) current.added.push(line.slice(1));
  }
  if (current) hunks.push(current);
  return hunks;
}

/** 纯改名（只改测试标题、断言与正文未变）的既有用例无需删除性红证明。 */
export function isTitleOnlyRename(diffText, addedTitle) {
  return parseDiffHunkPairs(diffText).some((hunk) => {
    if (!extractTestTitles(hunk.added).includes(addedTitle)) return false;
    if (hunk.removed.length === 0 || hunk.removed.length !== hunk.added.length) return false;
    if (!hunk.removed.some((line) => normalizedTestDeclarationLine(line) !== null)) return false;
    const normalize = (lines) =>
      lines.map((line) => normalizedTestDeclarationLine(line) ?? line.trimEnd());
    return JSON.stringify(normalize(hunk.removed)) === JSON.stringify(normalize(hunk.added));
  });
}

/**
 * A renamed test whose old title was already acked in an earlier rev needs no
 * new ack even when its body changed in that earlier rev (base diff is not
 * title-only any more). Returns the prior title when found in the same hunk.
 */
export function renamedFromAckedTitle(diffText, file, addedTitle, priorCheckedKeys) {
  if (!priorCheckedKeys || priorCheckedKeys.size === 0) return null;
  for (const hunk of parseDiffHunkPairs(diffText)) {
    if (!extractTestTitles(hunk.added).includes(addedTitle)) continue;
    for (const oldTitle of extractTestTitles(hunk.removed)) {
      if (priorCheckedKeys.has(`${file}::${oldTitle}`)) return oldTitle;
    }
  }
  return null;
}

/** Collect checked test-case keys from earlier `tests-ack-*.md` files. */
export function collectCheckedTestAckKeys(outDir, excludePath = null) {
  const keys = new Set();
  try {
    for (const name of fs.readdirSync(outDir)) {
      if (!/^tests-ack-(?:r1|r2)-rev\d+\.md$/.test(name)) continue;
      const candidate = path.join(outDir, name);
      if (excludePath && path.resolve(candidate) === path.resolve(excludePath)) continue;
      for (const line of fs.readFileSync(candidate, "utf8").split(/\r?\n/)) {
        const parsed = parseTestsAckLine(line);
        if (parsed?.checked) keys.add(parsed.key);
      }
    }
  } catch {
    // outDir 不可读：退化为无前轮 ack
  }
  return keys;
}

/** 收集本轮新增/改名用例：`{ file, name, renameOnly?, renamedFrom? }[]`（按 file+name 去重，保持出现顺序）。 */
export function collectNewTests(files, outDir, phase, rev, { priorCheckedKeys = new Set() } = {}) {
  const seen = new Set();
  const cases = [];
  for (const file of files) {
    const normalizedFile = file.replace(/\\/g, "/");
    const isRust = RUST_SOURCE_PATTERN.test(normalizedFile);
    if (!isRust && !TEST_FILE_PATTERN.test(normalizedFile)) {
      continue;
    }
    const diffPath = path.join(outDir, `${safeSnapshotName(file)}-${phase}-rev${rev}.diff`);
    if (!fs.existsSync(diffPath)) {
      continue;
    }
    const diffText = fs.readFileSync(diffPath, "utf8");
    if (isRust) {
      for (const name of extractRustTestNamesFromDiff(diffText)) {
        const key = `${file}::${name}`;
        if (seen.has(key)) continue;
        seen.add(key);
        cases.push({ file, name });
      }
      continue;
    }
    const addedLines = diffText
      .split(/\r?\n/)
      .filter((line) => line.startsWith("+") && !line.startsWith("+++"))
      .map((line) => line.slice(1));
    for (const name of extractTestTitles(addedLines)) {
      const key = `${file}::${name}`;
      if (seen.has(key)) {
        continue;
      }
      seen.add(key);
      const titleOnly = isTitleOnlyRename(diffText, name);
      const renamedFrom = titleOnly
        ? null
        : renamedFromAckedTitle(diffText, file, name, priorCheckedKeys);
      cases.push({
        file,
        name,
        ...(titleOnly
          ? { renameOnly: true }
          : renamedFrom
            ? { renameOnly: true, renamedFrom }
            : {}),
      });
    }
  }
  return { cases, count: cases.length };
}

function testCaseKey(item) {
  return `${item.file}::${item.name}`;
}

/** Ack 文件里每个用例必须有一行 `- [x] file::用例名 — 删掉哪行会变红`。 */
export function validateTestsAck(ackText, cases) {
  const lines = ackText.split(/\r?\n/);
  const missing = cases.filter(
    (item) =>
      !item.renameOnly &&
      !lines.some((line) => line.includes(testCaseKey(item)) && /\[x\]/i.test(line)),
  );
  return { ok: missing.length === 0, missing };
}

/**
 * 解析一行 ack：`- [x] <key> — <evidence>`。
 *
 * key 用「到第一个 ` — ` 为止」的惰性匹配，**不能**用 `\S+`：用例名普遍含空格
 * （如 `opens a small image at actual pixels`），`\S+` 只会取到第一个词，
 * 已勾选行因此无法跨 rev 沿用、模板重写时会被静默清回 `[ ]`（2026-12-11 实测）。
 */
export function parseTestsAckLine(line) {
  const matched = /^-\s*\[(x| )\]\s+(.+?)\s+—\s+(.+)$/.exec(line);
  if (!matched) {
    return null;
  }
  return {
    checked: /x/i.test(matched[1]),
    key: matched[2].trim(),
    evidence: matched[3].trim(),
  };
}

/** 写/补 tests ack 模板；已勾选条目跨 rev / 跨 phase 沿用（同 claims-ack 口径）。 */
export function writeTestsAckTemplate(ackPath, phase, rev, cases) {
  let existing = "";
  try {
    existing = fs.readFileSync(ackPath, "utf8");
  } catch {
    existing = "";
  }
  const existingChecked = new Set();
  const existingEvidence = new Map();
  for (const line of existing.split(/\r?\n/)) {
    const parsed = parseTestsAckLine(line);
    if (!parsed?.checked) {
      continue;
    }
    existingChecked.add(parsed.key);
    if (parsed.evidence) {
      existingEvidence.set(parsed.key, parsed.evidence);
    }
  }
  const priorChecked = new Set();
  const priorEvidence = new Map();
  const outDir = path.dirname(ackPath);
  try {
    for (const name of fs.readdirSync(outDir)) {
      if (!/^tests-ack-(?:r1|r2)-rev\d+\.md$/.test(name)) {
        continue;
      }
      const candidate = path.join(outDir, name);
      if (path.resolve(candidate) === path.resolve(ackPath)) {
        continue;
      }
      for (const line of fs.readFileSync(candidate, "utf8").split(/\r?\n/)) {
        const parsed = parseTestsAckLine(line);
        if (!parsed?.checked) {
          continue;
        }
        priorChecked.add(parsed.key);
        if (parsed.evidence) {
          priorEvidence.set(parsed.key, parsed.evidence);
        }
      }
    }
  } catch {
    // outDir 不可读：退化为不跨 rev 携带
  }
  const body = [
    `# New tests ack — rev${rev}`,
    "",
    "派发审查前逐条写清：**删掉哪一行修复会让这条用例变红**（写不出就是在锁包装层/断言空转）。",
    "格式：`- [x] <file>::<用例名> — 删掉 <文件:行> 的 <改动> 后此用例变红`。跨 rev 同键自动沿用。",
    "中间态回归无法回退到 base 复现时，证据写成 `manual-red-proof：<删掉哪行 + 修复前工作树实跑断言>`；批量 red-proof 会跳过该行，审查代理逐条核对。",
    "",
  ];
  for (const item of cases) {
    const key = testCaseKey(item);
    const checked = item.renameOnly || existingChecked.has(key) || priorChecked.has(key);
    const renameEvidence = item.renamedFrom
      ? `既有用例仅改名（旧标题 ${item.renamedFrom} 已在前轮 ack），无需重复删除性推演`
      : "既有用例仅改名（断言与正文未变），无需删除性推演";
    const evidence =
      existingEvidence.get(key) ??
      priorEvidence.get(key) ??
      (item.renameOnly ? renameEvidence : "待填：删掉哪行会变红");
    body.push(`- ${checked ? "[x]" : "[ ]"} ${key} — ${evidence}`);
  }
  body.push("");
  fs.writeFileSync(ackPath, body.join("\n"), "utf8");
}

/** 解析 manifest 的 `## Scope ownership` 为 scope → 文件列表。 */
export function readManifestScopeFiles(text) {
  const scopes = new Map();
  const start = text.search(/^## Scope ownership\s*$/m);
  if (start < 0) return scopes;
  let current = null;
  for (const line of text.slice(start).split(/\r?\n/).slice(1)) {
    if (/^## /.test(line)) break;
    const heading = /^### (.+?) \(\d+\)\s*$/.exec(line);
    if (heading) {
      current = heading[1].trim() === "未归属" ? null : heading[1].trim();
      if (current) scopes.set(current, []);
      continue;
    }
    const item = /^- (.+)$/.exec(line);
    if (item && current) scopes.get(current).push(item[1].trim());
  }
  return scopes;
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[review-snapshot] ${error.message}`);
    process.exit(1);
  }
  if (options.help) {
    console.log(
      "usage: node scripts/review-snapshot.mjs [--base <ref>] [--out <dir>] [--phase r1|r2] [--rev <N>] [--progress <file>] [--scopes <json|file>] [--allow-untracked] [--allow-unowned] [--allow-empty-scopes] [--allow-claims] [--allow-tests] [--exclude-generated] [--include-docs] [--verbose]",
    );
    return;
  }

  const uncommittedChanges = worktreeHasUncommittedChanges();
  const outDir = path.resolve(repoRoot, options.out);
  if (scopesInputTargetsSnapshotScopesFile(options.scopes, outDir, repoRoot)) {
    const ownedScopes = path.join(outDir, "scopes.json");
    console.error(
      [
        `[review-snapshot] --scopes must not point at ${path.relative(repoRoot, ownedScopes)}: that file is written by review-snapshot for later revs.`,
        `Pass a scopes file outside ${path.relative(repoRoot, outDir)} (e.g. $TEMP/opencode/scopes-*.json), or omit --scopes to reuse the session-owned copy.`,
      ].join("\n"),
    );
    process.exit(1);
  }

  // 未传 --scopes 时按约定找同目录 scopes.json（随快照一起清理），再看仓库根。
  if (!options.scopes) {
    const autoScopes = resolveAutoScopesFile(outDir, repoRoot);
    if (autoScopes) {
      options.scopes = autoScopes;
      console.log(`[review-snapshot] using scopes: ${path.relative(repoRoot, autoScopes)}`);
    }
  }

  let scopeMap = null;
  if (options.scopes) {
    try {
      scopeMap = parseScopesInput(options.scopes, repoRoot);
    } catch (error) {
      console.error(`[review-snapshot] ${error.message}`);
      process.exit(1);
    }
  }

  if (options.rev === 1 && options.phase === "r1") {
    const progressFile = options.progress
      ? path.resolve(repoRoot, options.progress)
      : findLatestProgressFile(repoRoot);
    if (!progressFile || !fs.existsSync(progressFile)) {
      console.error(
        "[review-snapshot] P3→P4 approval check failed: progress file not found; pass --progress <file>.",
      );
      process.exit(1);
    }
    if (!hasP3P4Approval(fs.readFileSync(progressFile, "utf8"))) {
      console.error(
        [
          "[review-snapshot] P3→P4 user approval missing; rev1 must not be generated.",
          `  progress: ${progressFile}`,
          '  add: "- P3→P4 用户批准：是（YYYY-MM-DD）" after the user approves,',
          '  or "- P3→P4 用户批准：不需要（用户已明确授权直接收尾）".',
        ].join("\n"),
      );
      process.exit(1);
    }
  }

  const baseResult = resolveBase(options.base, { uncommittedChanges });
  const base = baseResult.base;
  if (baseResult.mode === "uncommitted") {
    console.log(
      "[review-snapshot] auto base=HEAD (worktree has uncommitted changes; committed branch changes are excluded — pass --base merge-base to include them)",
    );
  }

  let intended;
  try {
    intended = stageIntentToAdd(options.allowUntracked);
  } catch (error) {
    console.error(`[review-snapshot] ${error.message}`);
    process.exit(1);
  }
  // `git add -N` 的目的是让未跟踪文件进入 diff；恢复索引，避免 intent-to-add
  // 条目残留到后续暂存或提交操作。
  if (intended.length > 0) {
    process.once("exit", () => {
      git(["reset", "-q", "--", ...intended]);
    });
  }
  const files = splitLines(git(["diff", "--name-only", base]));
  if (files.length === 0) {
    console.error(`[review-snapshot] no changes against base ${base}; nothing to snapshot`);
    process.exit(1);
  }
  const generatedFiles = options.excludeGenerated ? files.filter(isGeneratedArtifact) : [];
  const docsFiles = options.includeDocs ? [] : files.filter(isDocsArtifact);
  const reviewFiles = files
    .filter((file) => options.includeDocs || !isDocsArtifact(file))
    .filter((file) => !options.excludeGenerated || !isGeneratedArtifact(file));

  let ownership = null;
  if (options.scopes) {
    try {
      ownership = buildScopeOwnership(reviewFiles, scopeMap);
    } catch (error) {
      console.error(`[review-snapshot] invalid --scopes map: ${error.message}`);
      process.exit(1);
    }
    if (ownership.duplicates.length > 0) {
      console.error("[review-snapshot] files assigned to multiple review scopes:");
      for (const { file, scopes } of ownership.duplicates) {
        console.error(`  - ${file}: ${scopes.join(", ")}`);
      }
      console.error("[review-snapshot] assign each file to exactly one scope and retry.");
      process.exit(1);
    }
    if (ownership.unowned.length > 0) {
      if (options.allowUnowned) {
        console.warn(
          `[review-snapshot] WARNING: ${ownership.unowned.length} review files have no scope owner (--allow-unowned):`,
        );
        for (const file of ownership.unowned) {
          console.warn(`  - ${file}`);
        }
      } else {
        console.error("[review-snapshot] review files must each belong to one scope:");
        for (const file of ownership.unowned) {
          console.error(`  - ${file}`);
        }
        console.error(
          "[review-snapshot] suggested --scopes snippet (add the globs to an existing scope, or paste as a new scope):",
        );
        console.error(suggestScopeSnippet(ownership.unowned) ?? "{}");
        console.error(
          "[review-snapshot] add them to --scopes (or pass --allow-unowned for a deliberate exception).",
        );
        console.error(
          '[review-snapshot] tip: prefer directory globs (e.g. "dir/**") in --scopes so new sibling files stay owned.',
        );
        process.exit(1);
      }
    }
    const emptyScopes = ownership.entries
      .filter((entry) => entry.files.length === 0)
      .map((entry) => entry.scope);
    if (emptyScopes.length > 0 && !options.allowEmptyScopes) {
      console.error("[review-snapshot] scope patterns matched no changed files:");
      for (const scope of emptyScopes) {
        console.error(`  - ${scope}`);
      }
      console.error(
        "[review-snapshot] fix the scope paths or remove the scope; pass --allow-empty-scopes to override.",
      );
      process.exit(1);
    }
  } else if (reviewFiles.length > 0) {
    ownership = buildDefaultScopeOwnership(reviewFiles);
    console.log(
      "[review-snapshot] using built-in default scopes (override with --scopes or .review-scopes.json)",
    );
  }

  // 校验通过后才创建输出目录并落 scopes（`review-snapshot` CLI 负改用例曾把默认
  // `.review-diffs` 的 scopes.json 写出来；现由 `CLI invalid base does not create output
  // directory or scopes files` 用例锁定无效 base 不创建输出目录）。
  fs.mkdirSync(outDir, { recursive: true });
  if (options.scopes) {
    // 首轮传入的 scope 归属落一份到快照目录：后续 rev 可省略 --scopes 自动复用。
    fs.writeFileSync(
      path.join(outDir, "scopes.json"),
      `${JSON.stringify(scopeMap, null, 2)}\n`,
      "utf8",
    );
    writeScopesMeta(outDir);
  }

  const phase = options.phase;
  const rev = options.rev;
  for (const file of reviewFiles) {
    const diffPath = path.join(outDir, `${safeSnapshotName(file)}-${phase}-rev${rev}.diff`);
    // --output 必须在 `--` 之前：放到 `--` 之后会被 git 当成 pathspec（本仓实测）。
    git(["diff", `--output=${diffPath}`, base, "--", file]);
  }

  // 与上一 rev 逐文件比对 diff：完全相同的 scope 无需重派复审，它的最新零问题
  // 报告仍然描述当前代码。rev1 没有上一轮，全部视为 changed。
  const scopeChangeLines = [];
  if (ownership && rev > 1) {
    const previousManifest = path.join(outDir, `manifest-${phase}-rev${rev - 1}.md`);
    if (fs.existsSync(previousManifest)) {
      const previousScopes = readManifestScopeFiles(fs.readFileSync(previousManifest, "utf8"));
      const unchanged = [];
      const changed = [];
      const needsConfirmation = [];
      for (const { scope, files: scopedFiles } of ownership.entries) {
        const previousFiles = previousScopes.get(scope);
        if (!previousFiles) {
          changed.push(scope);
          continue;
        }
        const sameFiles =
          previousFiles.length === scopedFiles.length &&
          previousFiles.every((file) => scopedFiles.includes(file));
        const sameDiffs =
          sameFiles &&
          scopedFiles.every((file) => {
            const current = fs.readFileSync(
              path.join(outDir, `${safeSnapshotName(file)}-${phase}-rev${rev}.diff`),
              "utf8",
            );
            const previousPath = path.join(
              outDir,
              `${safeSnapshotName(file)}-${phase}-rev${rev - 1}.diff`,
            );
            return fs.existsSync(previousPath) && fs.readFileSync(previousPath, "utf8") === current;
          });
        if (!sameDiffs) {
          changed.push(scope);
        } else if (latestReportNeedsConfirmation(outDir, phase, scope)) {
          needsConfirmation.push(scope);
        } else {
          unchanged.push(scope);
        }
      }
      if (unchanged.length > 0) {
        scopeChangeLines.push(
          `- 未变化（与 rev${rev - 1} 逐字节相同，无需重派）：${unchanged.join(", ")}`,
        );
        console.log(
          `[review-snapshot] unchanged scopes vs rev${rev - 1} (no re-dispatch needed): ${unchanged.join(", ")}`,
        );
      }
      if (needsConfirmation.length > 0) {
        scopeChangeLines.push(
          `- 未变化但上轮报告仍有需修复项（需定向确认报告）：${needsConfirmation.join(", ")}`,
        );
        console.log(
          `[review-snapshot] unchanged but previous report has findings — targeted confirmation required: ${needsConfirmation.join(", ")}`,
        );
        for (const scope of needsConfirmation) {
          console.log(
            `  pnpm --dir adlo run review:report -- create "${path.join(outDir, `${scope}-${phase}-rev${rev}-report.md`)}" --scope ${scope} --phase ${phase} --rev ${rev}`,
          );
        }
      }
      if (changed.length > 0) {
        scopeChangeLines.push(`- 有变化（需要复审）：${changed.join(", ")}`);
        console.log(`[review-snapshot] changed scopes: ${changed.join(", ")}`);
      }
    }
  }

  const claimResult = collectClaimHints(reviewFiles, outDir, phase, rev);
  const claims = claimResult.count;
  const priorCheckedKeys = collectCheckedTestAckKeys(outDir);
  const newTests = collectNewTests(reviewFiles, outDir, phase, rev, { priorCheckedKeys });
  const statePath = path.join(outDir, `state-${phase}-rev${rev}.json`);
  writeReviewState(statePath, buildReviewState({ repoRoot, base, files }));
  fs.writeFileSync(
    path.join(outDir, `changed-files-${phase}-rev${rev}.txt`),
    `${files.join("\n")}\n`,
    "utf8",
  );
  const commits = git(["log", "--oneline", `${base}..HEAD`]);
  fs.writeFileSync(path.join(outDir, `commits-${phase}-rev${rev}.txt`), `${commits}\n`, "utf8");

  const groups = new Map();
  for (const file of files) {
    const group = file.startsWith("adlo/crates/")
      ? "backend (crates)"
      : file.startsWith("adlo/rune-app/")
        ? "rune-app"
        : file.startsWith("docs/") || file === "CONTEXT.md" || file === "GLOSSARY.md"
          ? "docs"
          : "other";
    groups.set(group, [...(groups.get(group) ?? []), file]);
  }
  const groupLines = [...groups.entries()]
    .map(([group, entries]) =>
      [`### ${group} (${entries.length})`, ...entries.map((file) => `- ${file}`)].join("\n"),
    )
    .join("\n\n");
  const manifest = [
    `# Review manifest — ${phase} rev${rev}`,
    "",
    `- phase: \`${phase}\``,
    `- base: \`${base}\``,
    `- base policy: ${describeSnapshotBasePolicy(baseResult)}`,
    `- commits: ${commits ? commits.split("\n").length : 0}`,
    `- files: ${files.length}`,
    "",
    "## 快照命名",
    "",
    `仓库相对路径中的 \`/\` 和 \`.\` 换成 \`_\`，后缀 \`-${phase}-rev${rev}.diff\`。只看本轮 rev，不要复用旧快照；下一轮用 \`--phase ${phase} --rev ${rev + 1}\`。`,
    "",
    "## 子代理共享简报",
    "",
    "`.agents/skills/root-cause-to-close/references/review-brief.md`（规约、气味基线、强制检查项、报告契约）。",
    "",
    `增量静态基线：\`state-${phase}-rev${rev}.json\`（下一 rev 中间修复轮用 \`pnpm --dir adlo run check:fast\` 复查）。`,
    "",
    "architecture-deepening 的 Phase 4 另读 `.agents/skills/architecture-deepening/references/dual-axis-review.md`（双轴循环与归档契约）。",
    "",
    "## 文件分组",
    "",
    groupLines,
    "",
    ...(ownership
      ? [
          "## Scope ownership",
          "",
          "以下归属来自 `--scopes`：每个文件只有一个 owner。子代理只在 owner scope 产出 finding；其他 scope 可只读上下文，避免重复审同一行。",
          ...ownership.entries.map(({ scope, files: scopedFiles }) =>
            [
              "",
              `### ${scope} (${scopedFiles.length})`,
              ...scopedFiles.map((file) => `- ${file}`),
            ].join("\n"),
          ),
          ...(ownership.unowned.length > 0
            ? [
                "",
                `### 未归属 (${ownership.unowned.length})`,
                "",
                "主代理自行归属；未归属文件不进任何 scope 的报告主表。",
                ...ownership.unowned.map((file) => `- ${file}`),
              ]
            : []),
          "",
        ]
      : []),
    ...(scopeChangeLines.length > 0 ? ["## Scope changes", "", ...scopeChangeLines, ""] : []),
    ...(generatedFiles.length > 0
      ? [
          "## 生成物（未写 diff）",
          "",
          "以下文件由生成器产出，内容以生成器与漂移门禁为准；不要逐行审查：",
          ...generatedFiles.map((file) => `- ${file}`),
          "",
        ]
      : []),
    ...(docsFiles.length > 0
      ? [
          "## 文档（未写 diff，P5 同步）",
          "",
          "P4 只审代码与代码内注释；以下文档/治理文件的事实与措辞留给 P5 统一同步，不要作为 R1/R2 的需修复项：",
          ...docsFiles.map((file) => `- ${file}`),
          "",
        ]
      : []),
  ].join("\n");
  const manifestPath = path.join(outDir, `manifest-${phase}-rev${rev}.md`);
  fs.writeFileSync(manifestPath, manifest, "utf8");

  console.log(
    `[review-snapshot] base=${base} phase=${phase} rev=${rev} files=${files.length} review=${reviewFiles.length} generated-excluded=${generatedFiles.length} docs-excluded=${docsFiles.length} intent-to-add=${intended.length}`,
  );
  console.log(`[review-snapshot] out=${path.relative(repoRoot, outDir) || "."}`);
  console.log(`[review-snapshot] manifest=${path.relative(repoRoot, manifestPath)}`);
  // 后续门控/归档请带 --dir：默认 `.review-diffs` 可能残留其它会话的报告，
  // 用 --out 生成的快照目录被删后也会退化为读默认目录（2026-12-12 retro）。
  console.log(
    [
      "[review-snapshot] next（始终带 --dir，避免读到其它会话的报告）：",
      `  node adlo/scripts/check-review-gate.mjs --phase r2 --dir "${outDir}"`,
      `  node adlo/scripts/check-review-gate.mjs --phase exit --dir "${outDir}"`,
      `  node adlo/scripts/archive-review-reports.mjs --dir "${outDir}" --progress <progress.md> --cleanup`,
    ].join("\n"),
  );
  console.log(
    [
      "[review-snapshot] 下一 rev 增量静态门禁（中间修复轮；零问题候选轮仍跑完整 check:fast）：",
      `  pnpm --dir adlo run check:fast`,
    ].join("\n"),
  );
  if (claims > 0) {
    console.log(`[review-snapshot] claims=${claims} (见 claims-${phase}-rev${rev}.md，派发前自读)`);
    reportClaimsDelta(outDir, phase, rev);
    if (!options.allowClaims) {
      const ackPath = path.join(outDir, `claims-ack-${phase}-rev${rev}.md`);
      writeClaimAckTemplate(ackPath, phase, rev, claimResult.hints);
      const ackText = fs.existsSync(ackPath) ? fs.readFileSync(ackPath, "utf8") : "";
      const ack = validateClaimAck(ackText, claimResult.hints);
      if (!ack.ok) {
        console.error(
          [
            `[review-snapshot] claims not acknowledged (${ack.missing.length} missing):`,
            ...ack.missing.map((hit) => `  - ${claimKey(hit)}`),
            `Fill ${path.relative(repoRoot, ackPath)} with "- [x] file:line — evidence", then rerun.`,
            "Use --allow-claims only when every absolute claim is verified by code or a test.",
          ].join("\n"),
        );
        process.exitCode = 1;
      }
    }
  }
  if (newTests.count > 0) {
    const listPath = path.join(outDir, `tests-${phase}-rev${rev}.md`);
    fs.writeFileSync(
      listPath,
      [
        `# 新增/改名用例 — rev${rev}`,
        "",
        "逐条回答：删掉哪一行修复会让它变红？先跑批量回退验证：`pnpm --dir adlo run review:red-proof -- --from-tests-ack <tests-ack 文件>`（按本轮 manifest 的 scope 自动回退同 scope 非测试改动；也可单独 `--test <test-file> --revert <source-file>` / `--revert-hunk <file>:<hunk|start-end>`，隔离临时副本运行，不改活工作树），把实际失败断言与回退行范围填进 ack。无法用 base 回退复现的中间工作树回归，在 evidence 写 `manual-red-proof：<实跑断言>`（批量脚本跳过该行，审查代理核对）。",
        "",
        ...newTests.cases.map((item) => `- ${item.file} — ${item.name}`),
        "",
      ].join("\n"),
      "utf8",
    );
    console.log(
      `[review-snapshot] new-tests=${newTests.count} (见 tests-${phase}-rev${rev}.md；先跑 review:red-proof -- --from-tests-ack <ack> 再逐条写「删掉哪行会变红」)`,
    );
    if (!options.allowTests) {
      const ackPath = path.join(outDir, `tests-ack-${phase}-rev${rev}.md`);
      writeTestsAckTemplate(ackPath, phase, rev, newTests.cases);
      const ackText = fs.existsSync(ackPath) ? fs.readFileSync(ackPath, "utf8") : "";
      const ack = validateTestsAck(ackText, newTests.cases);
      if (!ack.ok) {
        console.error(
          [
            `[review-snapshot] new tests not acknowledged (${ack.missing.length} missing):`,
            ...ack.missing.map((item) => `  - ${testCaseKey(item)}`),
            `Run review:red-proof -- --from-tests-ack ${path.relative(repoRoot, ackPath)} (or one --test/--revert run per case), then fill ${path.relative(repoRoot, ackPath)} with "- [x] file::test — 删掉哪行会变红（含实际失败断言）"（中间工作树回归用 "- [x] file::test — manual-red-proof：<实跑断言>"）, and rerun.`,
            "Use --allow-tests only when every new test was verified red-on-fix-removal.",
          ].join("\n"),
        );
        process.exitCode = 1;
      }
    }
  }
  const handoff = phaseHandoffReminder(phase, rev);
  if (handoff) console.log(handoff);
  if (options.verbose) {
    for (const file of reviewFiles) {
      console.log(`  ${safeSnapshotName(file)}-${phase}-rev${rev}.diff`);
    }
    for (const file of generatedFiles) {
      console.log(`  ${safeSnapshotName(file)}-${phase}-rev${rev}.diff (generated, diff skipped)`);
    }
  } else {
    console.log(
      `[review-snapshot] files: review=${reviewFiles.length} generated=${generatedFiles.length}（完整清单见 manifest；--verbose 可打印逐文件 diff 名）`,
    );
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
