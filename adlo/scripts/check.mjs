#!/usr/bin/env node
// Fast local gate: format, clippy, workspace tests, wasm check, script tests,
// golden screenshots and headless scene smoke.

import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const SCRIPT_TESTS = fs
  .readdirSync(SCRIPT_DIR)
  .filter((name) => name.endsWith('.test.mjs'))
  .sort()
  .map((name) => `scripts/${name}`);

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
  console.log(`usage: node scripts/check.mjs [--skip-wasm] [--skip-tests] [--skip-smoke] [--skip-golden] [--fast]

  --skip-wasm    skip the wasm32 cargo check
  --skip-tests   skip cargo tests and script tests
  --skip-smoke   skip the headless scene smoke
  --skip-golden  skip the screenshot golden regression
  Every run first checks source file sizes against scripts/file-size-baseline.json.
  --fast         quick Rust loop: file-size guard + fmt + clippy + cargo test -p adlo-rune --lib;
                 skips workspace tests, script tests, wasm, smoke and golden`);
  process.exit(0);
}

const fast = argv.has('--fast');
const skipTests = argv.has('--skip-tests');
const skipWasm = fast || argv.has('--skip-wasm');
const skipSmoke = fast || argv.has('--skip-smoke');
const skipGolden = fast || argv.has('--skip-golden');

step('source file size guard', process.execPath, ['scripts/check-file-size.mjs']);
step('cargo fmt --all -- --check', 'cargo', ['fmt', '--all', '--', '--check']);
step('cargo clippy --workspace --all-targets -- -D warnings', 'cargo', ['clippy', '--workspace', '--all-targets', '--', '-D', 'warnings']);
if (!skipTests) {
  if (fast) {
    step('cargo test -p adlo-rune --lib', 'cargo', ['test', '-p', 'adlo-rune', '--lib']);
  } else {
    step('cargo test --workspace', 'cargo', ['test', '--workspace']);
    step('node --test scripts/*.test.mjs', process.execPath, ['--test', ...SCRIPT_TESTS]);
  }
}
if (!skipWasm) {
  step('cargo check -p adlo-rune --target wasm32-unknown-unknown', 'cargo', ['check', '-p', 'adlo-rune', '--target', 'wasm32-unknown-unknown']);
}
if (!skipSmoke || !skipGolden) {
  step('cargo build -p adlo-rune --bin adlo', 'cargo', ['build', '-p', 'adlo-rune', '--bin', 'adlo']);
}
if (!skipSmoke) step('headless scene smoke', process.execPath, ['scripts/scene-smoke.mjs']);
if (!skipGolden) step('screenshot golden regression', process.execPath, ['scripts/golden.mjs']);
console.log('\ncheck: all steps passed');
