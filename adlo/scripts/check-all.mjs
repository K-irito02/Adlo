#!/usr/bin/env node
/**
 * `check:all` 的执行器：一份步骤表同时服务「全量门禁」和「断点续跑」。
 *
 *   node scripts/check-all.mjs                          # 全量
 *   node scripts/check-all.mjs --from cargo:clippy      # 从失败的那一步继续
 *   node scripts/check-all.mjs --list                   # 列出步骤名
 *   node scripts/check-all.mjs --help                   # 打印用法
 *
 * 为什么不用 pnpm 的 `&&` 链：链式中断后只能从头重跑，而 `check:repo` 与 clippy
 * 在长门禁里各占数分钟——2026-12-02 发版时一次环境侧中断就让整条链重跑了两轮。
 * 步骤表放在这里，全量与续跑共用同一份定义，不会漂移。
 *
 * 当前实现先解析并返回 `--help` / `-h`，避免把「看用法」变成重跑全量门禁
 * （2026-12-25 合并时实测：只认 `--list` 会把 `--help` 当无参数执行）。
 */
import { spawnSync } from "node:child_process";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ADLO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** 顺序即依赖顺序：秒级仓库卫生 → Rust 静态/动态检查 → 最慢的前端全量。 */
export const STEPS = [
  "check:repo",
  "check:local-docs",
  "check:local-worktrees",
  "check:skills-worktrees",
  "cargo:fmt:check",
  "cargo:clippy",
  "cargo:check",
  "notices:check",
  "cargo:test",
  "frontend:check:full",
];

export const USAGE = [
  "usage: node scripts/check-all.mjs [--list | --from <step> | --help]",
  "",
  "  (no options)   run every step in order",
  "  --from <step>  resume at a named step",
  "  --list         print step names, one per line",
  "  --help, -h     print this help without running any gate",
].join("\n");

/**
 * 非执行类参数（`--help` / `-h` / `--list`）的输出；真正要跑门禁时返回 null。
 * pnpm 透传的 `--` 分隔符先忽略；`--help` 优先于 `--list` 与 `--from`。
 */
export function infoOutput(argv = [], steps = STEPS) {
  const args = argv.filter((arg) => arg !== "--");
  if (args.includes("--help") || args.includes("-h")) return USAGE;
  if (args.includes("--list")) return steps.join("\n");
  return null;
}

/**
 * 解析从哪一步开始。
 *
 * `--from` 缺省从第一步开始；给了就必须命中步骤表里的名字——拼错时静默跑全量
 * 比直接失败更糟。
 */
export function resolveStart(argv, steps = STEPS) {
  const index = argv.indexOf("--from");
  if (index < 0) {
    return { start: 0, remaining: steps };
  }
  const from = argv[index + 1];
  const start = steps.indexOf(from);
  if (!from || start < 0) {
    throw new Error(`unknown --from step: ${from ?? "(missing)"}; valid: ${steps.join(", ")}`);
  }
  return { start, remaining: steps.slice(start) };
}

export function main(argv = process.argv.slice(2)) {
  const args = argv.filter((arg) => arg !== "--");
  const info = infoOutput(args);
  if (info !== null) {
    console.log(info);
    return 0;
  }

  const { start, remaining } = resolveStart(args);
  if (start > 0) {
    console.log(`[check:all] resuming at ${STEPS[start]} (skipping ${start} step(s))`);
  }

  for (const step of remaining) {
    console.log(`[check:all] ${step} (started ${new Date().toISOString()})`);
    const result = spawnSync(`pnpm run ${step}`, {
      cwd: ADLO_ROOT,
      env: process.env,
      shell: true,
      stdio: "inherit",
      windowsHide: true,
    });
    if (result.status !== 0) {
      console.error(
        `[check:all] failed at ${step} (exit ${result.status ?? 1}); ` +
          `resume with: node scripts/check-all.mjs --from ${step}`,
      );
      return result.status ?? 1;
    }
  }
  const scope = start > 0 ? `${remaining.length} step(s) from ${STEPS[start]}` : STEPS.length;
  console.log(`[check:all] passed: ${scope}`);
  return 0;
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    process.exitCode = main();
  } catch (error) {
    console.error(`[check:all] ${error instanceof Error ? error.message : String(error)}`);
    process.exitCode = 1;
  }
}
