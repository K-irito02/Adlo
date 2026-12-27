/**
 * 进度索引生成器（root-cause-to-close 与 architecture-deepening 各自独立根）。
 *
 * 为什么需要：`docs/root-cause-to-close/<月>/README.md` 与
 * `docs/architecture/deepening/current/<轮次>/README.md` 的索引表此前由每个会话手动追加，
 * 两条分支各加一行时会在同一位置产生冲突（2026-12-10 实测：本轮合并的冲突正是它，
 * 而解决冲突时既不能脚本写盘、`edit` 又需要逐字匹配整行 CJK）。
 *
 * 现在索引是**派生文件**：从同目录的 `progress-*.md` 生成，排序按文件名（日期+时间）。
 * 合并冲突的处理因此变成「取任一侧 + 重跑本脚本」——对侧那一行会因为它的 progress 文件
 * 还在而自动回来。
 *
 * 摘要来源优先级：
 *   1. progress 文件里的 `> 摘要：<一句话>`（新文件应有；模板已带）
 *   2. 现有 README 表格里同一文件的摘要（保留历史手写内容）
 *   3. `（未登记摘要）`（`--check` 会以「缺摘要」报错，推动新文件补上）
 *
 * 用法：
 *   node scripts/docs-index.mjs            # 重写所有月份索引
 *   node scripts/docs-index.mjs --check    # 只校验（CI/门禁用），不写盘
 *   node scripts/docs-index.mjs --month <轮次> [--check]
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..", "..");
/** 每个技能各用独立进度根与月份索引默认标题，互不混写。 */
export const INDEX_ROOTS = [
  { dir: "docs/root-cause-to-close", title: "根因排查 / 收尾记录" },
  { dir: "docs/architecture/deepening/current", title: "架构加深记录" },
];

export function isDeepeningRoundProgress(progress, root = repoRoot) {
  const relative = path.relative(root, progress);
  if (path.isAbsolute(relative)) return false;
  const segments = relative.split(/[\\/]/);
  return (
    segments.length === 6 &&
    segments.slice(0, 4).join("/") === "docs/architecture/deepening/current" &&
    /^progress-\d{4}-\d{2}-\d{2}-\d{6}\.md$/.test(segments[5])
  );
}

const PROGRESS_PATTERN = /^progress-(\d{4}-\d{2}-\d{2})-(\d{6})\.md$/;
const TABLE_HEADER = ["| 日期 | 进度文件 | 摘要 |", "| --- | --- | --- |"];
const PLACEHOLDER = "（未登记摘要）";
const SUMMARY_PATTERN = /^>\s*摘要[：:]\s*(.+?)\s*$/;

/** 写入模式的结束摘要：无变化也要打印，调用方不必再靠静默猜测是否跑过。 */
export function formatRunSummary({ written = 0, unchanged = 0 } = {}) {
  return `[docs-index] ${written} written, ${unchanged} unchanged`;
}

/** 单行化并转义表格分隔符：摘要里出现 `|` 会把表格撑坏。 */
export function normalizeSummary(text) {
  return String(text).replace(/\r?\n/g, " ").replace(/\|/g, "\\|").trim();
}

/** 从 progress 文件读 `> 摘要：`（取第一条）。 */
export function readProgressSummary(filePath) {
  let text;
  try {
    text = fs.readFileSync(filePath, "utf8");
  } catch {
    return null;
  }
  for (const line of text.split(/\r?\n/)) {
    const matched = SUMMARY_PATTERN.exec(line.trim());
    if (matched) {
      const summary = normalizeSummary(matched[1]);
      return summary.length > 0 ? summary : null;
    }
  }
  return null;
}

/**
 * 解析现有 README：找出「进度表」块（含 progress 链接的连续表格行），
 * 返回表格之前的原文前缀，以及 `文件名 → 摘要`。
 *
 * 刻意不依赖表头文字：历史月份用过 `| 文件 | 说明 |`，新格式是 `| 日期 | 进度文件 | 摘要 |`。
 * 统一做法是「找到含 progress 链接的那一行 → 向上/向下扩成表格块」，这样任何旧表都能被
 * 原地替换，而不是在文件末尾再追加一张表。
 */
export function parseExistingIndex(text) {
  const lines = text.split(/\r?\n/);
  const summaries = new Map();
  const isTableLine = (line) => line.trimStart().startsWith("|");
  const dataRow = /\[[^\]]*progress-\d{4}-\d{2}-\d{2}-\d{6}\.md\]/;
  const dataRowIndex = lines.findIndex((line) => isTableLine(line) && dataRow.test(line));
  if (dataRowIndex === -1) {
    return { preamble: lines, summaries };
  }
  let blockStart = dataRowIndex;
  while (blockStart > 0 && isTableLine(lines[blockStart - 1])) {
    blockStart -= 1;
  }
  let blockEnd = dataRowIndex;
  while (blockEnd < lines.length && isTableLine(lines[blockEnd])) {
    blockEnd += 1;
  }
  for (let i = dataRowIndex; i < blockEnd; i += 1) {
    const cells = lines[i].split(/(?<!\\)\|/).map((cell) => cell.trim());
    const linkIndex = cells.findIndex((cell) => dataRow.test(cell));
    if (linkIndex === -1) {
      continue;
    }
    const name = path.basename(/\(([^)]+)\)/.exec(cells[linkIndex])?.[1] ?? "");
    const summary = cells.slice(linkIndex + 1, -1).join(" | ");
    if (name) {
      summaries.set(name, summary);
    }
  }
  return { preamble: lines.slice(0, blockStart), summaries };
}

/** 构建一个月份的索引文本；返回 { text, rows, problems }。 */
export function buildMonthIndex(
  monthDir,
  { existingText = null, defaultTitle = `# ${path.basename(monthDir)} 根因排查 / 收尾记录` } = {},
) {
  const readmePath = path.join(monthDir, "README.md");
  const existed =
    existingText ?? (fs.existsSync(readmePath) ? fs.readFileSync(readmePath, "utf8") : "");
  const crlf = existed.includes("\r\n");
  const parsed = parseExistingIndex(existed);
  // 表格前的前缀（标题/说明）原样保留，只裁掉首尾空行：不做归一化时每次生成可能多/少
  // 一个空行，`--check` 也就无法收敛为「一致」。
  const preamble = [...parsed.preamble];
  while (preamble.length > 0 && preamble[preamble.length - 1].trim() === "") {
    preamble.pop();
  }
  while (preamble.length > 0 && preamble[0].trim() === "") {
    preamble.shift();
  }
  const preambleText = preamble.length > 0 ? preamble : [defaultTitle];

  const progressFiles = fs
    .readdirSync(monthDir)
    .filter((name) => PROGRESS_PATTERN.test(name))
    .sort((a, b) => a.localeCompare(b));

  // 名字不匹配 `progress-YYYY-MM-DD-HHmmss.md` 的文件进不了上面的列表：索引里没有它，
  // 生成文本与 README 因此相等，`--check` 报不出缺行（2026-12-14 实测：
  // `progress-2026-12-13-2035.md` 从未进过月索引，`docs:index --check` 仍报 OK）。
  // 所以这里把「像 progress 文件但不是」的名字当问题报出来，而不是静默跳过。
  const misfiled = fs
    .readdirSync(monthDir)
    .filter((name) => name.startsWith("progress-") && name.endsWith(".md"))
    .filter((name) => !PROGRESS_PATTERN.test(name))
    .sort((a, b) => a.localeCompare(b));

  const rows = [];
  const problems = misfiled.map(
    (name) => `${name}: 文件名不符合 progress-YYYY-MM-DD-HHmmss.md（索引会漏掉它）`,
  );
  for (const name of progressFiles) {
    const matched = PROGRESS_PATTERN.exec(name);
    const date = matched[1];
    const fromFile = readProgressSummary(path.join(monthDir, name));
    const fromTable = parsed.summaries.get(name) ?? null;
    const summary = fromFile ?? fromTable ?? PLACEHOLDER;
    if (!fromFile && !fromTable) {
      problems.push(`${name}: 缺少 \`> 摘要：\`（索引表会显示占位符）`);
    }
    rows.push(`| ${date} | [${name}](./${name}) | ${summary} |`);
  }

  const known = new Set(progressFiles);
  for (const name of parsed.summaries.keys()) {
    if (!known.has(name)) {
      problems.push(`README 表格里的 ${name} 没有对应的 progress 文件（孤儿行）`);
    }
  }

  const lines = [...preambleText, "", ...TABLE_HEADER, ...rows, ""];
  const text = lines.join(crlf ? "\r\n" : "\n");
  return { text, rows, problems, readmePath };
}

/** `--check`：内容不一致或存在缺摘要/孤儿行时返回问题列表。 */
export function collectIndexProblems(monthDir, options = {}) {
  const { text, problems, readmePath } = buildMonthIndex(monthDir, options);
  const current = fs.existsSync(readmePath) ? fs.readFileSync(readmePath, "utf8") : "";
  if (current !== text) {
    problems.push(
      `${path.relative(repoRoot, readmePath)} 与 progress 文件不同步（跑 pnpm run docs:index）`,
    );
  }
  return problems;
}

function monthDirs(only, rootFilter = null) {
  const dirs = [];
  for (const root of INDEX_ROOTS.filter((entry) => !rootFilter || entry.dir === rootFilter)) {
    const indexRoot = path.join(repoRoot, root.dir);
    if (!fs.existsSync(indexRoot)) {
      continue;
    }
    if (only) {
      const monthDir = path.join(indexRoot, only);
      if (fs.existsSync(monthDir)) {
        dirs.push({ dir: monthDir, defaultTitle: `# ${only} ${root.title}` });
      }
      continue;
    }
    for (const entry of fs.readdirSync(indexRoot, { withFileTypes: true })) {
      if (entry.isDirectory() && /^\d{4}-\d{2}$/.test(entry.name)) {
        dirs.push({
          dir: path.join(indexRoot, entry.name),
          defaultTitle: `# ${entry.name} ${root.title}`,
        });
      }
    }
  }
  if (only && dirs.length === 0 && rootFilter) {
    dirs.push({
      dir: path.join(repoRoot, rootFilter, only),
      defaultTitle: `# ${only} ${INDEX_ROOTS.find((entry) => entry.dir === rootFilter)?.title ?? rootFilter}`,
    });
  } else if (only && dirs.length === 0) {
    dirs.push({
      dir: path.join(repoRoot, INDEX_ROOTS[0].dir, only),
      defaultTitle: `# ${only} ${INDEX_ROOTS[0].title}`,
    });
  }
  dirs.sort((a, b) => a.dir.localeCompare(b.dir));
  return dirs;
}

function main() {
  const args = process.argv.slice(2);
  const check = args.includes("--check");
  const monthFlag = args.indexOf("--month");
  const only = monthFlag >= 0 ? args[monthFlag + 1] : null;
  if (only && !/^[a-z0-9][a-z0-9._-]*$/i.test(only)) {
    console.error(`[docs-index] invalid --month: ${only}`);
    process.exit(1);
  }
  const rootFlag = args.indexOf("--root");
  const rootFilter = rootFlag >= 0 ? args[rootFlag + 1] : null;
  if (rootFilter && !INDEX_ROOTS.some((entry) => entry.dir === rootFilter)) {
    console.error(`[docs-index] invalid --root: ${rootFilter}`);
    process.exit(1);
  }
  if (only && !rootFilter && !/^\d{4}-\d{2}$/.test(only)) {
    // old month layout stays limited
    console.error(`[docs-index] invalid --month: ${only}`);
    process.exit(1);
  }

  let failed = false;
  let written = 0;
  let unchanged = 0;
  for (const { dir, defaultTitle } of monthDirs(only, rootFilter)) {
    if (!fs.existsSync(dir)) {
      if (!check && rootFilter) {
        fs.mkdirSync(dir, { recursive: true });
      } else {
        console.error(`[docs-index] missing progress directory: ${path.relative(repoRoot, dir)}`);
        failed = true;
        continue;
      }
    }
    if (check) {
      const problems = collectIndexProblems(dir, { defaultTitle });
      if (problems.length > 0) {
        failed = true;
        console.error(`[docs-index] ${path.relative(repoRoot, dir)}:`);
        for (const problem of problems) {
          console.error(`  - ${problem}`);
        }
      }
      continue;
    }
    const { text, readmePath, problems } = buildMonthIndex(dir, { defaultTitle });
    const current = fs.existsSync(readmePath) ? fs.readFileSync(readmePath, "utf8") : null;
    if (current !== text) {
      fs.writeFileSync(readmePath, text, "utf8");
      written += 1;
      console.log(`[docs-index] wrote ${path.relative(repoRoot, readmePath)}`);
    } else {
      unchanged += 1;
    }
    for (const problem of problems) {
      console.warn(`[docs-index] warn: ${problem}`);
    }
  }

  if (failed) {
    process.exit(1);
  }
  if (check) {
    console.log("[docs-index] OK (indexes match progress files)");
  } else {
    console.log(formatRunSummary({ written, unchanged }));
  }
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
