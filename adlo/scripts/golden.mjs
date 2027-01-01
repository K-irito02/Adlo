#!/usr/bin/env node
// Screenshot golden regression for the headless scenes.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

import {
  assertDomain,
  goldenCaseName,
  goldenCases,
  selectGoldenCases,
} from './lib/scenes.mjs';
import { defaultJobs, parseJobs, runCommand, runPool } from './lib/process.mjs';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const REPO_ROOT = path.resolve(ADLO_ROOT, '..');
const DEFAULT_BIN = process.env.ADLO_BIN || path.join(ADLO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'adlo.exe' : 'adlo');
const DEFAULT_GOLDEN_DIR = path.join(ADLO_ROOT, 'rune-app', 'tests', 'golden');

export { goldenCases };

export function sha256(file) {
  return crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

export function parseArgs(argv) {
  const options = {
    update: false,
    only: null,
    domain: null,
    jobs: defaultJobs(),
    list: false,
    bin: DEFAULT_BIN,
    dir: DEFAULT_GOLDEN_DIR,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--update') options.update = true;
    else if (arg === '--only') {
      i += 1;
      if (i >= argv.length) throw new Error('--only requires a scene name');
      options.only = argv[i];
    } else if (arg === '--domain') {
      i += 1;
      if (i >= argv.length) throw new Error('--domain requires a domain name');
      options.domain = argv[i];
    } else if (arg === '--jobs') {
      i += 1;
      if (i >= argv.length) throw new Error('--jobs requires a positive integer');
      options.jobs = parseJobs(argv[i]);
    } else if (arg === '--list') options.list = true;
    else if (arg === '--adlo') {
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
  assertDomain(options.domain);
  return options;
}

export async function run(argv = process.argv.slice(2)) {
  let options;
  try {
    options = parseArgs(argv);
  } catch (error) {
    console.error(`golden: ${error.message}`);
    return 2;
  }
  if (options.help) {
    console.log('usage: node scripts/golden.mjs [--update] [--only SCENE[,CASE...]] [--domain NAME] [--jobs N] [--list] [--adlo BIN] [--out DIR]');
    return 0;
  }
  const selected = selectGoldenCases(goldenCases, { only: options.only, domain: options.domain });
  if (options.list) {
    for (const testCase of selected) console.log(goldenCaseName(testCase));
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
    const pending = new Map();
    let nextPrint = 0;
    const flush = () => {
      while (pending.has(nextPrint)) {
        const outcome = pending.get(nextPrint);
        pending.delete(nextPrint);
        nextPrint += 1;
        if (outcome.stream === 'error') console.error(outcome.text);
        else if (outcome.text !== null) console.log(outcome.text);
        if (outcome.failed) failed += 1;
      }
    };
    async function checkCase(testCase) {
      const name = goldenCaseName(testCase);
      const target = path.join(options.dir, name);
      const fresh = path.join(temp, name);
      const result = await runCommand(
        options.bin,
        [
          '--scene', testCase.scene,
          '--theme', testCase.theme,
          '--size', `${testCase.width}x${testCase.height}`,
          '--scale', '1',
          '--snap', fresh,
          ...(testCase.script ? ['--script', path.join(ADLO_ROOT, testCase.script)] : []),
        ],
        { timeout: 180000 },
      );
      if (result.status !== 0 || !fs.existsSync(fresh)) {
        return {
          failed: true,
          stream: 'error',
          text: `FAIL ${name}: scene failed (${result.status}): ${(result.stderr || result.stdout || '').trim().slice(0, 300)}`,
        };
      }
      if (options.update) {
        fs.copyFileSync(fresh, target);
        return { failed: false, stream: 'log', text: `UPDATED ${name} sha256=${sha256(target)}` };
      }
      if (!fs.existsSync(target)) {
        return {
          failed: true,
          stream: 'error',
          text: `FAIL ${name}: golden missing; run node scripts/golden.mjs --update and record why`,
        };
      }
      const expected = sha256(target);
      const actual = sha256(fresh);
      if (expected !== actual) {
        return {
          failed: true,
          stream: 'error',
          text: `FAIL ${name}: golden drift expected=${expected} actual=${actual}`,
        };
      }
      return { failed: false, stream: 'log', text: `ok ${name} sha256=${actual}` };
    }
    await runPool(selected, checkCase, {
      concurrency: options.jobs,
      onResult(outcome, index) {
        pending.set(index, outcome);
        flush();
      },
    });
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
  process.exitCode = await run();
}
