#!/usr/bin/env node
// Headless scene accessibility/tree smoke checks. Uses fixtures (no server).

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  assertDomain,
  findA11y,
  scenes,
  sceneEntry,
  selectScenes,
} from './lib/scenes.mjs';
import { defaultJobs, parseJobs, runCommand, runPool } from './lib/process.mjs';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const DEFAULT_BIN = process.env.ADLO_BIN || path.join(ADLO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'adlo.exe' : 'adlo');

export const SCENES = Object.fromEntries(scenes.map((entry) => [entry.name, entry.smoke.keys]));

export function validateScene(scene, tree) {
  const entry = sceneEntry(scene);
  if (!entry) throw new Error(`unknown scene: ${scene}`);
  const errors = [];
  const elements = tree.elements || [];
  const byKey = new Map(elements.filter((e) => e.key).map((e) => [e.key, e]));
  for (const key of entry.smoke.keys) {
    if (!byKey.has(key)) errors.push(`missing element key ${key}`);
  }
  if (entry.smoke.validate) {
    errors.push(...entry.smoke.validate({ scene, tree, elements, byKey, findA11y }));
  }
  return errors;
}

export function parseArgs(argv) {
  const options = {
    bin: DEFAULT_BIN,
    jobs: defaultJobs(),
    only: null,
    domain: null,
    list: false,
    help: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--adlo') {
      i += 1;
      if (i >= argv.length) throw new Error('--adlo requires a path');
      options.bin = path.resolve(argv[i]);
    } else if (arg === '--jobs') {
      i += 1;
      if (i >= argv.length) throw new Error('--jobs requires a positive integer');
      options.jobs = parseJobs(argv[i]);
    } else if (arg === '--only') {
      i += 1;
      if (i >= argv.length) throw new Error('--only requires a scene name');
      options.only = argv[i];
    } else if (arg === '--domain') {
      i += 1;
      if (i >= argv.length) throw new Error('--domain requires a domain name');
      options.domain = argv[i];
    } else if (arg === '--list') options.list = true;
    else if (arg === '--help' || arg === '-h') options.help = true;
    else throw new Error(`unknown argument ${arg}`);
  }
  assertDomain(options.domain);
  return options;
}

export async function main(argv = process.argv.slice(2)) {
  let options;
  try {
    options = parseArgs(argv);
  } catch (error) {
    console.error(`scene-smoke: ${error.message}`);
    return 2;
  }
  if (options.help) {
    console.log('usage: node scripts/scene-smoke.mjs [--only SCENE[,...]] [--domain NAME] [--jobs N] [--list] [--adlo BIN]');
    return 0;
  }
  const selected = selectScenes(scenes, { only: options.only, domain: options.domain });
  if (options.list) {
    for (const entry of selected) console.log(entry.name);
    return 0;
  }
  if (!fs.existsSync(options.bin)) {
    console.error(`scene-smoke: adlo binary not found: ${options.bin}`);
    return 2;
  }
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'adlo-smoke-'));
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
        else console.log(outcome.text);
        if (outcome.failed) failed += 1;
      }
    };
    async function checkScene(entry) {
      const scene = entry.name;
      const treePath = path.join(temp, `${scene}.json`);
      const result = await runCommand(options.bin, ['--scene', scene, '--tree', treePath], { timeout: 120000 });
      if (result.status !== 0 || !fs.existsSync(treePath)) {
        return {
          failed: true,
          stream: 'error',
          text: `FAIL ${scene}: process failed (${result.status}): ${(result.stderr || result.stdout || '').trim().slice(0, 300)}`,
        };
      }
      const tree = JSON.parse(fs.readFileSync(treePath, 'utf8'));
      const errors = validateScene(scene, tree);
      if (errors.length) {
        return { failed: true, stream: 'error', text: `FAIL ${scene}: ${errors.join('; ')}` };
      }
      return { failed: false, stream: 'log', text: `ok ${scene}: ${tree.elements.length} elements` };
    }
    await runPool(selected, checkScene, {
      concurrency: options.jobs,
      onResult(outcome, index) {
        pending.set(index, outcome);
        flush();
      },
    });
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
  return failed > 0 ? 1 : 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = await main();
}
