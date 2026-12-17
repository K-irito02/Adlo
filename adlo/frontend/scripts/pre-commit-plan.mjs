#!/usr/bin/env node
/**
 * `.husky/pre-commit` 的 staged 变量求值器：从 stdin 读取 git 暂存路径（每行一个），
 * 交给 changed-gate-plan.mjs 的类别判定，再输出 shell 变量赋值供 hook eval。
 * 类别标志与 check:changed 共享同一份谓词，hook 不再维护独立 grep。
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  classifyChangedPaths,
  isCssPath,
  isDocsPath,
  isMjsPath,
  isRustSourcePath,
  isTsPath,
} from './changed-gate-plan.mjs';

const SCRIPT_PATH = fileURLToPath(import.meta.url);

function shellQuote(value) {
  return `'${String(value).replaceAll("'", "'\\''")}'`;
}

function normalizeStaged(stagedPaths) {
  return stagedPaths
    .map((file) => String(file).replace(/\r$/, ''))
    .filter((file) => file.length > 0);
}

/** Staged 路径 → hook 需要的变量表（值保留 git 原始仓库相对路径）。 */
export function preCommitEnv(stagedPaths = []) {
  const staged = normalizeStaged(stagedPaths);
  const categories = classifyChangedPaths(staged);
  const matching = (predicate) => staged.filter(predicate).join('\n');
  const byCategory = (flag, predicate) => (categories[flag] ? matching(predicate) : '');

  return {
    HAS_TS: byCategory('ts', isTsPath),
    HAS_CSS: byCategory('css', isCssPath),
    HAS_RUST: byCategory('rust', isRustSourcePath),
    HAS_DOCS: byCategory('docs', isDocsPath),
    HAS_SCRIPTS: matching((file) => /^adlo\/scripts\//.test(file) || /^\.husky\//.test(file)),
    HAS_BUILTIN: matching((file) => file.startsWith('adlo/packages/builtin-plugins/')),
    LINTABLE: matching((file) => /^adlo\/frontend\/.*\.(?:ts|tsx|js|jsx|mjs|cjs)$/.test(file)),
    FORMATTABLE: matching(
      (file) => file.startsWith('adlo/frontend/') || /^adlo\/scripts\/.*\.mjs$/.test(file),
    ),
    MJSFILES: byCategory('mjs', isMjsPath),
    README_STAGED: matching((file) => /^README(?:\.en)?\.md$/.test(file)),
    RUSTFILES: byCategory('rust', isRustSourcePath),
    DEPS: matching(
      (file) =>
        /^adlo\/(?:Cargo\.lock|Cargo\.toml|package\.json|pnpm-lock\.yaml|pnpm-workspace\.yaml)$/.test(
          file,
        ) || file === 'adlo/frontend/package.json',
    ),
  };
}

/** 变量表 → shell 赋值行（单引号转义，值可含换行）。 */
export function formatPreCommitEnv(env) {
  return Object.entries(env)
    .map(([name, value]) => `${name}=${shellQuote(value)}`)
    .join('\n');
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === path.resolve(SCRIPT_PATH).toLowerCase();

if (isMain) {
  const staged = readFileSync(0, 'utf8').split(/\r?\n/);
  process.stdout.write(`${formatPreCommitEnv(preCommitEnv(staged))}\n`);
}
