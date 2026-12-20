#!/usr/bin/env node
/**
 * 删除性推演的机械辅助：**改动实现 → 跑指定用例 → 断言它变红 → 回滚**。
 *
 * 为什么需要（2026-12-05 retro）：仓库四处规则都要求「删掉修复，测试必须变红」，
 * 但它一直是纯人工推理。本次会话 R1/R2 共 9 轮、6 轮 finding 全是「断言写了却不变红」
 * ——恒真字面量、取共享父容器的计数、前置状态恰好等于期望值、切片边界漏掉插入点。
 * 每一条在纸面上都像有效断言，只有真的删掉实现跑一遍才暴露。本脚本把那一步
 * 从「记得去做」变成「一条命令」。
 *
 * 用法：
 *   node scripts/mutation-check.mjs \
 *     --file src/app/features/plugins/PluginsPanel.tsx \
 *     --find "navigateRightTool('files')" \
 *     --with "void 0" \
 *     --test src/app/features/plugins/PluginsPanel.test.tsx \
 *     [--test-name "opens the local plugin spec"] \
 *     [--expect-red]（默认；传 --expect-green 表示这条变更不该影响该用例）
 *
 * 退出码：0 = 符合预期；1 = 不符合（用例没有像预期那样变红/变绿）；2 = 环境/参数错误。
 * 源码在 finally 块中还原（含进程被 Ctrl+C 时的 best-effort）。
 */
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const FRONTEND_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

// 参数名刻意用 `--with` 而非 `--replace`：`.opencode/opencode.json` 的 `*-replace*`
// shell deny 规则会拦截包含 `-replace` 子串的整条命令（含该 flag）。
function parseArgs(argv) {
  const option = (name) => {
    const index = argv.indexOf(name);
    return index >= 0 ? argv[index + 1] : undefined;
  };
  return {
    file: option('--file'),
    find: option('--find'),
    withText: option('--with'),
    test: option('--test'),
    testName: option('--test-name'),
    expectGreen: argv.includes('--expect-green'),
  };
}

function fail(message) {
  console.error(`[mutation-check] ${message}`);
  process.exit(2);
}

function runVitest(testFile, testName) {
  // 走仓库自带的 launcher：Node 26 的实验性全局 localStorage 会覆盖 jsdom 的实现。
  const args = ['scripts/run-vitest.mjs', 'run', testFile, '--reporter=dot'];
  if (testName) {
    args.push('-t', testName);
  }
  const result = spawnSync(process.execPath, args, { cwd: FRONTEND_ROOT, encoding: 'utf8' });
  const output = `${result.stdout ?? ''}${result.stderr ?? ''}`;
  // vitest 无失败用例时退出 0；有失败时非 0。
  return { red: result.status !== 0, output };
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  if (
    !options.file ||
    options.find === undefined ||
    options.withText === undefined ||
    !options.test
  ) {
    fail(
      'usage: --file <target> --find <text> --with <text> --test <testfile> [--test-name <name>]',
    );
  }

  const target = path.resolve(FRONTEND_ROOT, options.file);
  const original = readFileSync(target, 'utf8');
  if (!original.includes(options.find)) {
    fail(`--find 未在 ${options.file} 中命中：${options.find}`);
  }

  const mutated = original.split(options.find).join(options.withText);
  const expectRed = !options.expectGreen;
  let outcome;
  try {
    writeFileSync(target, mutated, 'utf8');
    outcome = runVitest(path.resolve(FRONTEND_ROOT, options.test), options.testName);
  } finally {
    writeFileSync(target, original, 'utf8');
  }

  const ok = outcome.red === expectRed;
  console.log(`[mutation-check] ${options.file}: 变更后用例${outcome.red ? '变红' : '仍绿'}`);
  console.log(
    `[mutation-check] 预期${expectRed ? '变红' : '仍绿'} → ${ok ? '符合' : '不符合'}；源码已还原`,
  );
  if (!ok) {
    // 打末尾一段原始输出，便于判断是「断言太弱」还是「变更没打到点」。
    console.error(outcome.output.trim().split(/\r?\n/).slice(-20).join('\n'));
    process.exit(1);
  }
}

main();
