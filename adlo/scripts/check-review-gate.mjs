#!/usr/bin/env node
/**
 * P4 审查顺序门控：R2 派发前置检查。
 *
 * 技能规定「R1 零问题后才能启动 R2」，但纯文字门控在长会话里容易被跳过
 * （2026-11-15 实测 4 次误派发）。本脚本从 `.review-diffs` 读取每个 scope
 * 的**最新** rev 报告，要求全部明确写「需修复项：0」且报告章节齐全；任一缺失/
 * 非零/结构不完整即退出 1。快照新鲜度只比较每个文件在**本阶段**的最新 rev。
 *
 * 用法：`node adlo/scripts/check-review-gate.mjs --phase r1|r2|exit|p6 [--dir .review-diffs] [--progress <file>]`
 * - `r1`：检查进度文件的 P3→P4 用户批准标记（防止未经用户验收就开审）。
 * - `r2`：检查每个 R1 scope 的最新报告是否「需修复项：0」。
 * - `exit`：P4 退出前检查——R1 与 R2 各自最新一轮都必须「需修复项：0」，
 *   且 R2 至少有一份报告（防止「R2 未派发」或「R2 有未闭合项」直接进 P5）。
 * - `p6`：清理前检查——当前实现要求最新 R1/R2 报告已归档到进度文件同目录的
 *   `reviews/<progress-stem>/`（进度文件可位于 `docs/root-cause-to-close/<YYYY-MM>/`
 *   或 `docs/architecture/deepening/<YYYY-MM>/`）；`.review-diffs` 仍在时还要求归档文件名与最新快照逐一同名。
 */
import { execFileSync } from "node:child_process";
import fs, { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { validateReport } from "./review-report.mjs";
import { isDeepeningRoundProgress } from "./docs-index.mjs";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const REPORT_RE = /^(.+)-r1-rev(\d+)(?:-report)?\.md$/;
const R2_REPORT_RE = /^(.+)-r2-rev(\d+)(?:-report)?\.md$/;
/** 快照 diff：`<safe-path>-<phase>-rev<N>.diff`（`safeSnapshotName` 把 `/` 与 `.` 换成 `_`）。 */
const SNAPSHOT_RE = /^(.+)-(r1|r2)-rev(\d+)\.diff$/;
const INDEX_LINE_RE = /^index ([0-9a-f]+)\.\.([0-9a-f]+)/m;
const TARGET_LINE_RE = /^\+\+\+ b\/(.+?)(?:\t.*)?$/m;
const OLD_PATH_LINE_RE = /^--- a\/(.+?)(?:\t.*)?$/m;
const CONCLUSION_RE = /^[ \t]*(?:[-*+][ \t]+)?需修复项[ \t]*[:：][ \t]*(.*)$/gmu;
const ZERO_VALUE_RE = /^0(?:[ \t]*[（(][^\r\n]*[）)])?$/u;

function isZeroReport(text) {
  const matches = [...text.matchAll(CONCLUSION_RE)];
  const last = matches.at(-1)?.[1]?.trim() ?? "";
  return ZERO_VALUE_RE.test(last);
}

/**
 * P3→P4 用户批准标记（技能门控）：
 * 进度文件必须有一行 `- P3→P4 用户批准：是（日期）`；用户明确授权直接收尾时可写 `不需要`。
 */
const APPROVAL_RE = /P3\s*(?:→|->|-)\s*P4\s*用户批准\s*[:：]\s*(是|不需要)/iu;

export function hasP3P4Approval(progressText) {
  return APPROVAL_RE.test(progressText);
}

/** 进度文件根目录：root-cause-to-close 与 architecture-deepening 各自独立，但共用同一套门控。 */
const PROGRESS_ROOTS = ["docs/root-cause-to-close", "docs/architecture/deepening/current"];

export function archivedRoundDir(progress, root = ROOT) {
  return path.join(
    root,
    "docs",
    "architecture",
    "reviews",
    `${path.basename(progress, ".md")}-deepening`,
  );
}

/** 最近修改的进度文件（`docs/{root-cause-to-close,architecture/deepening}/<YYYY-MM>/progress-*.md`）。 */
export function findLatestProgressFile(root) {
  const candidates = [];
  for (const relativeRoot of PROGRESS_ROOTS) {
    const base = path.join(root, relativeRoot);
    if (!existsSync(base)) {
      continue;
    }
    for (const month of readdirSync(base, { withFileTypes: true })) {
      if (!month.isDirectory()) {
        continue;
      }
      const dir = path.join(base, month.name);
      for (const entry of readdirSync(dir, { withFileTypes: true })) {
        if (entry.isFile() && /^progress-.*\.md$/.test(entry.name)) {
          const file = path.join(dir, entry.name);
          candidates.push({ file, mtime: fsStatMtime(file) });
        }
      }
    }
  }
  candidates.sort((a, b) => b.mtime - a.mtime);
  return candidates[0]?.file ?? null;
}

function fsStatMtime(file) {
  try {
    return statSync(file).mtimeMs;
  } catch {
    return 0;
  }
}

const parseArgs = (argv) => {
  const options = {
    phase: "r2",
    dir: path.join(ROOT, ".review-diffs"),
    progress: null,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--phase") {
      options.phase = argv[i + 1] ?? "";
      i += 1;
    } else if (arg === "--dir") {
      options.dir = path.resolve(argv[i + 1] ?? "");
      i += 1;
    } else if (arg === "--progress") {
      options.progress = path.resolve(argv[i + 1] ?? "");
      i += 1;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
};

/** 每个 scope 取 rev 最大的一份（rev 数字按数值比较，避免 rev10 < rev9）。 */
function latestReports(entries, reportRe, phase) {
  const latest = new Map();
  for (const entry of entries) {
    // The optional -report suffix lets archived shallow copies share the gate.
    const match = entry.name.match(/^(.*)-(r[12])-rev(\d+)(?:-report)?\.md$/);
    if (!match || match[2] !== phase) continue;
    const scope = match[1];
    const revText = match[3];
    const rev = Number(revText);
    const prev = latest.get(scope);
    if (!prev || rev > prev.rev) {
      latest.set(scope, { scope, rev, name: entry.name, text: entry.text });
    }
  }
  return [...latest.values()].sort((a, b) => a.scope.localeCompare(b.scope));
}

export function latestR1Reports(entries) {
  return latestReports(entries, REPORT_RE, "r1");
}

export function latestR2Reports(entries) {
  return latestReports(entries, R2_REPORT_RE, "r2");
}

function reportKey(entry) {
  const matched = /^(.*)-(r[12])-rev(\d+)(?:-report)?\.md$/.exec(entry.name);
  return matched ? `${matched[1]}@${matched[2]}@${Number(matched[3])}` : null;
}

/**
 * 最新一轮报告是否每个 scope 都写「需修复项：0」，且报告本身结构完整。
 *
 * 结构校验放在门控里而不是只放在 P6 归档：缺章节的报告在 P4 就该变红，
 * 不能等到归档时才发现（2026-12-09 实测：一份缺 `## 新增发现` 的报告被
 * `--phase exit` 放行，直到 P6 才失败）。
 */
function scopeGate(reports) {
  if (reports.length === 0) {
    return { ok: false, scopes: [], failing: [], invalid: [] };
  }
  const zeroReports = reports.filter((report) => isZeroReport(report.text));
  const zeroScopes = new Set(zeroReports.map((report) => report.scope));
  const invalid = reports
    .map((report) => {
      const result = validateReport(report.text);
      return result.ok ? null : { scope: report.scope, rev: report.rev, errors: result.errors };
    })
    .filter(Boolean);
  return {
    ok: zeroReports.length === reports.length && invalid.length === 0,
    scopes: reports.map(({ scope, rev }) => ({ scope, rev })),
    failing: reports
      .filter((report) => !zeroScopes.has(report.scope))
      .map(({ scope, rev }) => ({ scope, rev })),
    invalid,
  };
}

/**
 * @param {{name: string, text: string}[]} entries
 * @returns {{ok: boolean, scopes: {scope: string, rev: number}[], failing: {scope: string, rev: number}[], invalid: {scope: string, rev: number, errors: string[]}[]}}
 */
export function evaluateR1ZeroGate(entries) {
  return scopeGate(latestR1Reports(entries));
}

/**
 * P4 退出：R1 与 R2 都必须是「最新一轮零问题」，且各自至少有一份报告。
 * @param {{name: string, text: string}[]} entries
 */
export function evaluateExitGate(entries) {
  const r1 = evaluateR1ZeroGate(entries);
  const r2 = scopeGate(latestR2Reports(entries));
  return {
    ok: r1.ok && r2.ok,
    r1,
    r2,
  };
}

const P5_LEDGER_ITEM_RE = /^[ \t]*[-*+][ \t]+P5[ \t]*台账[ \t]*[：:][ \t]*(\S.*)$/gmu;

/** 最新 R1/R2 报告里的规范化 P5 台账条目（review-brief 约定独占行 `- P5 台账：…`）。 */
export function extractP5LedgerItems(entries) {
  const items = [];
  for (const report of [...latestR1Reports(entries), ...latestR2Reports(entries)]) {
    for (const match of report.text.matchAll(P5_LEDGER_ITEM_RE)) {
      items.push({ scope: report.scope, rev: report.rev, item: match[1].trim() });
    }
  }
  return items;
}

/** 进度文件 `## P5 待办台账`（兼容旧模板 `## Phase 5 待办台账`）中已填写的数据行（排除表头与分隔行）。 */
export function extractP5LedgerRows(progressText) {
  const lines = String(progressText ?? "").split(/\r?\n/);
  const start = lines.findIndex((line) => /^##\s+(?:P5|Phase\s+5)\s+待办台账/.test(line));
  if (start < 0) {
    return [];
  }
  const rows = [];
  for (const line of lines.slice(start + 1)) {
    if (/^##\s+/.test(line)) {
      break;
    }
    if (!/^\s*\|/.test(line) || /^\s*\|[\s:|-]+\|\s*$/.test(line)) {
      continue;
    }
    if (/^\s*\|\s*(?:来源|文件)/.test(line)) {
      continue;
    }
    rows.push(line.trim());
  }
  return rows;
}

/**
 * P4 exit 台账门：报告写明 P5 台账条目时，进度文件的 P5 待办表须至少有一行，
 * 防止交接时表为空、P5 靠 grep 重建影响面。
 */
export function evaluateP5LedgerGate(entries, progressText) {
  const items = extractP5LedgerItems(entries);
  const rows = extractP5LedgerRows(progressText);
  return { ok: items.length === 0 || rows.length > 0, items, rows };
}

const UNCHECKED_ITEM_HEADING_RE = /^#{2,3}[ \t]+\[[ \t]*\][ \t]+/;
const PENDING_ITEM_STATUS_RE =
  /^[ \t]*-[ \t]*状态[：:][ \t]*(?:待处理|待用户确认)(?:[ \t]*[|｜/]|$)/;
const TEMPLATE_PLACEHOLDER_RE =
  /^[ \t]*-[ \t]+[^：:\n]+[：:][ \t]*(?:待实施|待定|待用户选择后)(?:[ \t]*[（(][^\n]*[）)])?[ \t]*$/;

/**
 * P6 进度完整性门：检查选中的事项章节已勾选并填完，拦截模板里的
 * `[ ]` / `待处理` / `待实施` 占位留到轮次收尾。
 */
export function evaluateProgressCompletionGate(progressText) {
  const lines = String(progressText ?? "").split(/\r?\n/);
  const issues = [];
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    if (UNCHECKED_ITEM_HEADING_RE.test(line)) {
      issues.push({ line: index + 1, reason: "unchecked item heading ([ ])" });
    } else if (PENDING_ITEM_STATUS_RE.test(line)) {
      issues.push({ line: index + 1, reason: "pending item status" });
    } else if (TEMPLATE_PLACEHOLDER_RE.test(line)) {
      issues.push({ line: index + 1, reason: "unfilled template placeholder" });
    }
  }
  return { ok: issues.length === 0, issues };
}

/**
 * P6 归档门：最新 R1/R2 报告必须存在于 archive，且（快照仍在时）与快照中的
 * 最新报告逐一同名。快照已删时退化为「archive 自身至少各有一份 R1/R2」。
 *
 * @param {{name: string, text: string}[]} snapshotEntries
 * @param {{name: string, text: string}[]} archiveEntries
 */
export function evaluateArchiveGate(snapshotEntries, archiveEntries) {
  const r1 = latestR1Reports(snapshotEntries.length ? snapshotEntries : archiveEntries);
  const r2 = latestR2Reports(snapshotEntries.length ? snapshotEntries : archiveEntries);
  const archiveKeys = new Set(archiveEntries.map(reportKey));
  const archived = archiveEntries.map(reportKey).filter(Boolean);
  const missing = [...r1, ...r2]
    .filter(({ name }) => !archiveKeys.has(reportKey({ name })))
    .map(({ name }) => name);
  return {
    ok: r1.length > 0 && r2.length > 0 && missing.length === 0,
    r1: r1.map(({ scope, rev, name }) => ({ scope, rev, name })),
    r2: r2.map(({ scope, rev, name }) => ({ scope, rev, name })),
    missing,
  };
}

/** 读取目录里的 R1/R2 报告；目录不存在时返回空数组（P6 快照已删是合法状态）。 */
export function readReportEntries(dir, { deep = false } = {}) {
  if (!existsSync(dir)) return [];
  const pattern = deep ? /^.+-(?:r1|r2)-rev\d+(?:-report)?\.md$/ : /-r[12]-rev\d+-report\.md$/;
  const strip = (name) => name.replace(/-report\.md$/, ".md");
  return readdirSync(dir)
    .filter((name) => pattern.test(name))
    .map((name) => ({ name: strip(name), text: readFileSync(path.join(dir, name), "utf8") }));
}

const MANIFEST_RE = /^manifest-(r1|r2)-rev(\d+)\.md$/;

/** 从 manifest 的 `## Scope ownership` 小节取 scope 名（跳过「未归属」）。 */
export function scopesFromManifest(text) {
  const start = text.search(/^## Scope ownership\s*$/m);
  if (start < 0) {
    return new Set();
  }
  const scopes = new Set();
  for (const line of text.slice(start).split(/\r?\n/).slice(1)) {
    if (/^## /.test(line)) {
      break;
    }
    const matched = /^### (.+?) \(\d+\)\s*$/.exec(line);
    if (matched && matched[1].trim() !== "未归属") {
      scopes.add(matched[1].trim());
    }
  }
  return scopes;
}

/** Scope names are regular expressions only in the scope-config consumers;
 * exported archive entries are deliberately not used as patterns here.
 *
 * 最新 manifest 声明的 scope 集合（按 phase 取 rev 最大的一份）。
 *
 * `.review-diffs` 会被 P6 删除，但会话中途失败时会把旧会话的报告留到下一次；
 * 门控与归档因此只认当前 manifest 的 scope，避免把 `plugin-panel@rev6` 这类
 * 别的会话报告算进本轮（2026-12-11 实测）。没有 manifest 时返回空集，保持旧行为。
 */
export function readManifestScopes(dir, phase) {
  if (!existsSync(dir)) {
    return new Set();
  }
  const manifests = readdirSync(dir)
    .map((name) => MANIFEST_RE.exec(name))
    .filter((matched) => matched?.[1] === phase)
    .map((matched) => ({ name: matched[0], rev: Number(matched[2]) }))
    .sort((a, b) => b.rev - a.rev);
  if (manifests.length === 0) {
    return new Set();
  }
  try {
    return scopesFromManifest(readFileSync(path.join(dir, manifests[0].name), "utf8"));
  } catch {
    return new Set();
  }
}

/** 只保留当前 manifest 声明的 scope 报告；没有 manifest / 无归属时原样返回。 */
export function filterEntriesByManifestScopes(entries, dir) {
  const scopesByPhase = {
    r1: readManifestScopes(dir, "r1"),
    r2: readManifestScopes(dir, "r2"),
  };
  return filterEntriesByScopes(entries, scopesByPhase);
}

export function filterEntriesByScopes(entries, { r1: r1Scopes, r2: r2Scopes } = {}) {
  const output = [];
  for (const entry of entries) {
    const filename = entry.name;
    const phase = filename.includes("-r1-rev") ? "r1" : filename.includes("-r2-rev") ? "r2" : "";
    if (!phase) continue;
    const allowed = phase === "r1" ? r1Scopes : r2Scopes;
    const match = /^(.*)-(?:r1|r2)-rev\d+(?:-report)?\.md$/.exec(filename);
    if (!match) continue;
    if (!allowed || allowed.size === 0 || allowed.has(match[1])) output.push(entry);
  }
  return output;
}

/** 归档目录的 `scopes.json`（archive-review-reports 写入）：只认本次归档的 scope。 */
export function readArchiveScopes(archiveDir) {
  try {
    const manifestPath = path.join(
      archiveDir,
      fs.existsSync(path.join(archiveDir, "scope-manifest.json"))
        ? "scope-manifest.json"
        : "scopes.json",
    );
    const parsed = JSON.parse(readFileSync(manifestPath, "utf8"));
    return new Set(Array.isArray(parsed.scopes) ? parsed.scopes.map(String) : []);
  } catch {
    return new Set();
  }
}

function git(args) {
  const env = { ...process.env };
  for (const key of ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"]) {
    delete env[key];
  }
  return execFileSync("git", ["-c", "core.quotepath=false", ...args], {
    cwd: ROOT,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    maxBuffer: 16 * 1024 * 1024,
    env,
  });
}

/**
 * 快照是否仍描述**当前工作区**。
 *
 * 技能规定「每轮修复后 rev 递增全量重生成快照」，但纯文字规则会被跳过：
 * 2026-12-07 实测 rev2 快照在 02:41 生成、R1 修复在 04:1x 落地，随后直接派发了
 * R2。那一轮靠子代理自己 `git hash-object` 比对才发现快照过期（报告开头写了
 * 「快照时效说明」），换个较真的程度差一点的代理就是在审旧代码，而门禁照样
 * 返回 OK —— 假绿。
 *
 * 判据取快照 diff 的 `index <old>..<new>` 行右侧：它就是写入快照那一刻文件的
 * `git hash-object`。与当前工作区比对即可，毫秒级、无需重跑 git diff。
 *
 * @param {{name: string, file: string, base: string}[]} snapshots
 * @returns {{name: string, file: string, stale: boolean, reason: string}[]}
 */
export function evaluateSnapshotFreshness(snapshots) {
  const results = new Array(snapshots.length).fill(null);
  const toHash = [];
  snapshots.forEach((snapshot, index) => {
    const absolute = path.join(ROOT, snapshot.file);
    if (snapshot.deleted) {
      // 删除文件的快照：工作区里文件确实不存在才算一致；文件又出现则说明审查对象已变。
      if (existsSync(absolute)) {
        results[index] = {
          name: snapshot.name,
          file: snapshot.file,
          stale: true,
          reason: "deleted in snapshot but still exists in worktree",
        };
      }
      return;
    }
    const expected = snapshot.base;
    if (!expected) {
      // 新增文件（`new file mode`）没有 index 右侧的 blob 可比重算，跳过。
      return;
    }
    if (!existsSync(absolute)) {
      results[index] = {
        name: snapshot.name,
        file: snapshot.file,
        stale: true,
        reason: "file no longer exists (snapshot references a deleted path)",
      };
      return;
    }
    toHash.push({ snapshot, expected, index });
  });
  if (toHash.length > 0) {
    let hashes = null;
    try {
      const batch = gitWithInput(
        ["hash-object", "--stdin-paths"],
        `${toHash.map((entry) => entry.snapshot.file).join("\n")}\n`,
      );
      const lines = batch
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean);
      if (lines.length === toHash.length) hashes = lines;
    } catch {
      hashes = null;
    }
    toHash.forEach(({ snapshot, expected, index }, batchIndex) => {
      let actual = hashes?.[batchIndex] ?? null;
      if (!actual) {
        try {
          actual = git(["hash-object", "--", snapshot.file]).trim();
        } catch {
          results[index] = {
            name: snapshot.name,
            file: snapshot.file,
            stale: true,
            reason: "file no longer exists (snapshot references a deleted path)",
          };
          return;
        }
      }
      const stale = !actual.startsWith(expected) && !expected.startsWith(actual);
      results[index] = {
        name: snapshot.name,
        file: snapshot.file,
        stale,
        reason: stale ? `snapshot ${expected.slice(0, 9)} vs worktree ${actual.slice(0, 9)}` : "",
      };
    });
  }
  return results.filter(Boolean);
}

function gitWithInput(args, input) {
  const env = { ...process.env };
  for (const key of ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"]) {
    delete env[key];
  }
  return execFileSync("git", ["-c", "core.quotepath=false", ...args], {
    cwd: ROOT,
    encoding: "utf8",
    stdio: ["pipe", "pipe", "pipe"],
    input,
    maxBuffer: 16 * 1024 * 1024,
    env,
  });
}

/** 快照文件名里的阶段与 rev：`<file>-<phase>-rev<N>.diff`。 */
export function parseSnapshotName(name) {
  const match = SNAPSHOT_RE.exec(name);
  return match ? { phase: match[2], rev: Number(match[3]) } : null;
}

/**
 * 每个文件只保留**本阶段最新 rev** 的快照。
 *
 * 为什么不再校验历史 rev：技能要求每轮修复后重生成快照，历史 rev 记录的是旧代码，
 * 天然与当前工作树不同。2026-12-09 实测：按全部 rev 校验时，每轮修复都要把
 * rev1..revN 全量重生成一遍（约 55 次快照生成），且所有 rev 内容完全相同，
 * 复审报告反复把它当异常记录。审查只看最新 rev，新鲜度也只该校验它。
 */
export function latestSnapshotEntries(entries) {
  const latest = new Map();
  for (const entry of entries) {
    const parsed = parseSnapshotName(entry.name);
    if (!parsed) {
      continue;
    }
    const key = `${entry.file}::${parsed.phase}`;
    const prev = latest.get(key);
    if (!prev || parsed.rev > prev.rev) {
      latest.set(key, { ...entry, phase: parsed.phase, rev: parsed.rev });
    }
  }
  return [...latest.values()];
}

/** 扫描目录里的快照 diff，抽出「仓库相对路径 + 期望 blob」。 */
export function readSnapshotEntries(dir) {
  if (!existsSync(dir)) {
    return [];
  }
  const entries = [];
  for (const name of readdirSync(dir)) {
    if (!SNAPSHOT_RE.test(name)) {
      continue;
    }
    const text = readFileSync(path.join(dir, name), "utf8");
    const target = TARGET_LINE_RE.exec(text);
    const oldPath = OLD_PATH_LINE_RE.exec(text);
    const index = INDEX_LINE_RE.exec(text);
    // 删除文件是 `+++ /dev/null`（无 target），用 `--- a/<path>` 取路径并标记 deleted：
    // 否则旧 rev 的修改快照会被当成该文件最新快照，删除后会误报 stale。
    const file = target ? target[1] : oldPath ? oldPath[1] : null;
    if (!file) {
      continue;
    }
    const deleted = !target;
    const parsed = parseSnapshotName(name);
    entries.push({
      name,
      file,
      base: deleted ? "" : index ? index[2] : "",
      deleted,
      phase: parsed?.phase ?? "",
      rev: parsed?.rev ?? 0,
    });
  }
  return entries;
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[review-gate] ${String(error)}`);
    console.error(
      "usage: node scripts/check-review-gate.mjs --phase r1|r2|exit|p6 [--dir .review-diffs] [--progress <file>]",
    );
    process.exit(1);
  }
  if (
    options.phase !== "r1" &&
    options.phase !== "r2" &&
    options.phase !== "exit" &&
    options.phase !== "p6"
  ) {
    console.error(
      `[review-gate] unsupported phase: ${options.phase} (expected r1, r2, exit or p6)`,
    );
    process.exit(1);
  }
  if (options.phase === "r1") {
    const progress = options.progress ?? findLatestProgressFile(ROOT);
    if (!progress || !existsSync(progress)) {
      console.error("[review-gate] progress file not found; pass --progress <file>.");
      process.exit(1);
    }
    const text = readFileSync(progress, "utf8");
    if (!hasP3P4Approval(text)) {
      console.error(
        [
          "[review-gate] P3→P4 user approval missing; R1 must not start.",
          `  progress: ${progress}`,
          '  add: "- P3→P4 用户批准：是（YYYY-MM-DD）" after the user approves,',
          '  or "- P3→P4 用户批准：不需要（用户已明确授权直接收尾）".',
        ].join("\n"),
      );
      process.exit(1);
    }
    console.log(`[review-gate] OK (P3→P4 approved in ${path.relative(ROOT, progress)})`);
    return;
  }
  if (options.phase === "p6") {
    const progress = options.progress ?? findLatestProgressFile(ROOT);
    if (!progress || !existsSync(progress)) {
      console.error("[review-gate] progress file not found; pass --progress <file>.");
      process.exit(1);
    }
    const isDeepening = path
      .dirname(progress)
      .endsWith(path.join("architecture", "deepening", "current"));
    const archiveDir = isDeepening
      ? path.join(
          path.dirname(path.dirname(progress)),
          "reviews",
          `${path.basename(progress, ".md")}-deepening`,
          "reviews",
          path.basename(progress, ".md"),
        )
      : path.join(path.dirname(progress), "reviews", path.basename(progress, ".md"));
    // Round evidence owns the scope manifest; the raw R1/R2 names sit in the
    // per-progress directory. The normalizer keeps other gates' naming contract.
    const archiveScopes = readArchiveScopes(
      isDeepening ? archivedRoundDir(path.dirname(progress), ROOT) : archiveDir,
    );
    const archived = readReportEntries(archiveDir, { deep: isDeepening });
    const result = evaluateArchiveGate(
      filterEntriesByManifestScopes(readReportEntries(options.dir), options.dir),
      filterEntriesByScopes(archived, {
        r1: archiveScopes,
        r2: archiveScopes,
      }),
    );
    if (!result.ok) {
      console.error("[review-gate] P6 archive blocked: latest R1/R2 reports must be archived.");
      console.error(`  progress: ${path.relative(ROOT, progress)}`);
      console.error(`  archive:  ${path.relative(ROOT, archiveDir)}`);
      if (result.r1.length === 0) {
        console.error("  no R1 report found (snapshot or archive)");
      }
      if (result.r2.length === 0) {
        console.error("  no R2 report found (snapshot or archive)");
      }
      for (const name of result.missing) {
        console.error(`  missing from archive: ${name}`);
      }
      console.error(
        "  hint: node adlo/scripts/archive-review-reports.mjs --progress <progress.md> --cleanup",
      );
      process.exit(1);
    }
    const completion = evaluateProgressCompletionGate(readFileSync(progress, "utf8"));
    if (!completion.ok) {
      console.error(
        "[review-gate] P6 blocked: progress file still contains unfilled template placeholders.",
      );
      console.error(`  progress: ${path.relative(ROOT, progress)}`);
      for (const issue of completion.issues) {
        console.error(`  - ${path.relative(ROOT, progress)}:${issue.line}: ${issue.reason}`);
      }
      console.error(
        "  hint: mark item headings [x], set statuses to 已完成, and fill remaining template fields before P6.",
      );
      process.exit(1);
    }
    console.log(
      `[review-gate] OK (P6 archive: ${result.r1.length} R1 + ${result.r2.length} R2 reports in ${path.relative(ROOT, archiveDir)}; progress complete)`,
    );
    return;
  }
  if (!existsSync(options.dir)) {
    console.error(`[review-gate] review dir not found: ${options.dir}`);
    process.exit(1);
  }
  // Deepening evidence lives in the dated review center. Keep its progress
  // and reports in separate subdirectories, but validate both gates together.
  const deepeningProgress = options.progress ?? findLatestProgressFile(ROOT);
  const deepeningRound =
    deepeningProgress && isDeepeningRoundProgress(deepeningProgress, ROOT)
      ? archivedRoundDir(deepeningProgress, ROOT)
      : null;
  const archiveEntries = deepeningRound
    ? readReportEntries(
        path.join(deepeningRound, "reviews", path.basename(deepeningProgress, ".md")),
        { deep: true },
      )
    : [];
  const scopes = deepeningRound ? readArchiveScopes(deepeningRound) : null;
  const archivedReports = scopes
    ? filterEntriesByScopes(archiveEntries, { r1: scopes, r2: scopes })
    : archiveEntries;
  const entries = filterEntriesByManifestScopes(readReportEntries(options.dir), options.dir);
  const phaseReviewEntries = archivedReports.length ? [...entries, ...archivedReports] : entries;
  // 快照过期 = 审查对象不是当前代码。只校验**本阶段最新 rev**：历史 rev 天然
  // 对应旧代码；R2 阶段也不再看 R1 的快照（审查对象已换成 R2 那批）。
  const snapshotPhase = options.phase === "r1" ? "r1" : "r2";
  const snapshotEntries = readSnapshotEntries(options.dir);
  const phaseEntries = snapshotEntries.filter((entry) => entry.phase === snapshotPhase);
  const latestEntries = latestSnapshotEntries(phaseEntries);
  const stale = evaluateSnapshotFreshness(latestEntries).filter((item) => item.stale);
  if (stale.length > 0) {
    console.error(
      "[review-gate] snapshots are stale: the reviewed code is not the current worktree.",
    );
    for (const item of stale) {
      console.error(`  - ${item.name} (${item.file}): ${item.reason}`);
    }
    const nextRev = Math.max(1, ...phaseEntries.map((entry) => entry.rev)) + 1;
    console.error(
      `  hint: node adlo/scripts/review-snapshot.mjs --phase ${snapshotPhase} --rev ${nextRev} --scopes <scope-file>`,
    );
    console.error(
      "        only the latest rev per file is compared, so history does not need regenerating.",
    );
    process.exit(1);
  }
  if (options.phase === "exit") {
    const result = evaluateExitGate(phaseReviewEntries);
    if (!result.ok) {
      console.error("[review-gate] P4 exit blocked: R1 and R2 must both be at zero.");
      if (result.r1.scopes.length === 0) {
        console.error("  no *-r1-rev*-report.md found in the review dir");
      }
      for (const { scope, rev } of result.r1.failing) {
        console.error(`  ${scope} rev${rev}: latest R1 report is not at "需修复项：0"`);
      }
      if (result.r2.scopes.length === 0) {
        console.error("  no *-r2-rev*-report.md found in the review dir (R2 not dispatched?)");
      }
      for (const { scope, rev } of result.r2.failing) {
        console.error(`  ${scope} rev${rev}: latest R2 report is not at "需修复项：0"`);
      }
      for (const { scope, rev, errors } of [...result.r1.invalid, ...result.r2.invalid]) {
        console.error(`  ${scope} rev${rev}: report structure invalid`);
        for (const error of errors) console.error(`    - ${error}`);
      }
      process.exit(1);
    }
    const progress = options.progress ?? findLatestProgressFile(ROOT);
    const progressText = progress && existsSync(progress) ? readFileSync(progress, "utf8") : "";
    const ledger = evaluateP5LedgerGate(entries, progressText);
    if (!ledger.ok) {
      console.error(
        "[review-gate] P4 exit blocked: review reports carry P5 ledger items but the progress P5 待办台账 table is empty.",
      );
      if (!progress || !existsSync(progress)) {
        console.error("  progress file not found; pass --progress <file>.");
      } else {
        console.error(`  progress: ${path.relative(ROOT, progress)}`);
      }
      for (const item of ledger.items) {
        console.error(`  - ${item.scope}@rev${item.rev}: ${item.item}`);
      }
      console.error(
        [
          '  fill "## P5 待办台账（P4 发现、留待 P5）" with one row per item, or remove stale report lines before exit.',
          "  paste-ready template:",
          "  ## P5 待办台账（P4 发现、留待 P5）",
          "",
          "  | 文件 / 事实 | 修法 | 来源 |",
          "  | --- | --- | --- |",
          "  | <file / fact> | <P5 fix> | <scope@rev> |",
        ].join("\n"),
      );
      process.exit(1);
    }
    console.log(
      `[review-gate] OK (P4 exit: R1 zero ${result.r1.scopes
        .map(({ scope, rev }) => `${scope}@rev${rev}`)
        .join(", ")}; R2 zero ${result.r2.scopes
        .map(({ scope, rev }) => `${scope}@rev${rev}`)
        .join(", ")})`,
    );
    return;
  }
  const result = evaluateR1ZeroGate(phaseReviewEntries);
  if (!result.ok) {
    console.error("[review-gate] R1 is not at zero; R2 must not start.");
    if (result.scopes.length === 0) {
      console.error("  no *-r1-rev*-report.md found in the review dir");
    }
    for (const { scope, rev } of result.failing) {
      console.error(`  ${scope} rev${rev}: latest R1 report is not at "需修复项：0"`);
    }
    for (const { scope, rev, errors } of result.invalid) {
      console.error(`  ${scope} rev${rev}: report structure invalid`);
      for (const error of errors) console.error(`    - ${error}`);
    }
    console.error(
      [
        "  hint: after fixing R1 findings, write a targeted confirmation as <scope>-r1-rev<N+1>-report.md.",
        "        The report prefix follows the current phase, not the review content; only after this gate passes",
        "        may you dispatch <scope>-r2-rev<N>-report.md.",
      ].join("\n"),
    );
    process.exit(1);
  }
  console.log(
    `[review-gate] OK (R1 zero: ${result.scopes.map(({ scope, rev }) => `${scope}@rev${rev}`).join(", ")})`,
  );
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
