/**
 * 受影响范围的本地门禁（默认执行）：
 * - lint / format 只跑变更文件（超出阈值时回退全量）
 * - 类型检查与跨语言契约检查为全局不变量，始终执行
 * - 测试只在 src 下发生变更时执行：i18n 字典改动按域收窄（`i18n-test-scope.mjs`），
 *   其余用 `vitest related` 精确挑选受影响用例
 *
 * 全量门禁（check:full / cargo test --workspace / 发布打包）必须先获得用户批准。
 *
 * 用法：node scripts/check-changed.mjs [--base <ref>] [--skip-tests] [--tests-only] [--fix]
 * 修复循环可传 `--base HEAD` 只查本轮改动；已提交的审查用 `--base merge-base`
 * （脚本会在 base=HEAD 且工作区无改动时直接失败，避免门禁假绿）。
 * `--fix` 对改动文件同步执行 eslint --fix 与 prettier --write，并顺带跑注释断言门禁
 * （秒级暴露措辞问题，避免等完整门禁或审查轮次才报）。
 * 只跑 lint/format/typecheck，落盘前再跑一次不带 `--fix` 的完整受影响范围。
 * `--tests-only` 复用同一变更集，只跑 `vitest related` / CSS 样式锁（几十秒到数分钟，
 * 随变更面）：审查循环每个 rev 派发前用它把「生产签名变化导致相关用例失效」挡在复审
 * 之前（2026-12-13 实测：失效用例拖到完整门禁才暴露，多耗两轮复审）。
 *
 * 仅文档增量（例如 P5 同步 `docs/**` / 进度文件）：若相对 base 的非文档代码摘要与
 * 上一次含测试完整通过时一致（缓存 `adlo/.adl-instance/check-changed-tests.json`），
 * 自动跳过 vitest 与 Rust 测试，仍跑全部静态 / 文档检查；非文档代码或配置变更会
 * 改变摘要并照常跑测试。
 */
import { spawn, spawnSync } from 'node:child_process';
import { closeSync, openSync, readFileSync, unlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { i18nTestScopes } from './i18n-test-scope.mjs';
import {
  changedFiles,
  cleanGitEnv,
  createGit,
  resolveBase,
  resolveRepoRoot,
} from '../../scripts/lib/git-scope.mjs';
import {
  planForChanged,
  resolveCssStyleLockTargets,
  resolveFrontendInvocation,
} from './changed-gate-plan.mjs';
import {
  computeCodeDigest,
  isCacheHit,
  readGateCache,
  writeGateCache,
} from './check-changed-tests-cache.mjs';
import { readReviewState, selectChangedSinceState } from '../../scripts/lib/review-state.mjs';

const options = parseArgs(process.argv.slice(2));

function parseArgs(argv) {
  const parsed = {
    base: null,
    help: false,
    skipTests: false,
    testsOnly: false,
    fix: false,
    sinceState: null,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--help' || arg === '-h') {
      parsed.help = true;
    } else if (arg === '--') {
      // 兼容 `pnpm run <script> -- <args>`：部分 pnpm 版本会把分隔符原样传入。
      continue;
    } else if (arg === '--skip-tests') {
      parsed.skipTests = true;
    } else if (arg === '--tests-only') {
      parsed.testsOnly = true;
    } else if (arg === '--fix') {
      parsed.fix = true;
    } else if (arg === '--since-state') {
      const value = argv[i + 1];
      if (value === undefined) {
        throw new Error('missing value for --since-state');
      }
      parsed.sinceState = value;
      i += 1;
    } else if (arg === '--base') {
      const value = argv[i + 1];
      if (value === undefined) {
        throw new Error('missing value for --base');
      }
      parsed.base = value;
      i += 1;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return parsed;
}

if (options.help) {
  console.log(
    'usage: node scripts/check-changed.mjs [--base <ref>] [--since-state <review-state.json>] [--skip-tests] [--tests-only] [--fix]',
  );
  process.exit(0);
}

const MAX_COMMAND_LENGTH = 6000;

// pre-push 钩子会注入 GIT_DIR 等变量；在子目录（frontend）里它们可能是相对路径而解析失败，
// 导致 base 退化为 HEAD、changed=0（门禁静默失效）。统一清掉并用 `git -C repoRoot` 调用。
const cleanEnv = cleanGitEnv();
const runEnv = { ...cleanEnv, ADL_CHECK_CHANGED_CHILD: '1' };

function quote(file) {
  return `"${file.replace(/"/g, '\\"')}"`;
}

/** Known-flaky files are excluded from the affected-range gate; see test:flaky. */
function loadFlakyTests() {
  try {
    const parsed = JSON.parse(readFileSync(new URL('./flaky-tests.json', import.meta.url), 'utf8'));
    return Array.isArray(parsed.tests)
      ? parsed.tests.filter((entry) => typeof entry === 'string' && entry.length > 0)
      : [];
  } catch {
    return [];
  }
}

let testJobCounter = 0;
const runStartedAt = Date.now();
const stepTimes = [];
let backgroundTestJobs = [];

const stripAnsi = (text) => text.replace(/\x1b\[[0-9;]*m/g, '');

const testEnv = {
  ...cleanEnv,
  ...(process.allowedNodeEnvironmentFlags.has('--no-experimental-webstorage')
    ? {
        NODE_OPTIONS: [cleanEnv.NODE_OPTIONS, '--no-experimental-webstorage']
          .filter(Boolean)
          .join(' '),
      }
    : {}),
};

function killProcessTree(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return;
  if (process.platform === 'win32') {
    spawnSync('taskkill', ['/pid', String(pid), '/T', '/F'], {
      stdio: 'ignore',
      windowsHide: true,
    });
    return;
  }
  try {
    process.kill(-pid, 'SIGTERM');
  } catch {
    // 进程可能已经结束
  }
}

function stopBackgroundTestJobs() {
  for (const job of backgroundTestJobs) {
    job.stop();
  }
  backgroundTestJobs = [];
}

function printTimingSummary() {
  const total = ((Date.now() - runStartedAt) / 1000).toFixed(1);
  const top = [...stepTimes]
    .sort((a, b) => b.seconds - a.seconds)
    .slice(0, 3)
    .map((step) => `${step.label} ${step.seconds.toFixed(1)}s`)
    .join(', ');
  console.log(`[check:changed] timing: total=${total}s${top ? `; slowest: ${top}` : ''}`);
}

function run(label, command) {
  console.log(`\n[check:changed] ${label}`);
  const started = Date.now();
  const result = spawnSync(command, { cwd, stdio: 'inherit', shell: true, env: runEnv });
  const seconds = (Date.now() - started) / 1000;
  const elapsed = seconds.toFixed(1);
  stepTimes.push({ label, seconds });
  if (result.status !== 0) {
    stopBackgroundTestJobs();
    printTimingSummary();
    console.log(`\n[check:changed] FAILED: ${label} (${elapsed}s)`);
    process.exit(result.status ?? 1);
  }
  console.log(`[check:changed] ok: ${label} (${elapsed}s)`);
}

/**
 * 测试运行器：vitest 的 dot reporter 在非 TTY 下会逐条输出（本仓全量约 1.7k 行、
 * 单次 30k+ 字符），直接 inherit 会把整段灌进代理上下文。这里捕获输出，只回显
 * 汇总行；失败时回显尾部 120 行供定位。
 */
function runTests(label, command) {
  console.log(`\n[check:changed] ${label}`);
  const result = spawnSync(command, {
    cwd,
    encoding: 'utf8',
    shell: true,
    maxBuffer: 64 * 1024 * 1024,
    env: testEnv,
  });
  const output = stripAnsi(`${result.stdout ?? ''}\n${result.stderr ?? ''}`);
  if (result.status !== 0) {
    console.log(output.trim().split(/\r?\n/).slice(-120).join('\n'));
    console.log(`\n[check:changed] FAILED: ${label}`);
    process.exit(result.status ?? 1);
  }
  const summary = output
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => /^(Test Files|Tests|Duration)\b/.test(line));
  if (summary.length > 0) {
    for (const line of summary) {
      console.log(`  ${line}`);
    }
  } else {
    console.log('  ok (no tests matched)');
  }
}

function startTestJob(label, command) {
  const logPath = join(tmpdir(), `adl-check-changed-${process.pid}-${testJobCounter++}.log`);
  const fd = openSync(logPath, 'w');
  const startedAt = Date.now();
  const child = spawn(command, {
    cwd,
    shell: true,
    env: testEnv,
    stdio: ['ignore', fd, fd],
    windowsHide: true,
    detached: process.platform !== 'win32',
  });
  closeSync(fd);
  let settled = false;
  const done = new Promise((resolve) => {
    child.once('error', (error) => {
      if (settled) return;
      settled = true;
      resolve({ status: 1, error, elapsedMs: Date.now() - startedAt });
    });
    child.once('close', (code, signal) => {
      if (settled) return;
      settled = true;
      resolve({ status: code ?? 1, signal, elapsedMs: Date.now() - startedAt });
    });
  });
  return {
    label,
    logPath,
    done,
    stop: () => {
      if (!settled) {
        killProcessTree(child.pid);
      }
    },
  };
}

async function finishTestJob(job) {
  const outcome = await job.done;
  const seconds = outcome.elapsedMs / 1000;
  stepTimes.push({ label: job.label, seconds });
  let output = '';
  try {
    output = stripAnsi(readFileSync(job.logPath, 'utf8'));
  } catch {
    // 日志被清理时保留空输出
  }
  try {
    unlinkSync(job.logPath);
  } catch {
    // 临时日志清理失败不阻断门禁
  }
  if (outcome.status !== 0) {
    if (output.trim()) {
      console.log(output.trim().split(/\r?\n/).slice(-120).join('\n'));
    }
    if (outcome.error) {
      console.log(outcome.error.message);
    }
    console.log(`\n[check:changed] FAILED: ${job.label} (${seconds.toFixed(1)}s)`);
    return false;
  }
  const summary = output
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => /^(Test Files|Tests|Duration)\b/.test(line));
  console.log(`\n[check:changed] ${job.label}`);
  if (summary.length > 0) {
    for (const line of summary) {
      console.log(`  ${line}`);
    }
  } else {
    console.log('  ok (no tests matched)');
  }
  console.log(`[check:changed] ok: ${job.label} (${seconds.toFixed(1)}s)`);
  return true;
}

/** 在静态检查开始前启动受影响测试，让 vitest 与 eslint/typecheck 等并行，减少总墙钟时间。 */
function startBackgroundTestJobs() {
  const plans = resolveAffectedTestPlans();
  backgroundTestJobs = plans.map(({ label, command }) => {
    console.log(`\n[check:changed] ${label} (background; overlaps static checks)`);
    return startTestJob(label, command);
  });
  return backgroundTestJobs;
}

function runFileList(label, prefix, files, fallback) {
  if (files.length === 0) {
    console.log(`[check:changed] ${label} skipped (no matching changed files)`);
    return;
  }
  const command = `${prefix} ${files.map(quote).join(' ')}`;
  if (files.length > 100 || command.length > MAX_COMMAND_LENGTH) {
    run(`${label} (full, many files changed)`, fallback);
    return;
  }
  run(`${label} (${files.length} files)`, command);
}

const repoRoot = resolveRepoRoot(process.cwd());
if (!repoRoot) {
  console.error(
    '[check:changed] ERROR: not inside a git repository — cannot determine changed scope.',
  );
  process.exit(1);
}
const repoRootPosix = repoRoot.replace(/\\/g, '/');
const git = createGit(repoRoot);

// 脚本位于当前仓库的 frontend 目录时按脚本位置取 cwd/prefix（兼容从 adlo/ 调用）；
// 在外部夹具仓库中按 cwd 运行，避免把真实工作树误当成夹具。
const invocation = resolveFrontendInvocation(import.meta.url, repoRoot);
const cwd = invocation.prefix ? invocation.cwd : process.cwd();
const prefix = invocation.prefix;

const { base, fallback } = resolveBase(git, options.base);
if (fallback === 'HEAD') {
  console.warn(
    '[check:changed] WARNING: no origin/HEAD and no origin/main; base=HEAD makes the affected scope empty — gates may be vacuous.',
  );
}
let { files: repoChanged, statusEntries } = changedFiles(git, base, { detailed: true });

// 提交后默认 base 仍是 HEAD：工作区干净时 changed=0，门禁会静默空转（P4 假绿）。
// 明确失败并给出可执行的修正命令；`--base merge-base` 是提交后审查的推荐入口。
if (base === 'HEAD' && repoChanged.length === 0) {
  console.error(
    [
      '[check:changed] ERROR: base resolves to HEAD and the working tree has no changes — nothing was checked.',
      'Committed work is not covered by --base HEAD. Re-run with:',
      '  --base merge-base   (or an explicit branch point)',
    ].join('\n'),
  );
  process.exit(1);
}

if (options.sinceState) {
  let state;
  try {
    state = readReviewState(resolve(repoRoot, options.sinceState));
  } catch (error) {
    console.error(`[check:changed] ERROR: --since-state: ${error.message}`);
    process.exit(1);
  }
  const since = selectChangedSinceState({ repoRoot, state, currentFiles: repoChanged });
  const skipped = since.unchangedFiles.length;
  console.log(
    `[check:changed] since-state=${options.sinceState} incremental=${since.changedFiles.length} unchanged-skipped=${skipped} deleted-skipped=${since.deletedFiles.length}`,
  );
  repoChanged = since.changedFiles;
  const changedSet = new Set(repoChanged);
  statusEntries = new Map([...statusEntries].filter(([file]) => changedSet.has(file)));
}

const plan = planForChanged({ changed: repoChanged, options: { frontendPrefix: prefix } });
const gates = plan.gates;
const changed = plan.files.frontend;
const lintable = plan.files.lintable;
const prettierable = plan.files.prettierable;
// 可跑相关测试的变更：`src/**`（应用源码）+ `dev/**`（dev 工具链/预览服务，
// 也有它自己的测试，如 dev/previewWorkspaceService/*.test.ts——此前只跑 src/，
// 导致 15 个 dev 测试文件完全在门禁之外，2026-11-12 retro 修正）。
// i18n 字典收窄仍只认已知字典路径（i18nTestScopes 对未知路径返回 null → 走 related）。
// CSS 文本锁（测试用 `readFileSync` 读样式表）没有 ES import 边，`vitest related` 选不中它们；
// 只改 CSS 时门禁会一个测试都不跑，这里显式补跑样式锁。
const { srcChanges, cssChanges } = plan.testPlan;
const mjsFiles = plan.files.mjs;

console.log(
  `[check:changed] base=${base} changed(frontend)=${changed.length} src=${srcChanges.length}`,
);

const cachePath = join(repoRoot, 'adlo', '.adl-instance', 'check-changed-tests.json');
let testsCacheHit = null;
let codeDigest = null;
if (!options.testsOnly && !options.skipTests) {
  const codeState = computeCodeDigest({ repoRoot, statusEntries });
  codeDigest = codeState.digest;
  const cached = readGateCache(cachePath);
  if (isCacheHit(cached, codeDigest)) {
    testsCacheHit = cached;
  }
}
if (testsCacheHit) {
  console.log(
    `[check:changed] code digest unchanged since full pass at ${testsCacheHit.recordedAt ?? 'unknown time'} ` +
      '(docs-only delta); vitest and Rust tests will be skipped',
  );
}

// 审查循环的轻量入口：只跑受影响测试，跳过 lint/typecheck/Rust（约 40s）。
// 放在静态项之前，任何 sig 变化引起的用例失效都不必等完整门禁才暴露。
if (options.testsOnly) {
  console.log('[check:changed] --tests-only: 只跑受影响 vitest（跳过静态项与 Rust）');
  runAffectedTestsSync();
  console.log('\n[check:changed] OK (tests only)');
  process.exit(0);
}

// `lint:changed:fix`：只修本轮改动文件，避免 `eslint . --fix` 顺手改写无关
// 配置（2026-11-15 实测：仓库级 lint:fix 改写了 vite.config.ts，只能手工还原）。
// 同时跑 eslint --fix + prettier --write，并提前验证注释断言（如修复轮触发
// comment-claims，这里秒级失败，不必等完整 check:changed）。
if (options.fix) {
  if (lintable.length > 100) {
    console.error(
      '[check:changed] --fix refused: >100 changed lintable files; fix in batches or use the full lint:fix intentionally',
    );
    process.exit(1);
  }
  if (prettierable.length > 100) {
    console.error(
      '[check:changed] --fix refused: >100 changed prettier files; fix in batches instead of formatting the whole tree',
    );
    process.exit(1);
  }
  if (lintable.length === 0 && prettierable.length === 0) {
    console.log('[check:changed] --fix: no lintable or prettierable changed files');
    process.exit(0);
  }
  if (lintable.length > 0) {
    run(
      `eslint --fix (${lintable.length} files)`,
      `npx eslint --fix --no-warn-ignored ${lintable.map(quote).join(' ')}`,
    );
  }
  if (prettierable.length > 0) {
    run(
      `prettier --write (${prettierable.length} files)`,
      `npx prettier --write ${prettierable.map(quote).join(' ')}`,
    );
  }
  run(
    'comment claims (new code comments)',
    `node ../scripts/check-comment-claims.mjs --base ${quote(base)}`,
  );
  console.log('[check:changed] fix done; rerun check:changed without --fix');
  process.exit(0);
}

// 改动文件按「零 warning」收口：warning 不阻断时容易长期残留（本仓实测 Array<T>
// 警告跨两轮门禁存活）。全量回退保留现状（vite.config 等既有 warning 不在本轮范围）。
// 廉价、确定性的检查排在慢项之前：失败在秒级暴露（2026-12-16 retro：no-new-any 排在
// typecheck 后失败耗 ~47s、docs-links 排在静态末尾失败耗 ~122s）；注释断言仍最前。
run(
  'comment claims (new code comments)',
  `node ../scripts/check-comment-claims.mjs --base ${quote(base)}`,
);
run('source hygiene', `node ../scripts/check-source-hygiene.mjs --base ${quote(base)}`);
run('rune i18n dynamic text', `node ../scripts/check-rune-i18n.mjs --base ${quote(base)}`);
run('rust dead-code allows', `node ../scripts/check-rust-dead-code.mjs --base ${quote(base)}`);
run('vendored pristine', `node ../scripts/check-vendored-pristine.mjs --base ${quote(base)}`);
run('vite config load', 'node scripts/check-vite-config.mjs');
run('store cast ratchet', `node ../scripts/check-no-new-any.mjs --base ${quote(base)}`);
run(
  'bridge parity (changed files only)',
  `node ../scripts/check-bridge-parity.mjs --base ${quote(base)}`,
);
if (gates.notices) {
  run(
    'notices drift (dependency manifests changed)',
    'node ../scripts/generate-third-party-notices.mjs --check --offline',
  );
} else {
  console.log('[check:changed] notices drift skipped (no dependency manifest changes)');
}
if (gates.cssArchitecture) {
  run('css architecture', `node scripts/check-css-architecture.mjs --base ${quote(base)}`);
} else {
  console.log('[check:changed] css architecture skipped (no CSS changes)');
}
if (gates.cssGlobals) {
  run('css duplicate globals', 'node ../scripts/check-css-globals.mjs');
} else {
  console.log('[check:changed] css duplicate globals skipped (no CSS changes)');
}
if (gates.cssCascade) {
  run('css cascade overlap', 'node ../scripts/check-css-cascade.mjs');
} else {
  console.log('[check:changed] css cascade overlap skipped (no CSS changes)');
}
if (gates.cssVars) {
  run('css variables', `node ../scripts/check-css-vars.mjs --base ${quote(base)}`);
} else {
  console.log('[check:changed] css variables skipped (no CSS changes)');
}
if (gates.deadCode) {
  run('dead code (changed files only)', `node scripts/check-dead-code.mjs --base ${quote(base)}`);
} else {
  console.log('[check:changed] dead code skipped (no TS changes)');
}
if (gates.testSelectors) {
  run('test selectors', 'node ../scripts/check-test-selectors.mjs');
} else {
  console.log('[check:changed] test selectors skipped (no TS changes)');
}
if (gates.sourceAssertions) {
  run('source assertions', 'node ../scripts/check-source-assertions.mjs');
} else {
  console.log('[check:changed] source assertions skipped (no TS changes)');
}
if (gates.cssGuardTests) {
  run('css guard tests', 'node ../scripts/check-css-guard-tests.mjs');
} else {
  console.log('[check:changed] css guard tests skipped (no TS/CSS changes)');
}
if (gates.rustPlatformCfg) {
  run('rust platform cfg', 'node ../scripts/check-rust-platform-cfg.mjs');
} else {
  console.log('[check:changed] rust platform cfg skipped (no Rust changes)');
}
if (gates.uiEvidence) {
  run('ui evidence', `node ../scripts/check-ui-evidence.mjs --base ${quote(base)}`);
} else {
  console.log('[check:changed] ui evidence skipped (no CSS changes)');
}
if (gates.unsafeSafety) {
  run(
    'unsafe safety (changed rust)',
    `node ../scripts/check-unsafe-safety.mjs --base ${quote(base)}`,
  );
} else {
  console.log('[check:changed] unsafe safety skipped (no Rust changes)');
}
for (const file of mjsFiles) {
  run(`node --check ${file}`, `node --check ${quote(file)}`);
}

// 秒级 i18n / 术语表 / 文档检查在启动后台测试之前跑完，失败立即退出。
if (plan.steps.i18nScans) {
  run('i18n coverage', 'npx tsx scripts/check-i18n-coverage.ts');
  run(
    'i18n orphan regressions',
    `npx tsx scripts/check-i18n-orphans.ts --changed --base ${quote(base)}`,
  );
} else {
  console.log('[check:changed] i18n/source scans skipped (no frontend source changes)');
}
if (gates.noCjkSource) {
  run('no bare CJK source', `node scripts/check-no-cjk-source.mjs --base ${quote(base)}`);
} else {
  console.log('[check:changed] no bare CJK source skipped (no TS changes)');
}
run('glossary', 'npx tsx scripts/check-glossary.ts');

if (plan.docs) {
  run('docs links', 'node ../scripts/check-docs-links.mjs');
  run('doc source paths', `node ../scripts/check-doc-source-paths.mjs --base ${quote(base)}`);
  run('readme parity', 'node ../scripts/check-readme-parity.mjs');
  run('knowledge base counts', 'node ../scripts/check-kb-counts.mjs');
  run('ui manual selectors', 'node ../scripts/check-ui-manual-selectors.mjs');
  run('context budget', 'node ../scripts/check-context-budget.mjs');
} else {
  console.log('[check:changed] docs checks skipped (no docs/rules changes)');
}

run('generated artifacts', 'node scripts/generate-md-theme-vars.mjs');
run(
  'generated artifact drift',
  `git -C "${repoRootPosix}" diff --exit-code -- ${prefix}src/styles/vendor`,
);

if (process.env.ADL_SKIP_RUST === '1') {
  console.log('[check:changed] rust skipped (ADL_SKIP_RUST=1)');
} else if (plan.steps.rustAffected) {
  const baseArg = ` --base ${quote(base)}`;
  const skipTestArg = options.skipTests || testsCacheHit ? ' --skip-test' : '';
  run('rust (affected crates)', `node ../scripts/check-rust-changed.mjs${baseArg}${skipTestArg}`);
} else {
  console.log('[check:changed] rust skipped (no Rust changes)');
}

// 轻量静态项跑完后再启动受影响测试：vitest 与 eslint / prettier / tsc 并行，缩短完整门禁
// 墙钟；静态项失败时 run() 会终止后台测试进程树，保持快速失败语义。
const startedTestJobs = options.skipTests || testsCacheHit ? [] : startBackgroundTestJobs();

runFileList('eslint', 'npx eslint --max-warnings 0 --no-warn-ignored', lintable, 'npx eslint .');
runFileList(
  'prettier --check',
  'npx prettier --check',
  prettierable,
  'npx prettier --check "src/**/*.{ts,tsx,js,jsx,json,css,md}"',
);
if (plan.steps.typecheck) {
  run('typecheck', 'npx tsc --noEmit');
  run('typecheck (dev tooling)', 'npx tsc --noEmit -p dev/tsconfig.json');
} else {
  console.log('[check:changed] typecheck skipped (no TypeScript changes)');
}

if (options.skipTests) {
  console.log('[check:changed] tests skipped (--skip-tests)');
} else if (testsCacheHit) {
  console.log(
    `[check:changed] tests skipped (code digest unchanged since full pass at ${testsCacheHit.recordedAt ?? 'unknown time'}; docs-only delta)`,
  );
} else if (startedTestJobs.length === 0) {
  console.log('[check:changed] tests skipped (no testable src/dev/css changes)');
} else {
  for (const job of startedTestJobs) {
    const ok = await finishTestJob(job);
    if (!ok) {
      stopBackgroundTestJobs();
      printTimingSummary();
      process.exit(1);
    }
  }
  backgroundTestJobs = [];
}

if (
  !options.skipTests &&
  !options.testsOnly &&
  !testsCacheHit &&
  codeDigest &&
  process.env.ADL_SKIP_RUST !== '1'
) {
  try {
    writeGateCache(cachePath, {
      digest: codeDigest,
      base,
      recordedAt: new Date().toISOString(),
    });
    console.log(`[check:changed] recorded full-pass code digest: ${codeDigest.slice(0, 12)}…`);
  } catch (error) {
    console.warn(
      `[check:changed] failed to write test cache (${error instanceof Error ? error.message : String(error)}); tests will run next time`,
    );
  }
}

printTimingSummary();

console.log(
  options.skipTests
    ? '\n[check:changed] OK (静态项通过；vitest 未运行 — --skip-tests)'
    : '\n[check:changed] OK',
);

/**
 * 解析受影响测试计划：`src|dev` 的 `vitest related` + CSS 样式锁。
 * 常规门禁（后台并行）与 `--tests-only`（同步）共用同一计划，落在同一 `--base` 变更集。
 */
function resolveAffectedTestPlans() {
  if (srcChanges.length === 0 && cssChanges.length === 0) {
    return [];
  }
  const flakyTests = loadFlakyTests();
  const flakyExcludeArgs = flakyTests.map((test) => ` --exclude ${quote(test)}`).join('');
  if (flakyTests.length > 0) {
    console.log(`[check:changed] excluding known flaky tests: ${flakyTests.join(', ')}`);
  }
  const plans = [];
  if (srcChanges.length > 0) {
    // i18n 字典被几乎所有组件引用：`vitest related` 会把整张导入图拉进来。
    // 仅当变更文件全部是**已知**字典域时才收窄，未知字典仍走 related（宁可多跑）。
    const i18nScopes = i18nTestScopes(srcChanges);
    if (i18nScopes) {
      plans.push({
        label: `vitest scoped (i18n-only change -> ${i18nScopes.length} dirs)`,
        command: `npx vitest run ${i18nScopes.map(quote).join(' ')} --passWithNoTests --reporter=dot --silent=passed-only${flakyExcludeArgs}`,
      });
    } else {
      plans.push({
        label: `vitest related (${srcChanges.length} changed source files)`,
        command: `npx vitest related ${srcChanges.map(quote).join(' ')} --passWithNoTests --reporter=dot --silent=passed-only${flakyExcludeArgs}`,
      });
    }
  }
  if (cssChanges.length > 0) {
    // `src/styles` 下的测试全部是 CSS 文本守卫；`*.css.test.ts` 分散在组件旁。
    const cssTestFiles = resolveCssStyleLockTargets(
      git(['ls-files', `${prefix}src/**/*.css.test.ts`]),
      prefix,
    );
    const targets = [...new Set([...cssTestFiles, 'src/styles'])];
    plans.push({
      label: `vitest css style locks (${cssChanges.length} css files)`,
      command: `npx vitest run ${targets.map(quote).join(' ')} --passWithNoTests --reporter=dot --silent=passed-only${flakyExcludeArgs}`,
    });
  }
  return plans;
}

function runAffectedTestsSync() {
  const plans = resolveAffectedTestPlans();
  if (plans.length === 0) {
    console.log('[check:changed] tests skipped (no testable src/dev/css changes)');
    return;
  }
  for (const plan of plans) {
    runTests(plan.label, plan.command);
  }
}
