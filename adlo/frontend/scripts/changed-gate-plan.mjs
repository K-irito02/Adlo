/**
 * 变更类别 → 受影响门禁的步骤判定表（check:changed 与 pre-commit 共用）。
 *
 * `classifyChangedPaths` 按仓库根相对路径判定 ts / css / docs / rust / mjs 类别；
 * `.husky/pre-commit` 经 `pre-commit-plan.mjs` 调用这里，`check:changed` 消费
 * `planForChanged` 产出的 gates / docs / mjs / steps / 测试计划，不再各自维护谓词。
 * `rust` 类别对齐 pre-commit 的 `.rs` 源文件谓词；`rustAffected` 使用
 * `check-rust-changed.mjs` 的 `isRustPath`（含 Cargo.toml / Cargo.lock 等工作区文件），
 * 仅决定 Rust 门禁是否上场。全仓零基线不变量仍由 `check:repo` 与 pre-commit 覆盖，
 * 不在这里判。
 */
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isRustPath } from '../../scripts/check-rust-changed.mjs';
import { GOVERNANCE_DOC_PATTERN } from '../../scripts/root-docs.mjs';

const TS_PATH = /^adlo\/.*\.(?:ts|tsx)$/;
const CSS_PATH = /^adlo\/.*\.css$/;
const RUST_SOURCE_PATH = /^adlo\/(?:crates\/[^/]+|src-tauri|browser-engine|rune-app)\/.*\.rs$/;
const DOCS_PATH = new RegExp(GOVERNANCE_DOC_PATTERN);
const README_PATH = /^README(?:\.en)?\.md$/;
const MJS_PATH = /^adlo\/.*\.mjs$/;
const DEPENDENCY_MANIFEST_PATH =
  /^adlo\/(?:Cargo\.lock|Cargo\.toml|package\.json|pnpm-lock\.yaml|pnpm-workspace\.yaml)$/;
const FRONTEND_PACKAGE_JSON_PATH = 'adlo/frontend/package.json';

/** 依赖清单 / 锁文件变化可能让第三方声明生成物过期（notices:check 口径）。 */
export function isDependencyManifestPath(file) {
  const normalized = String(file).replace(/\\/g, '/');
  return DEPENDENCY_MANIFEST_PATH.test(normalized) || normalized === FRONTEND_PACKAGE_JSON_PATH;
}

export function resolveFrontendDir(scriptUrl) {
  return resolve(dirname(fileURLToPath(scriptUrl)), '..');
}

/**
 * Derive the frontend cwd and repo-relative prefix from the script location.
 * Callers running from `adlo/` therefore get the same prefix as frontend cwd.
 */
export function resolveFrontendInvocation(scriptUrl, repoRoot) {
  const cwd = resolveFrontendDir(scriptUrl);
  const rootPosix = String(repoRoot).replace(/\\/g, '/').replace(/\/+$/, '');
  const dirPosix = cwd.replace(/\\/g, '/');
  const prefix = dirPosix.startsWith(`${rootPosix}/`)
    ? `${dirPosix.slice(rootPosix.length + 1)}/`
    : '';
  return { cwd, prefix };
}

export function isTsPath(file) {
  return TS_PATH.test(file);
}

export function isCssPath(file) {
  return CSS_PATH.test(file);
}

export function isDocsPath(file) {
  return DOCS_PATH.test(file) || README_PATH.test(file);
}

export function isRustSourcePath(file) {
  return RUST_SOURCE_PATH.test(file);
}

export function isMjsPath(file) {
  return MJS_PATH.test(file);
}

/**
 * Resolve frontend-relative CSS style-lock targets from `git ls-files` output.
 *
 * Keeps repository-root-relative paths under `<prefix>src/` ending with
 * `.css.test.ts`, strips the frontend prefix and dedupes in input order.
 * Callers add `src/styles` for the shared style guards.
 */
export function resolveCssStyleLockTargets(lsFilesOutput, prefix = '') {
  const normalizedPrefix = prefix
    ? `${String(prefix).replace(/\\/g, '/').replace(/\/+$/, '')}/`
    : '';
  const scopePrefix = `${normalizedPrefix}src/`;
  const targets = new Set();
  for (const raw of String(lsFilesOutput ?? '').split(/\0|\r?\n/)) {
    const file = raw.trim().replace(/\\/g, '/');
    if (!file || !file.startsWith(scopePrefix) || !/\.css\.test\.ts$/.test(file)) {
      continue;
    }
    targets.add(file.slice(normalizedPrefix.length));
  }
  return [...targets];
}

/** 仓库根相对路径 → 类别标志；谓词与 `.husky/pre-commit` 共享。 */
export function classifyChangedPaths(changed = []) {
  const files = changed.map((file) => String(file).replace(/\\/g, '/'));
  return {
    ts: files.some(isTsPath),
    css: files.some(isCssPath),
    docs: files.some(isDocsPath),
    notices: files.some(isDependencyManifestPath),
    rust: files.some(isRustSourcePath),
    rustAffected: files.some((file) => isRustPath(file)),
    mjs: files.some(isMjsPath),
  };
}

/**
 * 完整变更计划：类别标志、13 个类别作用域门禁、docs/mjs 标志与测试计划。
 *
 * `changed` 是仓库根相对路径列表；`options.frontendPrefix` 指定前端工作目录相对
 * 仓库根的前缀（缺省 `adlo/frontend/`），用于产出 CLI 直接消费的前端相对文件表。
 */
export function planForChanged({ changed = [], options = {} } = {}) {
  const files = changed.map((file) => String(file).replace(/\\/g, '/'));
  const categories = classifyChangedPaths(files);
  const frontendPrefix = options.frontendPrefix ?? 'adlo/frontend/';
  const frontendChanged = files
    .filter((file) => file.startsWith(frontendPrefix))
    .map((file) => file.slice(frontendPrefix.length));

  const lintable = frontendChanged.filter((file) => /\.(?:ts|tsx|js|jsx)$/.test(file));
  const prettierable = frontendChanged.filter((file) =>
    /\.(?:ts|tsx|js|jsx|mjs|css|json|md)$/.test(file),
  );
  const srcChanges = frontendChanged.filter(
    (file) => /^(?:src|dev)\//.test(file) && /\.(?:ts|tsx|js|jsx)$/.test(file),
  );
  const cssChanges = frontendChanged.filter((file) => /^src\/.*\.css$/.test(file));
  const typecheckFiles = frontendChanged.filter((file) => /\.(?:ts|tsx)$/.test(file));
  const mjsFiles = frontendChanged.filter((file) => file.endsWith('.mjs'));

  const gates = {
    notices: categories.notices,
    cssArchitecture: categories.css,
    cssGlobals: categories.css,
    cssCascade: categories.css,
    cssVars: categories.css,
    deadCode: categories.ts,
    testSelectors: categories.ts,
    sourceAssertions: categories.ts,
    cssGuardTests: categories.ts || categories.css,
    rustPlatformCfg: categories.rust,
    unsafeSafety: categories.rust,
    uiEvidence: cssChanges.length > 0,
    noCjkSource: categories.ts,
  };

  const steps = {
    rustAffected: categories.rustAffected,
    typecheck: typecheckFiles.length > 0,
    i18nScans: srcChanges.length > 0,
  };

  return {
    categories,
    gates,
    docs: categories.docs,
    mjs: categories.mjs,
    steps,
    testPlan: {
      srcChanges,
      cssChanges,
    },
    files: {
      frontend: frontendChanged,
      docs: files.filter(isDocsPath),
      mjs: mjsFiles,
      lintable,
      prettierable,
      typecheck: typecheckFiles,
    },
  };
}
