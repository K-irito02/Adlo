#!/usr/bin/env node
// Screenshot golden regression for the headless scenes.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const REPO_ROOT = path.resolve(ADLO_ROOT, '..');
const DEFAULT_BIN = process.env.ADLO_BIN || path.join(ADLO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'adlo.exe' : 'adlo');
const DEFAULT_GOLDEN_DIR = path.join(ADLO_ROOT, 'rune-app', 'tests', 'golden');

export const goldenCases = [
  { scene: 'base', theme: 'light', width: 1280, height: 800 },
  { scene: 'base', theme: 'dark', width: 1280, height: 800 },
  { scene: 'gallery', theme: 'light', width: 1280, height: 1400 },
  { scene: 'gallery', theme: 'dark', width: 1280, height: 1400 },
  { scene: 'shell', theme: 'light', width: 1280, height: 800 },
  { scene: 'shell', theme: 'dark', width: 1280, height: 800 },
  { scene: 'settings-general', theme: 'light', width: 1280, height: 800 },
  { scene: 'settings-general', theme: 'dark', width: 1280, height: 800 },
  { scene: 'settings-environment', theme: 'light', width: 1280, height: 800 },
  { scene: 'settings-environment', theme: 'dark', width: 1280, height: 800 },
  { scene: 'wizard', theme: 'light', width: 1280, height: 800 },
  { scene: 'wizard', theme: 'dark', width: 1280, height: 800 },
];

export function sha256(file) {
  return crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

export function parseArgs(argv) {
  const options = { update: false, only: null, bin: DEFAULT_BIN, dir: DEFAULT_GOLDEN_DIR };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--update') options.update = true;
    else if (arg === '--only') {
      i += 1;
      if (i >= argv.length) throw new Error('--only requires a scene name');
      options.only = argv[i];
    } else if (arg === '--adlo') {
      i += 1;
      if (i >= argv.length) throw new Error('--adlo requires a path');
      options.bin = path.resolve(argv[i]);
    } else if (arg === '--out') {
      i += 1;
      if (i >= argv.length) throw new Error('--out requires a directory');
      options.dir = path.resolve(argv[i]);
    } else if (arg === '--help' || arg === '-h') options.help = true;
    else throw new Error(`unknown argument: ${arg}`);
  }
  return options;
}

export function run(argv = process.argv.slice(2)) {
  let options;
  try {
    options = parseArgs(argv);
  } catch (error) {
    console.error(`golden: ${error.message}`);
    return 2;
  }
  if (options.help) {
    console.log('usage: node scripts/golden.mjs [--update] [--only SCENE] [--adlo BIN] [--out DIR]');
    return 0;
  }
  if (!fs.existsSync(options.bin)) {
    console.error(`golden: adlo binary not found: ${options.bin}`);
    return 2;
  }
  fs.mkdirSync(options.dir, { recursive: true });
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'adlo-golden-'));
  let failed = 0;
  try {
    for (const testCase of goldenCases) {
      if (options.only && testCase.scene !== options.only) continue;
      const name = `${testCase.scene}-${testCase.theme}.png`;
      const target = path.join(options.dir, name);
      const fresh = path.join(temp, name);
      const result = spawnSync(
        options.bin,
        [
          '--scene', testCase.scene,
          '--theme', testCase.theme,
          '--size', `${testCase.width}x${testCase.height}`,
          '--scale', '1',
          '--snap', fresh,
        ],
        { encoding: 'utf8', timeout: 180000 },
      );
      if (result.status !== 0 || !fs.existsSync(fresh)) {
        failed += 1;
        console.error(`FAIL ${name}: scene failed (${result.status}): ${(result.stderr || result.stdout || '').trim().slice(0, 300)}`);
        continue;
      }
      if (options.update) {
        fs.copyFileSync(fresh, target);
        console.log(`UPDATED ${name} sha256=${sha256(target)}`);
        continue;
      }
      if (!fs.existsSync(target)) {
        failed += 1;
        console.error(`FAIL ${name}: golden missing; run node scripts/golden.mjs --update and record why`);
        continue;
      }
      const expected = sha256(target);
      const actual = sha256(fresh);
      if (expected !== actual) {
        failed += 1;
        console.error(`FAIL ${name}: golden drift expected=${expected} actual=${actual}`);
      } else {
        console.log(`ok ${name} sha256=${actual}`);
      }
    }
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
  if (options.update) {
    console.log('golden update complete. Visual changes need an explanation in adlo/docs/parity/feature-ledger.md.');
    return failed > 0 ? 1 : 0;
  }
  if (failed > 0) {
    console.error(`golden: ${failed} case(s) drifted or failed`);
    return 1;
  }
  console.log('golden: all selected cases match');
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = run();
}
