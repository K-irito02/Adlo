#!/usr/bin/env node
/**
 * Generate a compact phase handoff block from the current review directory and
 * progress file. Run after every 2 review revs or at R1→R2 / P4→P5 boundaries;
 * use `--write` to append it to the progress file before starting a new session.
 *
 * Usage:
 *   node scripts/review-handoff.mjs --progress <file> --dir <review-dir> --phase r1|r2 --rev <N> [--write]
 */
import fs, { existsSync, readdirSync, readFileSync, appendFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const REPORT_RE = /^(.+)-(r1|r2)-rev(\d+)(?:-report)?\.md$/;

function parseArgs(argv) {
  const options = { progress: null, dir: null, phase: null, rev: null, write: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--") continue;
    if (arg === "--write") {
      options.write = true;
      continue;
    }
    const value = argv[++i];
    if (value === undefined) throw new Error(`missing value for ${arg}`);
    if (arg === "--progress") options.progress = value;
    else if (arg === "--dir") options.dir = value;
    else if (arg === "--phase") options.phase = value;
    else if (arg === "--rev") options.rev = Number(value);
    else throw new Error(`unknown argument: ${arg}`);
  }
  if (!options.dir) throw new Error("--dir is required");
  if (!["r1", "r2"].includes(options.phase)) throw new Error("--phase must be r1 or r2");
  if (!Number.isInteger(options.rev) || options.rev <= 0) throw new Error("--rev must be a positive integer");
  return options;
}

function conclusionValue(text) {
  const matches = [...text.matchAll(/^[ \t]*(?:[-*+][ \t]+)?需修复项[ \t]*[:：][ \t]*(.*)$/gmu)];
  return matches.at(-1)?.[1]?.trim() ?? "未填写";
}

/** Build the handoff block for the latest report of each scope in a review dir. */
export function buildHandoffBlock({ dir, phase, rev, now = new Date() }) {
  const latest = new Map();
  if (existsSync(dir)) {
    for (const name of readdirSync(dir)) {
      const matched = REPORT_RE.exec(name);
      if (!matched || matched[2] !== phase) continue;
      const scope = matched[1];
      const reportRev = Number(matched[3]);
      const previous = latest.get(scope);
      if (!previous || reportRev > previous.rev) latest.set(scope, { rev: reportRev, name });
    }
  }
  const rows = [...latest.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([scope, entry]) => {
      const conclusion = conclusionValue(readFileSync(path.join(dir, entry.name), "utf8"));
      return `- ${scope}@rev${entry.rev}（需修复 ${conclusion}）`;
    });
  const pending = [...latest.entries()].filter(([, entry]) => {
    const conclusion = conclusionValue(readFileSync(path.join(dir, entry.name), "utf8"));
    return !/^0(?:[ \t]*[（(][^\r\n]*[）)])?$/u.test(conclusion);
  });
  const next = pending.length
    ? `修复 ${pending.map(([scope]) => scope).join(", ")} 的未关闭项后重生成 rev${rev + 1} 快照并定向复审。`
    : `本轮所有 scope 零问题；按阶段门控继续（R1→R2 前跑 check-review-gate --phase r2；P4→P5 前跑 --phase exit）。`;
  const stamp = now.toISOString().replace("T", " ").slice(0, 16);
  return [
    `### Handoff — ${phase} rev${rev}（${stamp} UTC）`,
    `- 审查目录：${dir}`,
    `- 当前 rev：${phase} rev${rev}；最新报告：`,
    ...(rows.length ? rows : ["- （尚无报告）"]),
    `- 下一步：${next}`,
    "- 新会话开始前：读取进度文件、最新 manifest 与上轮未关闭报告；不要重复已关闭轮次。",
    "",
  ].join("\n");
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[review-handoff] ${error.message}`);
    process.exit(2);
  }
  const dir = path.isAbsolute(options.dir) ? options.dir : path.resolve(ROOT, options.dir);
  const block = buildHandoffBlock({ dir, phase: options.phase, rev: options.rev });
  if (options.write) {
    if (!options.progress) {
      console.error("[review-handoff] --write requires --progress <file>");
      process.exit(2);
    }
    const progress = path.isAbsolute(options.progress)
      ? options.progress
      : path.resolve(ROOT, options.progress);
    appendFileSync(progress, `\n${block}`, "utf8");
    console.log(`[review-handoff] appended to ${progress}`);
  }
  console.log(block);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[review-handoff] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(2);
  }
}
