#!/usr/bin/env node
/**
 * 发布说明候选素材采集：把区间提交、GitHub 查询结果、进度摘要与状态、
 * 改动路径及旧版存在性汇总为 UTF-8 临时报告，供发版第 5 步阅读与溯源。
 *
 * 用法：
 *   pnpm --dir adlo run release:notes:collect -- --tag v0.1.8 [--out <path>]
 *   node scripts/release-notes-collect.mjs --tag v0.1.8 [--out <path>]
 */
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(HERE, "..", "..");
export const GITHUB_REPO = "K-irito02/Adlo";
export const SOURCE_GROUPS = [
  { label: "frontend app", path: "adlo/frontend/src/app" },
  { label: "Rust crates", path: "adlo/crates" },
  { label: "Rust app", path: "adlo/src-tauri/src" },
];
const PROGRESS_ROOTS = [
  { label: "root-cause-to-close", path: "docs/root-cause-to-close" },
  { label: "architecture/deepening", path: "docs/architecture/deepening" },
];
const PROGRESS_ROOT_PATHS = PROGRESS_ROOTS.map((root) => root.path);

/** tag 日期往前一天作为 issue / PR 查询起点，避免时区或边界漏项。 */
export function computeSinceDate(isoDate) {
  const datePart = String(isoDate ?? "").slice(0, 10);
  const ms = Date.parse(`${datePart}T00:00:00Z`);
  if (!Number.isFinite(ms)) throw new Error(`invalid ISO date: ${isoDate}`);
  return new Date(ms - 24 * 60 * 60 * 1000).toISOString().slice(0, 10);
}

/** 解析月度 README 的事项表行：`| YYYY-MM-DD | [name](href) | summary |`。 */
export function parseProgressRows(markdown) {
  const rows = [];
  for (const raw of String(markdown ?? "").split(/\r?\n/)) {
    const match =
      /^\|\s*(\d{4}-\d{2}-\d{2})\s*\|\s*\[([^\]]+)\]\(([^)]+)\)\s*\|\s*(.*?)\s*\|\s*$/.exec(
        raw.trim(),
      );
    if (!match) continue;
    rows.push({ date: match[1], name: match[2], href: match[3], summary: match[4] });
  }
  return rows;
}

/** 提取 progress 文件里顶层事项状态行（`- 状态：` 顶格，忽略缩进的根因字段），去重并保留顺序。 */
export function extractProgressStatuses(text) {
  const statuses = [];
  const seen = new Set();
  const known = /^(已完成|完成|待用户确认|待处理|进行中|已解决|代码完成)/;
  for (const match of String(text ?? "").matchAll(/^- 状态：([^|\r\n]+?)\s*(?:\||$)/gm)) {
    const status = match[1].trim();
    if (!status || !known.test(status) || seen.has(status)) continue;
    seen.add(status);
    statuses.push(status);
  }
  return statuses;
}

function splitLines(text) {
  return String(text ?? "")
    .split(/\r?\n/)
    .map((line) => line.trimEnd())
    .filter((line) => line.length > 0);
}

function runGit(args) {
  const result = spawnSync("git", args, { cwd: REPO_ROOT, encoding: "utf8", timeout: 30_000 });
  if (result.error) throw result.error;
  if (result.status !== 0) return null;
  return (result.stdout ?? "").replace(/\r?\n$/, "");
}

export function defaultRunGh(args) {
  const result = spawnSync("gh", args, { cwd: REPO_ROOT, encoding: "utf8", timeout: 30_000 });
  if (result.error) return { ok: false, error: result.error.message, stdout: "" };
  if (result.status !== 0) {
    const firstLine =
      `${result.stderr ?? ""}\n${result.stdout ?? ""}`
        .split(/\r?\n/)
        .map((line) => line.trim())
        .find(Boolean) ?? `exit ${result.status}`;
    return { ok: false, error: firstLine, stdout: result.stdout ?? "" };
  }
  return { ok: true, error: null, stdout: result.stdout ?? "" };
}

/**
 * 拆出完成时间早于或等于上一 tag 提交（`closedAt` / `mergedAt` <= tag 提交时间）的条目：
 * 它们属于上一正式版，不计入本版候选；缺少或非法时间戳的条目保留，避免静默丢失。
 */
export function splitCompletedBefore(result, boundaryIso) {
  const boundaryMs = Date.parse(String(boundaryIso ?? ""));
  if (!result?.ok || !Number.isFinite(boundaryMs)) {
    return { current: result, prior: [] };
  }
  const current = [];
  const prior = [];
  for (const item of result.items ?? []) {
    const when = item.closedAt ?? item.mergedAt ?? "";
    const ms = Date.parse(String(when));
    if (when && Number.isFinite(ms) && ms <= boundaryMs) prior.push(item);
    else current.push(item);
  }
  return { current: { ...result, items: current }, prior };
}

/** 查询关闭 issue 或合并 PR；失败与空结果分别标记，供报告如实记录来源缺口。 */
export function queryGithubList(kind, { since, repo = GITHUB_REPO, run = defaultRunGh } = {}) {
  const args =
    kind === "issues"
      ? [
          "issue",
          "list",
          "--repo",
          repo,
          "--state",
          "closed",
          "--search",
          `closed:>=${since} -label:ci-failure`,
          "--limit",
          "100",
          "--json",
          "number,title,closedAt,url",
        ]
      : [
          "pr",
          "list",
          "--repo",
          repo,
          "--state",
          "merged",
          "--base",
          "main",
          "--search",
          `merged:>=${since}`,
          "--limit",
          "100",
          "--json",
          "number,title,mergedAt,url",
        ];
  const result = run(args);
  if (!result?.ok) {
    return { ok: false, error: result?.error ?? "gh command failed", items: [] };
  }
  try {
    const parsed = JSON.parse(result.stdout || "[]");
    if (!Array.isArray(parsed)) {
      return { ok: false, error: "gh returned non-array JSON", items: [] };
    }
    return { ok: true, error: null, items: parsed };
  } catch (error) {
    return { ok: false, error: `gh returned invalid JSON: ${error.message}`, items: [] };
  }
}

function monthDirectories(rootDir, minMonth) {
  if (!existsSync(rootDir)) return [];
  return readdirSync(rootDir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && /^\d{4}-\d{2}$/.test(entry.name))
    .map((entry) => entry.name)
    .filter((name) => !minMonth || name >= minMonth)
    .sort();
}

function progressEntryPath(rootPath, month, href) {
  const relDir = dirname(join(rootPath, month, "README.md")).replace(/\\/g, "/");
  return `${relDir}/${href.replace(/^\.\//, "")}`;
}

/**
 * 收集区间内进度摘要：
 * - `changedPaths` 为 `tag..HEAD` 实际改动过的文件集合时，只保留其中的进度文件，
 *   避免把上一版已发布的进度行标成「区间内」；
 * - 首版（无 tag）传 null，按日期窗口收集全部。
 */
export function collectProgress(repoRoot, { minDate, minMonth, changedPaths = null }) {
  const changed = changedPaths ? new Set(changedPaths) : null;
  const groups = [];
  for (const root of PROGRESS_ROOTS) {
    const absRoot = join(repoRoot, root.path);
    for (const month of monthDirectories(absRoot, minMonth)) {
      const readmeAbs = join(absRoot, month, "README.md");
      if (!existsSync(readmeAbs)) continue;
      const rows = parseProgressRows(readFileSync(readmeAbs, "utf8")).filter((row) => {
        if (minDate && row.date < minDate) return false;
        if (changed && !changed.has(progressEntryPath(root.path, month, row.href))) return false;
        return true;
      });
      if (rows.length === 0) continue;
      const items = rows.map((row) => {
        const relDir = dirname(join(root.path, month, "README.md"));
        const href = row.href.replace(/^\.\//, "");
        const progressAbs = join(repoRoot, relDir, href);
        const exists = existsSync(progressAbs);
        const statuses = exists ? extractProgressStatuses(readFileSync(progressAbs, "utf8")) : [];
        return { ...row, exists, statuses };
      });
      groups.push({ root: root.path, month, items });
    }
  }
  return groups;
}

function collectChanged(tag) {
  const sourcePaths = SOURCE_GROUPS.map((group) => group.path);
  const groups = SOURCE_GROUPS.map((group) => ({ ...group, files: [] }));
  if (!tag) {
    const tracked = splitLines(runGit(["ls-files", "--", ...sourcePaths]) ?? "");
    for (const file of tracked) {
      const group = groups.find((candidate) => file.startsWith(`${candidate.path}/`));
      if (group) group.files.push({ path: file, status: "first" });
    }
    return groups;
  }
  const oldFiles = new Set(
    splitLines(runGit(["ls-tree", "-r", "--name-only", tag, "--", ...sourcePaths]) ?? ""),
  );
  const changed = splitLines(
    runGit(["diff", "--name-only", `${tag}..HEAD`, "--", ...sourcePaths]) ?? "",
  );
  for (const file of changed) {
    const group = groups.find((candidate) => file.startsWith(`${candidate.path}/`));
    if (group) group.files.push({ path: file, status: oldFiles.has(file) ? "changed" : "new" });
  }
  for (const group of groups) group.files.sort((a, b) => a.path.localeCompare(b.path));
  return groups;
}

function resolveRange(tagOption) {
  const head = runGit(["rev-parse", "--short", "HEAD"]) ?? "";
  const tag = tagOption ?? runGit(["describe", "--tags", "--abbrev=0"]);
  if (tag) {
    const commit = runGit(["rev-parse", "--verify", `refs/tags/${tag}^{commit}`]);
    if (!commit) throw new Error(`tag not found: ${tag}`);
  }
  const firstRelease = !tag;
  const tagDate = tag
    ? runGit(["log", "-1", "--format=%cI", tag])
    : (runGit(["log", "--reverse", "--format=%cI"]) ?? "").split(/\r?\n/).find(Boolean);
  if (!tagDate) throw new Error("cannot determine tag date or first commit date");
  return {
    tag: tag ?? null,
    tagDate,
    tagDay: tagDate.slice(0, 10),
    since: computeSinceDate(tagDate),
    head,
    firstRelease,
  };
}

function formatGhList(label, result, prior = []) {
  const lines = [];
  if (!result.ok) lines.push(`- ${label}：查询失败 — ${result.error}`);
  else if (result.items.length === 0) lines.push(`- ${label}：0 条（已查询，空结果）`);
  else {
    lines.push(`- ${label}：${result.items.length} 条`);
    for (const item of result.items) {
      const when = item.closedAt ?? item.mergedAt ?? "";
      lines.push(
        `  - #${item.number} ${item.title}${when ? ` (${when})` : ""}${item.url ? ` ${item.url}` : ""}`,
      );
    }
  }
  if (prior.length > 0) {
    lines.push(
      `- ${label} 已排除：${prior.length} 条（完成时间早于或等于上一 tag 提交，属于上一正式版）：` +
        prior.map((item) => `#${item.number}`).join(" "),
    );
  }
  return lines;
}

/** 组装 Markdown 候选报告（纯函数，便于测试）。 */
export function buildCollectReport(data) {
  const lines = [];
  const range = data.tag ? `${data.tag}..HEAD` : "首个版本（无 tag）";
  lines.push(`# Release notes 采集报告 — ${range}`);
  lines.push("");
  lines.push(`- previous tag: ${data.tag ?? "(none)"}`);
  lines.push(`- tag date: ${data.tagDate}`);
  lines.push(`- query since: ${data.since} (tag 日期往前一天)`);
  lines.push(`- HEAD: ${data.head}`);
  lines.push(`- first release: ${data.firstRelease ? "yes" : "no"}`);
  lines.push("");
  lines.push(
    "> 本文件是内部候选素材与溯源底稿，不是用户可见发布说明；来源缺口写入 release commit 正文或发版记录，不写进发布说明。",
  );
  lines.push("");
  lines.push("## GitHub 查询");
  lines.push(...formatGhList("closed issues", data.issues, data.priorIssues ?? []));
  lines.push(...formatGhList("merged PRs", data.prs, data.priorPrs ?? []));
  lines.push("");
  lines.push(`## 区间提交 (${data.commits.length})`);
  if (data.commits.length === 0) lines.push("- （无）");
  for (const commit of data.commits) lines.push(`- ${commit}`);
  lines.push("");
  const progressCount = data.progress.reduce((sum, group) => sum + group.items.length, 0);
  lines.push(`## 区间进度摘要 (${progressCount})`);
  if (progressCount === 0) lines.push("- （区间内未改动任何进度文件）");
  for (const group of data.progress) {
    lines.push(`### ${group.root}/${group.month}`);
    for (const item of group.items) {
      lines.push(`- ${item.date} [${item.name}](${item.href}) — ${item.summary}`);
      if (!item.exists) lines.push("  - （进度文件缺失）");
      if (item.statuses.length > 0) lines.push(`  - 状态：${item.statuses.join(" / ")}`);
    }
  }
  lines.push("");
  const changedCount = data.changed.reduce((sum, group) => sum + group.files.length, 0);
  lines.push(`## 改动路径 (${changedCount})`);
  lines.push("> changed = 旧版路径存在；new = 旧版路径不存在；first = 首个版本无旧版基准。");
  for (const group of data.changed) {
    lines.push(`### ${group.label} (${group.path}, ${group.files.length})`);
    if (group.files.length === 0) lines.push("- （无）");
    for (const file of group.files) lines.push(`- ${file.path} [${file.status}]`);
  }
  lines.push("");
  return `${lines.join("\n")}`;
}

function parseArgs(argv) {
  const args = argv.filter((arg) => arg !== "--");
  const out = { tag: null, out: null };
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "--tag" && args[i + 1]) {
      out.tag = args[i + 1];
      i += 1;
    } else if (arg.startsWith("--tag=")) {
      out.tag = arg.slice("--tag=".length);
    } else if (arg === "--out" && args[i + 1]) {
      out.out = args[i + 1];
      i += 1;
    } else if (arg.startsWith("--out=")) {
      out.out = arg.slice("--out=".length);
    }
  }
  return out;
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  const range = resolveRange(options.tag);
  const commitRange = range.tag ? `${range.tag}..HEAD` : "HEAD";
  const commits = splitLines(runGit(["log", commitRange, "--pretty=format:%h %s"]) ?? "");
  const issueResult = queryGithubList("issues", { since: range.since });
  const prResult = queryGithubList("prs", { since: range.since });
  const issueSplit = splitCompletedBefore(issueResult, range.tag ? range.tagDate : null);
  const prSplit = splitCompletedBefore(prResult, range.tag ? range.tagDate : null);
  const issues = issueSplit.current;
  const prs = prSplit.current;
  const changedProgressPaths = range.tag
    ? new Set(
        splitLines(
          runGit(["diff", "--name-only", `${range.tag}..HEAD`, "--", ...PROGRESS_ROOT_PATHS]) ?? "",
        ),
      )
    : null;
  const progress = collectProgress(REPO_ROOT, {
    minDate: range.tagDay,
    minMonth: range.tagDay.slice(0, 7),
    changedPaths: changedProgressPaths,
  });
  const changed = collectChanged(range.tag);
  const markdown = buildCollectReport({
    ...range,
    commits,
    issues,
    prs,
    priorIssues: issueSplit.prior,
    priorPrs: prSplit.prior,
    progress,
    changed,
  });
  const outPath = options.out
    ? resolve(REPO_ROOT, options.out)
    : join(tmpdir(), `release-notes-collect-${range.tag ?? "first"}.md`);
  writeFileSync(outPath, markdown, "utf8");
  const issueSummary = issues.ok ? String(issues.items.length) : "ERR";
  const prSummary = prs.ok ? String(prs.items.length) : "ERR";
  console.log(
    `[release:notes:collect] wrote ${outPath} ` +
      `(tag=${range.tag ?? "first"}, commits=${commits.length}, issues=${issueSummary}, prs=${prSummary})`,
  );
}

const isMain =
  process.argv[1] && resolve(process.argv[1]) === resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(
      `[release:notes:collect] ${error instanceof Error ? error.message : String(error)}`,
    );
    process.exit(1);
  }
}
