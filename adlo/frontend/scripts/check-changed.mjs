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
 * 只跑 lint/format/typecheck，落盘前再跑一次不带该参数的全量受影响范围。
 * `--tests-only` 复用同一变更集，只跑 `vitest related` / CSS 样式锁（几十秒到数分钟，
 * 随变更面）：审查循环每个 rev 派发前用它把「生产签名变化导致相关用例失效」挡在复审
 * 之前（2026-12-13 实测：失效用例拖到完整门禁才暴露，多耗两轮复审）。
 */
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { i18nTestScopes } from './i18n-test-scope.mjs';
import { isRustPath } from '../../scripts/check-rust-changed.mjs';
import { GOVERNANCE_DOC_PATTERN } from '../../scripts/root-docs.mjs';

const options = parseArgs(process.argv.slice(2));

function parseArgs(argv) {
  const parsed = { base: null, help: false, skipTests: false, testsOnly: false, fix: false };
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
    'usage: node scripts/check-changed.mjs [--base <ref>] [--skip-tests] [--tests-only] [--fix]',
  );
  process.exit(0);
}

const cwd = process.cwd();
const MAX_COMMAND_LENGTH = 6000;

// pre-push 钩子会注入 GIT_DIR 等变量；在子目录（frontend）里它们可能是相对路径而解析失败，
// 导致 base 退化为 HEAD、changed=0（门禁静默失效）。统一清掉并用 `git -C repoRoot` 调用。
const cleanGitEnv = { ...process.env };
for (const key of ['GIT_DIR', 'GIT_WORK_TREE', 'GIT_INDEX_FILE', 'GIT_PREFIX']) {
  delete cleanGitEnv[key];
}

function capture(cmd, args, options = {}) {
  const result = spawnSync(cmd, args, { cwd, encoding: 'utf8', ...options });
  if (result.status !== 0) {
    throw new Error(`${cmd} ${args.join(' ')} failed: ${result.stderr || ''}`);
  }
  return (result.stdout ?? '').trim();
}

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

const runStartedAt = Date.now();
const stepTimes = [];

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
  const result = spawnSync(command, { cwd, stdio: 'inherit', shell: true, env: cleanGitEnv });
  const seconds = (Date.now() - started) / 1000;
  const elapsed = seconds.toFixed(1);
  stepTimes.push({ label, seconds });
  if (result.status !== 0) {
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
    env: {
      ...cleanGitEnv,
      ...(process.allowedNodeEnvironmentFlags.has('--no-experimental-webstorage')
        ? {
            NODE_OPTIONS: [cleanGitEnv.NODE_OPTIONS, '--no-experimental-webstorage']
              .filter(Boolean)
              .join(' '),
          }
        : {}),
    },
  });
  const stripAnsi = (text) => text.replace(/\x1b\[[0-9;]*m/g, '');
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

const repoRoot = capture('git', ['rev-parse', '--show-toplevel'], { env: cleanGitEnv }).replace(
  /\\/g,
  '/',
);
const git = (args) => capture('git', ['-C', repoRoot, ...args], { env: cleanGitEnv });

function resolveBase(explicit) {
  if (explicit === 'merge-base' || explicit === 'auto') {
    try {
      return { base: git(['merge-base', 'origin/HEAD', 'HEAD']).trim(), fallback: null };
    } catch {
      try {
        return { base: git(['merge-base', 'origin/main', 'HEAD']).trim(), fallback: null };
      } catch {
        return { base: 'HEAD', fallback: 'HEAD' };
      }
    }
  }
  if (explicit) {
    git(['rev-parse', '--verify', explicit]);
    return { base: explicit, fallback: null };
  }
  try {
    return {
      base: git(['rev-parse', '--abbrev-ref', '--symbolic-full-name', '@{u}']).trim(),
      fallback: null,
    };
  } catch {
    try {
      git(['rev-parse', '--verify', 'origin/main']);
      return { base: 'origin/main', fallback: null };
    } catch {
      return { base: 'HEAD', fallback: 'HEAD' };
    }
  }
}

const frontendDir = cwd.replace(/\\/g, '/');
const prefix = frontendDir.startsWith(repoRoot) ? `${frontendDir.slice(repoRoot.length + 1)}/` : '';

const { base, fallback } = resolveBase(options.base);
if (fallback === 'HEAD') {
  console.warn(
    '[check:changed] WARNING: no upstream and no origin/main; base=HEAD makes the affected scope empty — gates may be vacuous.',
  );
}
const changedSinceBase = git(['diff', '--name-only', '--diff-filter=ACMR', base]).split(/\r?\n/);
const untracked = git(['ls-files', '--others', '--exclude-standard', '--full-name']).split(/\r?\n/);
const repoChanged = [...new Set([...changedSinceBase, ...untracked])].filter(Boolean);
const changed = repoChanged
  .filter((file) => file.startsWith(prefix))
  .map((file) => file.slice(prefix.length));
const rustChanged = repoChanged.some((file) => isRustPath(file));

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

const lintable = changed.filter((f) => /\.(ts|tsx|js|jsx)$/.test(f));
const prettierable = changed.filter((f) => /\.(ts|tsx|js|jsx|mjs|css|json|md)$/.test(f));
// 可跑相关测试的变更：`src/**`（应用源码）+ `dev/**`（dev 工具链/预览服务，
// 也有它自己的测试，如 dev/previewWorkspaceService/*.test.ts——此前只跑 src/，
// 导致 15 个 dev 测试文件完全在门禁之外，2026-11-12 retro 修正）。
// i18n 字典收窄仍只认已知字典路径（i18nTestScopes 对未知路径返回 null → 走 related）。
const srcChanges = changed.filter((f) => /^(src|dev)\//.test(f) && /\.(ts|tsx|js|jsx)$/.test(f));
// CSS 文本锁（测试用 `readFileSync` 读样式表）没有 ES import 边，`vitest related` 永远
// 选不中它们；只改 CSS 时门禁会一个测试都不跑。这里显式补跑样式锁。
const cssChanges = changed.filter((f) => /^src\/.*\.css$/.test(f));
// 文档/治理变更：`check:repo` 里的 docs-links / kb-counts / ui-manual / context-budget
// 平时只在 pre-push 跑；P5 文档同步常发生在收尾，这里按变更自动带上，避免漂移到推送才暴露。
// 根文档清单真源见 `adlo/scripts/root-docs.mjs`（增删根文档只改那里）。
const DOC_PATH_PATTERN = new RegExp(GOVERNANCE_DOC_PATTERN);
const docsChanged = repoChanged.filter((file) => DOC_PATH_PATTERN.test(file));

console.log(
  `[check:changed] base=${base} changed(frontend)=${changed.length} src=${srcChanges.length}`,
);

// 审查循环的轻量入口：只跑受影响测试，跳过 lint/typecheck/Rust（约 40s）。
// 放在静态项之前，任何 sig 变化引起的用例失效都不必等完整门禁才暴露。
if (options.testsOnly) {
  console.log('[check:changed] --tests-only: 只跑受影响 vitest（跳过静态项与 Rust）');
  runAffectedTests();
  console.log('\n[check:changed] OK (tests only)');
  process.exit(0);
}

// `lint:changed:fix`：只修本轮改动文件，避免 `eslint . --fix` 顺手改写无关
// 配置（2026-11-15 实测：仓库级 lint:fix 改写了 vite.config.ts，只能手工还原）。
if (options.fix) {
  if (lintable.length === 0) {
    console.log('[check:changed] --fix: no lintable changed files');
    process.exit(0);
  }
  if (lintable.length > 100) {
    console.error(
      '[check:changed] --fix refused: >100 changed lintable files; fix in batches or use the full lint:fix intentionally',
    );
    process.exit(1);
  }
  run(
    `eslint --fix (${lintable.length} files)`,
    `npx eslint --fix --no-warn-ignored ${lintable.map(quote).join(' ')}`,
  );
  console.log('[check:changed] fix done; rerun check:changed without --fix');
  process.exit(0);
}

// 改动文件按「零 warning」收口：warning 不阻断时容易长期残留（本仓实测 Array<T>
// 警告跨两轮门禁存活）。全量回退保留现状（vite.config 等既有 warning 不在本轮范围）。
// 注释断言先于静态项：它只读 diff 的新增注释，失败通常只是措辞问题；排在
// eslint/prettier/tsc 之后时，一处绝对措辞会让整条门禁白跑一两分钟
// （2026-12-09 实测两次）。
run(
  'comment claims (new code comments)',
  `node ../scripts/check-comment-claims.mjs --base ${quote(base)}`,
);
runFileList('eslint', 'npx eslint --max-warnings 0 --no-warn-ignored', lintable, 'npx eslint .');
runFileList(
  'prettier --check',
  'npx prettier --check',
  prettierable,
  'npx prettier --check "src/**/*.{ts,tsx,js,jsx,json,css,md}"',
);

for (const file of changed.filter((f) => f.endsWith('.mjs'))) {
  run(`node --check ${file}`, `node --check ${quote(file)}`);
}

// 配置加载冒烟：`vite.config.ts` 不在 tsc include 内，只有真正加载一次才能发现
// 相对路径/模块解析类错误（2026-10-25 曾漏掉一处 `../../scripts` 写错）。
run('vite config load', 'node scripts/check-vite-config.mjs');

// 源码卫生：注释里出现字面反斜杠加 n 通常意味着一次失败的批量替换（静默失效，无其它门禁可查）。
run('source hygiene', `node ../scripts/check-source-hygiene.mjs --base ${quote(base)}`);
// CSS 架构机械禁令（keyframes 属性 / `*` / `!important`）：只扫新增行，行级 allow 标记豁免。
run('css architecture', 'node scripts/check-css-architecture.mjs');
// 同一顶层类在两个样式表各定义一次会被后者静默覆盖（`.adl-btn` 曾踩过）。
// 此检查原只在 `check:repo`（合并前全仓门禁）里跑，日常改动期间看不见——
// 2026-12-05 实测：下沉共享规则后残留一份同名定义，`check:changed` 连过多轮。
run('css duplicate globals', 'node ../scripts/check-css-globals.mjs');
// 无作用域规则被**其它**样式表的同名规则按 import 顺序覆盖（与上一条互补：
// 上一条查「同一类重复定义」，本条查「同一类的属性被别处再声明一次」）。
// 2026-12-05 R2 rev7 实测：下沉 `.adl-tool-navigator__context--search` 后，
// terminal-panel.css 的孤儿 `padding-top: 0` 把搜索区上内边距 8px 压成 0。
run('css cascade overlap', 'node ../scripts/check-css-cascade.mjs');
run('css variables', 'node ../scripts/check-css-vars.mjs');
run('dead code (changed files only)', 'node scripts/check-dead-code.mjs');
// 测试里的选择器应能在源码中找到：未定义的 `is-*` / `adl-*` 类会让断言失去保护
// （2026-12-12 R1 实测）。否定断言（`toBeNull` / `toHaveLength(0)`）与动态类前缀
// 由脚本内部识别，不需要逐行豁免。
run('test selectors', 'node ../scripts/check-test-selectors.mjs');
// 源码字符串断言必须命中调用/消费位置；只命中 import/interface 时删除实现用例仍绿
// （2026-12-13 R1 实测 3 处，白耗两轮复审）。
run('source assertions', 'node ../scripts/check-source-assertions.mjs');
run(
  'unsafe safety (changed rust)',
  `node ../scripts/check-unsafe-safety.mjs --base ${quote(base)}`,
);

const tsChanges = changed.filter((file) => /\.(ts|tsx)$/.test(file));
if (tsChanges.length > 0) {
  run('typecheck', 'npx tsc --noEmit');
  run('typecheck (dev tooling)', 'npx tsc --noEmit -p dev/tsconfig.json');
} else {
  console.log('[check:changed] typecheck skipped (no TypeScript changes)');
}
// 与 pre-commit 同一棘轮，提前到日常门禁：store 测试新增 `as any` 不再等到
// 最后一次提交才暴露（2026-11-15 R2 实测 22 处）。
run('store cast ratchet', `node ../scripts/check-no-new-any.mjs --base ${quote(base)}`);
run(
  'bridge parity (changed files only)',
  `node ../scripts/check-bridge-parity.mjs --base ${quote(base)}`,
);

// 秒级检查（i18n / 术语表 / 文档）在静态项之后、Rust 与 vitest 之前：这些检查
// 放在 Rust 与 vitest 之后时，一处措辞错误会让整条门禁重跑一遍（2026-11-21 retro）。
// 注释断言已提前到本函数开头，单独失败时不重复跑静态项。
if (srcChanges.length > 0) {
  run('i18n coverage', 'npx tsx scripts/check-i18n-coverage.ts');
  run('i18n orphan regressions', 'npx tsx scripts/check-i18n-orphans.ts --changed');
  run('no bare CJK source', 'node scripts/check-no-cjk-source.mjs');
} else {
  console.log('[check:changed] i18n/source scans skipped (no frontend source changes)');
}
run('glossary', 'npx tsx scripts/check-glossary.ts');

if (docsChanged.length > 0) {
  run('docs links', 'node ../scripts/check-docs-links.mjs');
  run('doc source paths', 'node ../scripts/check-doc-source-paths.mjs');
  run('readme parity', 'node ../scripts/check-readme-parity.mjs');
  run('knowledge base counts', 'node ../scripts/check-kb-counts.mjs');
  run('ui manual selectors', 'node ../scripts/check-ui-manual-selectors.mjs');
  run('context budget', 'node ../scripts/check-context-budget.mjs');
} else {
  console.log('[check:changed] docs checks skipped (no docs/rules changes)');
}

if (process.env.ADL_SKIP_RUST === '1') {
  console.log('[check:changed] rust skipped (ADL_SKIP_RUST=1)');
} else if (rustChanged) {
  const baseArg = ` --base ${quote(base)}`;
  const skipTestArg = options.skipTests ? ' --skip-test' : '';
  run('rust (affected crates)', `node ../scripts/check-rust-changed.mjs${baseArg}${skipTestArg}`);
} else {
  console.log('[check:changed] rust skipped (no Rust changes)');
}

run('generated artifacts', 'node scripts/generate-md-theme-vars.mjs');
run(
  'generated artifact drift',
  `git -C "${repoRoot}" diff --exit-code -- ${prefix}src/styles/vendor`,
);

/**
 * 跑受影响测试：`src|dev` 的 `vitest related` + CSS 样式锁。
 *
 * 常规门禁与 `--tests-only` 共用本函数，两处落在同一 `--base` 变更集上。
 */
function runAffectedTests() {
  const flakyTests = loadFlakyTests();
  const flakyExcludeArgs = flakyTests.map((test) => ` --exclude ${quote(test)}`).join('');
  if (flakyTests.length > 0) {
    console.log(`[check:changed] excluding known flaky tests: ${flakyTests.join(', ')}`);
  }
  let ranTests = false;
  if (srcChanges.length > 0) {
    // i18n 字典被几乎所有组件引用：`vitest related` 会把整张导入图拉进来。
    // 仅当变更文件全部是**已知**字典域时才收窄，未知字典仍走 related（宁可多跑）。
    const i18nScopes = i18nTestScopes(srcChanges);
    if (i18nScopes) {
      runTests(
        `vitest scoped (i18n-only change -> ${i18nScopes.length} dirs)`,
        `npx vitest run ${i18nScopes.map(quote).join(' ')} --passWithNoTests --reporter=dot --silent=passed-only${flakyExcludeArgs}`,
      );
    } else {
      runTests(
        `vitest related (${srcChanges.length} changed source files)`,
        `npx vitest related ${srcChanges.map(quote).join(' ')} --passWithNoTests --reporter=dot --silent=passed-only${flakyExcludeArgs}`,
      );
    }
    ranTests = true;
  }
  if (cssChanges.length > 0) {
    // `src/styles` 下的测试全部是 CSS 文本守卫；`*.css.test.ts` 分散在组件旁。
    const cssTestFiles = git(['ls-files', 'src/**/*.css.test.ts'])
      .split(/\r?\n/)
      .map((file) => file.trim())
      .filter(Boolean)
      .map((file) => (prefix && file.startsWith(prefix) ? file.slice(prefix.length) : file));
    const targets = [...new Set([...cssTestFiles, 'src/styles'])];
    runTests(
      `vitest css style locks (${cssChanges.length} css files)`,
      `npx vitest run ${targets.map(quote).join(' ')} --passWithNoTests --reporter=dot --silent=passed-only${flakyExcludeArgs}`,
    );
    ranTests = true;
  }
  if (!ranTests) {
    console.log('[check:changed] tests skipped (no testable src/dev/css changes)');
  }
}

if (options.skipTests) {
  console.log('[check:changed] tests skipped (--skip-tests)');
} else {
  runAffectedTests();
}

printTimingSummary();

console.log(
  options.skipTests
    ? '\n[check:changed] OK (静态项通过；vitest 未运行 — --skip-tests)'
    : '\n[check:changed] OK',
);
