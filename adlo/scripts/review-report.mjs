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
  if (command === "create") {
    const path = argv[1];
    const option = (name) => {
      const index = argv.indexOf(name);
      return index >= 0 ? argv[index + 1] : undefined;
    };
    return {
      command,
      path,
      scope: option("--scope"),
      phase: option("--phase"),
      rev: Number(option("--rev")),
      force: argv.includes("--force"),
    };
  }
  if (command === "check") {
    return { command, path: argv[1] };
  }
  throw new Error("usage: review-report.mjs <create|check> <path> [...]");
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
