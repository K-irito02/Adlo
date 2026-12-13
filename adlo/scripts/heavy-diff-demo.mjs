#!/usr/bin/env node
/**
 * 重型差异演示文件（`adlo/pnpm-lock.yaml`）的可重复生成 / 恢复。
 *
 * 背景：`pnpm` 命令触发 `verifyDepsBeforeRun`，把演示用的非法 lockfile
 * 静默修复成合法内容，演示改动随即消失（2026-12-13 用户两次看不到演示文件）。
 * 用本脚本在门禁之后重新应用演示改动，而不是手工重写：
 *
 *   pnpm run demo:heavy:start    # 从 HEAD 内容生成演示差异
 *   pnpm run demo:heavy:refresh  # pnpm 自动修复后再应用（门禁后调用）
 *   pnpm run demo:heavy:stop     # git checkout 还原
 *
 * 脚本只改 `adlo/pnpm-lock.yaml`，不提交任何内容；工作区存在非演示改动时拒绝覆盖。
 */
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..", "..");
const lockfileRelative = "adlo/pnpm-lock.yaml";
const lockfilePath = path.join(repoRoot, lockfileRelative);
const DEMO_LOCKFILE_VERSION = "9.1-demo";

function git(args) {
  const result = spawnSync("git", args, { cwd: repoRoot, encoding: "utf8" });
  if (result.status !== 0) {
    throw new Error(`git ${args.join(" ")} failed: ${(result.stderr || "").trim()}`);
  }
  return result.stdout ?? "";
}

/** 纯函数：把合法 lockfile 转成演示差异（+40 行 / -30 行 / 20 处版本号）。 */
export function buildDemoLockfile(content) {
  const lines = String(content).split(/\r\n|\r|\n/);
  if (lines[0]?.includes(DEMO_LOCKFILE_VERSION)) {
    throw new Error("lockfile already contains the demo marker; run demo:heavy:stop first");
  }
  lines[0] = `lockfileVersion: '${DEMO_LOCKFILE_VERSION}'`;

  const importersIndex = lines.findIndex((line) => line.trim() === "importers:");
  if (importersIndex < 0) throw new Error("importers: not found");
  const inserted = Array.from(
    { length: 40 },
    (_, index) => `  # heavy-diff-demo inserted line ${String(index + 1).padStart(2, "0")}`,
  );
  lines.splice(importersIndex + 1, 0, ...inserted);

  const packagesIndex = lines.findIndex((line) => line.trim() === "packages:");
  if (packagesIndex < 0) throw new Error("packages: not found");
  lines.splice(packagesIndex + 8, 30);

  let modified = 0;
  for (let index = 0; index < lines.length && modified < 20; index += 1) {
    if (/^\s+version: /.test(lines[index])) {
      lines[index] = lines[index].replace(/version: .*/, "version: 12.29.9-demo");
      modified += 1;
    }
  }
  if (modified !== 20) throw new Error(`expected 20 modified lines, got ${modified}`);

  return { content: lines.join("\n"), lines: lines.length, modified };
}

function headLockfile() {
  return git(["show", `HEAD:${lockfileRelative}`]);
}

function isDirty() {
  return git(["status", "--porcelain", "--", lockfileRelative]).trim() !== "";
}

function assertSafeToOverwrite() {
  if (!fs.existsSync(lockfilePath)) {
    throw new Error(`${lockfileRelative} not found`);
  }
  if (!isDirty()) return;
  const current = fs.readFileSync(lockfilePath, "utf8");
  if (current.includes(DEMO_LOCKFILE_VERSION)) return;
  throw new Error(
    `${lockfileRelative} has uncommitted changes that are not the heavy-diff demo; restore it before running this script.`,
  );
}

function startOrRefresh() {
  assertSafeToOverwrite();
  const result = buildDemoLockfile(headLockfile());
  fs.writeFileSync(lockfilePath, result.content, "utf8");
  console.log(
    `heavy-diff demo ready: +40 lines, -30 lines, ~${result.modified} modified; total ${result.lines}`,
  );
}

function stop() {
  git(["checkout", "--", lockfileRelative]);
  console.log("heavy-diff demo restored");
}

function main() {
  const command = process.argv[2] ?? "";
  if (command === "start" || command === "refresh") {
    startOrRefresh();
    return;
  }
  if (command === "stop") {
    stop();
    return;
  }
  console.log("usage: node scripts/heavy-diff-demo.mjs start|refresh|stop");
  process.exit(1);
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[heavy-diff-demo] ${error.message}`);
    process.exit(1);
  }
}
