#!/usr/bin/env node
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const REQUIRED_SECTIONS = ["范围", "上轮问题关闭情况", "新增发现", "结论"];

/** 仓库根（脚本位于 `adlo/scripts/`）：报告路径统一相对它解析，避免随调用方 cwd 落到 `adlo/.review-diffs`。 */
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** 相对路径按仓库根解析，绝对路径原样返回。与 `check-review-gate` 的 `.review-diffs` 口径一致。 */
export function resolveReportPath(input) {
  return resolve(REPO_ROOT, input);
}

export function createReport(path, { scope, phase, rev, force = false }) {
  if (!scope) throw new Error("--scope is required");
  if (!["r1", "r2"].includes(phase)) throw new Error("--phase must be r1 or r2");
  if (!Number.isInteger(rev) || rev <= 0) throw new Error("--rev must be a positive integer");
  const target = resolveReportPath(path);
  if (existsSync(target) && !force) {
    throw new Error(`report already exists: ${target}`);
  }
  // 结论行留占位符而不是 0：未填写的骨架必须让 `review-report -- check` 与
  // `check-review-gate` 判为未完成，否则「建好骨架就通过」会变成假绿。
  const text = `## 范围\n\n- scope：${scope}\n- phase：${phase}\n- rev：${rev}\n\n## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）\n\n- 无上一轮 finding。\n\n## 新增发现\n\n- 无。\n\n## 结论\n\n- 需修复项：未填写（填 0 或实际发现数）\n- critical/high/medium/low：各 0。\n\n<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->\n`;
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, text, "utf8");
  return text;
}

export function createFindingsSkeleton(path, { axis, phase, rev }) {
  if (!["Standards", "Spec"].includes(axis)) {
    throw new Error("--axis must be Standards or Spec");
  }
  if (!["r1", "r2"].includes(phase)) throw new Error("--phase must be r1 or r2");
  if (!Number.isInteger(rev) || rev <= 0) throw new Error("--rev must be a positive integer");
  const target = resolveReportPath(path);
  if (existsSync(target)) throw new Error(`findings file already exists: ${target}`);
  const text = `# ${axis} 轴 findings（${phase} rev${rev}）

## 范围

- axis：${axis}
- phase：${phase}
- rev：${rev}
- 待填写：审查范围、固定点与已通过门禁

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

## 记录不修

- 无。

## 结论

- 需修复项：未填写（填 0 或实际发现数）
`;
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, text, "utf8");
  return text;
}

/** 把 findings 文件的 H2 小节抽出（忽略标题末尾的括号说明）。 */
function parseSections(text) {
  const sections = new Map();
  let current = null;
  let buffer = [];
  const flush = () => {
    if (current) sections.set(current, buffer.join("\n").trim());
  };
  for (const line of text.replace(/\r\n/g, "\n").split("\n")) {
    const matched = /^## (.+?)\s*$/.exec(line);
    if (matched) {
      flush();
      current = matched[1].replace(/[（(].*$/, "").trim();
      buffer = [];
    } else if (current) {
      buffer.push(line);
    }
  }
  flush();
  return sections;
}

function findingsCount(text, file) {
  const conclusion = parseSections(text).get("结论");
  if (!conclusion) throw new Error(`missing "## 结论" section in ${file}`);
  const lines = conclusion.split("\n").filter((line) => CONCLUSION_LINE_RE.test(line));
  const exact = lines.filter((line) => CONCLUSION_VALUE_RE.test(line));
  if (lines.length !== 1 || exact.length !== 1) {
    throw new Error(`findings file ${file} must have exactly one valid "- 需修复项：N" line`);
  }
  return Number(CONCLUSION_VALUE_RE.exec(exact[0])[1]);
}

function findingsSections(text, file) {
  const sections = parseSections(text);
  for (const section of ["上轮问题关闭情况", "新增发现", "结论"]) {
    if (!sections.has(section)) throw new Error(`missing "## ${section}" section in ${file}`);
  }
  return sections;
}

/** 合并 Standards / Spec 两轴 findings 为标准报告骨架（保留轴小节，跨轴去重由 --count 指定）。 */
export function mergeFindingsReports({ path, standardsPath, specPath, scope, phase, rev, count }) {
  if (!standardsPath || !specPath) throw new Error("--standards and --spec are required");
  if (!scope) throw new Error("--scope is required");
  if (!["r1", "r2"].includes(phase)) throw new Error("--phase must be r1 or r2");
  if (!Number.isInteger(rev) || rev <= 0) throw new Error("--rev must be a positive integer");
  const standardsFile = resolveReportPath(standardsPath);
  const specFile = resolveReportPath(specPath);
  const standardsText = readFileSync(standardsFile, "utf8");
  const specText = readFileSync(specFile, "utf8");
  const standardsSections = findingsSections(standardsText, standardsPath);
  const specSections = findingsSections(specText, specPath);
  const standardsCount = findingsCount(standardsText, standardsPath);
  const specCount = findingsCount(specText, specPath);
  const finalCount = count === undefined || count === null ? standardsCount + specCount : count;
  if (!Number.isInteger(finalCount) || finalCount < 0) {
    throw new Error("--count must be a non-negative integer");
  }
  const body = (sections, key) => sections.get(key) || "- 无。";
  const axis = (title, key) =>
    `### ${title}\n\n${body(title === "Standards" ? standardsSections : specSections, key)}`;
  const text = `## 范围

- scope：${scope}
- phase：${phase}
- rev：${rev}
- 合并来源：Standards \`${standardsPath}\`；Spec \`${specPath}\`（原始 findings 留在快照目录）
- 由 \`review-report merge\` 合并；跨轴重复项由主代理通过 \`--count\` 确认

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

${axis("Standards", "上轮问题关闭情况")}

${axis("Spec", "上轮问题关闭情况")}

## 新增发现

${axis("Standards", "新增发现")}

${axis("Spec", "新增发现")}

## 记录不修

${axis("Standards", "记录不修")}

${axis("Spec", "记录不修")}

## 结论

- 需修复项：${finalCount}
- 各轴原始计数：Standards ${standardsCount}；Spec ${specCount}（合并后计数 ${finalCount}）
`;
  const target = resolveReportPath(path);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, text, "utf8");
  return { text, standardsCount, specCount, count: finalCount };
}

/**
 * 结论行只认“行首（可带列表符）的 需修复项：”，正文里复述「上一轮结论：需修复项 0」
 * 不算结论行；数值后可带括号说明（与 check-review-gate 的口径一致）。
 */
const CONCLUSION_LINE_RE = /^[ \t]*(?:[-*+][ \t]+)?需修复项[ \t]*[:：]/u;
const CONCLUSION_VALUE_RE =
  /^[ \t]*(?:[-*+][ \t]+)?需修复项[ \t]*[:：][ \t]*(0|[1-9]\d*)(?:[ \t]*[（(][^\r\n]*[）)])?[ \t]*$/u;

export function validateReport(input) {
  const text = input.replace(/\r\n/g, "\n");
  const errors = [];
  for (const section of REQUIRED_SECTIONS) {
    if (!text.split("\n").some((line) => line.startsWith(`## ${section}`))) {
      errors.push(`missing section: ## ${section}`);
    }
  }
  const conclusionLines = text.split("\n").filter((line) => CONCLUSION_LINE_RE.test(line));
  const exactLines = conclusionLines.filter((line) => CONCLUSION_VALUE_RE.test(line));
  const renderLines = () => conclusionLines.map((line) => JSON.stringify(line.trim())).join(", ");
  if (exactLines.length === 0) {
    errors.push(
      conclusionLines.length > 0
        ? `missing conclusion line "- 需修复项：N" (found ${conclusionLines.length} line(s): ${renderLines()})`
        : 'missing conclusion line: "- 需修复项：N"',
    );
  } else if (exactLines.length > 1 || conclusionLines.length > 1) {
    errors.push(
      `multiple conclusion lines; keep exactly one (found ${conclusionLines.length}: ${renderLines()})`,
    );
  }
  const count = exactLines.length === 1 ? Number(CONCLUSION_VALUE_RE.exec(exactLines[0])[1]) : null;
  return { ok: errors.length === 0, errors, count };
}

export function validateReportFile(path) {
  const target = resolveReportPath(path);
  if (!existsSync(target)) {
    return { ok: false, errors: [`report file not found: ${target}`], count: null };
  }
  try {
    return validateReport(readFileSync(target, "utf8"));
  } catch (error) {
    return { ok: false, errors: [`failed to read report: ${error.message}`], count: null };
  }
}

function parseArgs(rawArgv) {
  // `pnpm run review:report -- check <path>` 会把 `--` 当普通参数传进来（位置随 pnpm 版本而定），先全部剥掉。
  const argv = rawArgv.filter((arg) => arg !== "--");
  const command = argv[0];
  const option = (name) => {
    const index = argv.indexOf(name);
    return index >= 0 ? argv[index + 1] : undefined;
  };
  if (command === "create") {
    return {
      command,
      path: argv[1],
      scope: option("--scope"),
      phase: option("--phase"),
      rev: Number(option("--rev")),
      force: argv.includes("--force"),
    };
  }
  if (command === "create-findings") {
    return {
      command,
      path: argv[1],
      axis: option("--axis"),
      phase: option("--phase"),
      rev: Number(option("--rev")),
    };
  }
  if (command === "merge") {
    const countRaw = option("--count");
    return {
      command,
      path: argv[1],
      scope: option("--scope"),
      phase: option("--phase"),
      rev: Number(option("--rev")),
      standardsPath: option("--standards"),
      specPath: option("--spec"),
      count: countRaw === undefined ? undefined : Number(countRaw),
    };
  }
  if (command === "check") {
    return { command, path: argv[1] };
  }
  throw new Error(
    "usage: review-report.mjs <create|create-findings|merge|check> <path> [--scope ...] [--phase r1|r2] [--rev N] [--axis Standards|Spec] [--standards <file>] [--spec <file>] [--count N]",
  );
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  if (!options.path) throw new Error("report path is required");
  if (options.command === "create") {
    createReport(options.path, options);
    console.log(`[review-report] created ${resolveReportPath(options.path)}`);
    console.log(
      '[review-report] skeleton written with "- 需修复项：未填写"; fill it, then run `review-report -- check`.',
    );
    return;
  }
  if (options.command === "create-findings") {
    createFindingsSkeleton(options.path, options);
    console.log(`[review-report] created findings skeleton ${resolveReportPath(options.path)}`);
    return;
  }
  if (options.command === "merge") {
    const merged = mergeFindingsReports(options);
    console.log(
      `[review-report] merged report ${resolveReportPath(options.path)} (需修复项：${merged.count}; Standards ${merged.standardsCount} + Spec ${merged.specCount})`,
    );
    if (merged.count !== merged.standardsCount + merged.specCount) {
      console.log(
        `[review-report] note: --count ${merged.count} overrides axis sum ${merged.standardsCount + merged.specCount} (cross-axis dedupe confirmed by caller)`,
      );
    }
    return;
  }
  const result = validateReportFile(options.path);
  if (!result.ok) {
    console.error(`[review-report] invalid ${resolveReportPath(options.path)}`);
    for (const error of result.errors) console.error(`- ${error}`);
    process.exit(1);
  }
  console.log(`[review-report] OK ${resolveReportPath(options.path)} (需修复项：${result.count})`);
}

const isMain =
  process.argv[1] && resolve(process.argv[1]) === resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[review-report] ${error.message}`);
    process.exit(1);
  }
}
