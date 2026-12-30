#!/usr/bin/env node
// Fast local gate: format, clippy, workspace tests, wasm check, script tests,
// golden screenshots and headless scene smoke.

import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');

function step(label, command, args) {
  console.log(`\n== ${label} ==`);
  const result = spawnSync(command, args, { cwd: ADLO_ROOT, stdio: 'inherit', shell: false });
  if (result.status !== 0) {
    console.error(`check: step failed (${label})`);
    process.exit(result.status || 1);
  }
}

const argv = new Set(process.argv.slice(2));
if (argv.has('--help') || argv.has('-h')) {
  console.log('usage: node scripts/check.mjs [--skip-wasm] [--skip-tests]');
  process.exit(0);
}

step('cargo fmt --all -- --check', 'cargo', ['fmt', '--all', '--', '--check']);
step('cargo clippy --workspace --all-targets -- -D warnings', 'cargo', ['clippy', '--workspace', '--all-targets', '--', '-D', 'warnings']);
if (!argv.has('--skip-tests')) {
  step('cargo test --workspace', 'cargo', ['test', '--workspace']);
  step('node --test scripts/*.test.mjs', process.execPath, ['--test', ...["scripts/scripts.test.mjs"]]);
}
if (!argv.has('--skip-wasm')) {
  step('cargo check -p adlo-rune --target wasm32-unknown-unknown', 'cargo', ['check', '-p', 'adlo-rune', '--target', 'wasm32-unknown-unknown']);
}
step('headless scene smoke', process.execPath, ['scripts/scene-smoke.mjs']);
step('screenshot golden regression', process.execPath, ['scripts/golden.mjs']);
console.log('\ncheck: all steps passed');
