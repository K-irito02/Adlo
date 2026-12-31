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
  { scene: 'shell', theme: 'light', width: 640, height: 480, name: 'shell-640x480-light.png' },
  { scene: 'shell', theme: 'dark', width: 640, height: 480, name: 'shell-640x480-dark.png' },
  { scene: 'shell', theme: 'light', width: 1280, height: 800, name: 'shell-overlay-light.png', script: 'scripts/r0-shell-overlay.json' },
  { scene: 'shell', theme: 'dark', width: 1280, height: 800, name: 'shell-overlay-dark.png', script: 'scripts/r0-shell-overlay.json' },
  { scene: 'shell', theme: 'light', width: 1280, height: 800, name: 'shell-menu-light.png', script: 'scripts/r0-shell-menu.json' },
  { scene: 'shell', theme: 'light', width: 1280, height: 800, name: 'shell-menu-view-light.png', script: 'scripts/r0-shell-menu-view.json' },
  { scene: 'shell', theme: 'light', width: 1280, height: 800, name: 'shell-tabs-light.png', script: 'scripts/r0-shell-tabs.json' },
  { scene: 'leftbar', theme: 'light', width: 1280, height: 800, name: 'leftbar-light.png' },
  { scene: 'leftbar', theme: 'dark', width: 1280, height: 800, name: 'leftbar-dark.png' },
  { scene: 'leftbar', theme: 'light', width: 1280, height: 800, name: 'leftbar-sysmon-expanded-light.png', script: 'scripts/r1-leftbar-sysmon.json' },
  { scene: 'leftbar', theme: 'light', width: 1280, height: 800, name: 'leftbar-viewer-light.png', script: 'scripts/r1-leftbar-viewer.json' },
  { scene: 'leftbar', theme: 'light', width: 1280, height: 800, name: 'leftbar-image-viewer-light.png', script: 'scripts/r1-leftbar-image-viewer.json' },
  { scene: 'files', theme: 'light', width: 1280, height: 800, name: 'files-light.png' },
  { scene: 'files', theme: 'dark', width: 1280, height: 800, name: 'files-dark.png' },
  { scene: 'files', theme: 'light', width: 1280, height: 800, name: 'files-expanded-light.png', script: 'scripts/r2-files-expand.json' },
  { scene: 'files-search', theme: 'light', width: 1280, height: 800, name: 'files-search-light.png' },
  { scene: 'files-search', theme: 'dark', width: 1280, height: 800, name: 'files-search-dark.png' },
  { scene: 'files-preview', theme: 'light', width: 1280, height: 800, name: 'files-preview-light.png' },
  { scene: 'files-preview', theme: 'light', width: 1280, height: 800, name: 'files-editor-dirty-light.png', script: 'scripts/r2c-files-dirty.json' },
  { scene: 'files-preview', theme: 'light', width: 1280, height: 800, name: 'files-nav-collapsed-light.png', script: 'scripts/r2c2-files-nav-collapsed.json' },
  { scene: 'files-preview', theme: 'light', width: 1280, height: 800, name: 'files-preview-code-light.png', script: 'scripts/r2c2-files-preview-toggle.json' },
  { scene: 'files-markdown-preview', theme: 'light', width: 1280, height: 800, name: 'files-markdown-preview-light.png' },
  { scene: 'files-image-preview', theme: 'light', width: 1280, height: 800, name: 'files-image-preview-light.png' },
  { scene: 'files-outline', theme: 'light', width: 1280, height: 800, name: 'files-outline-light.png' },
  { scene: 'files', theme: 'light', width: 1280, height: 800, name: 'files-operation-light.png', script: 'scripts/r2b-files-operation.json' },
  { scene: 'changes', theme: 'light', width: 1280, height: 800, name: 'changes-light.png' },
  { scene: 'changes', theme: 'dark', width: 1280, height: 800, name: 'changes-dark.png' },
  { scene: 'changes-diff', theme: 'light', width: 1280, height: 800, name: 'changes-diff-light.png' },
  { scene: 'changes-diff', theme: 'dark', width: 1280, height: 800, name: 'changes-diff-dark.png' },
  { scene: 'changes-diff', theme: 'light', width: 1280, height: 800, name: 'changes-side-by-side-light.png', script: 'scripts/r3b-changes-side-by-side.json' },
  { scene: 'changes-diff', theme: 'light', width: 1280, height: 800, name: 'changes-preview-light.png', script: 'scripts/r3b-changes-preview.json' },
  { scene: 'changes-commit', theme: 'light', width: 1280, height: 800, name: 'changes-commit-light.png' },
  { scene: 'changes-discard-file', theme: 'light', width: 1280, height: 800, name: 'changes-discard-file-light.png' },
  { scene: 'terminal', theme: 'light', width: 1280, height: 800, name: 'terminal-light.png' },
  { scene: 'terminal', theme: 'dark', width: 1280, height: 800, name: 'terminal-dark.png' },
  { scene: 'terminal', theme: 'light', width: 1280, height: 800, name: 'terminal-groups-collapsed-light.png', script: 'scripts/r4b-terminal-groups-collapsed.json' },
  { scene: 'terminal-profile-menu', theme: 'light', width: 1280, height: 800, name: 'terminal-profile-menu-light.png' },
  { scene: 'terminal-profile-menu', theme: 'dark', width: 1280, height: 800, name: 'terminal-profile-menu-dark.png' },
  { scene: 'terminal-more-menu', theme: 'light', width: 1280, height: 800, name: 'terminal-more-menu-light.png' },
  { scene: 'terminal-more-menu', theme: 'dark', width: 1280, height: 800, name: 'terminal-more-menu-dark.png' },
  { scene: 'terminal-search', theme: 'light', width: 1280, height: 800, name: 'terminal-search-light.png' },
  { scene: 'terminal-search', theme: 'dark', width: 1280, height: 800, name: 'terminal-search-dark.png' },
  { scene: 'terminal-tab-menu', theme: 'light', width: 1280, height: 800, name: 'terminal-tab-menu-light.png' },
  { scene: 'terminal-tab-menu', theme: 'dark', width: 1280, height: 800, name: 'terminal-tab-menu-dark.png' },
  { scene: 'terminal-group-menu', theme: 'light', width: 1280, height: 800, name: 'terminal-group-menu-light.png' },
  { scene: 'terminal-group-menu', theme: 'dark', width: 1280, height: 800, name: 'terminal-group-menu-dark.png' },
  { scene: 'workspace-remove-confirm', theme: 'light', width: 1280, height: 800, name: 'workspace-remove-confirm-light.png' },
  { scene: 'workspace-remove-confirm', theme: 'dark', width: 1280, height: 800, name: 'workspace-remove-confirm-dark.png' },
  { scene: 'terminal-rename', theme: 'light', width: 1280, height: 800, name: 'terminal-rename-light.png' },
  { scene: 'terminal-rename', theme: 'dark', width: 1280, height: 800, name: 'terminal-rename-dark.png' },
  { scene: 'center-terminal', theme: 'light', width: 1280, height: 800, name: 'center-terminal-light.png' },
  { scene: 'center-terminal', theme: 'dark', width: 1280, height: 800, name: 'center-terminal-dark.png' },
  { scene: 'center-terminal-chooser', theme: 'light', width: 1280, height: 800, name: 'center-terminal-chooser-light.png' },
  { scene: 'center-terminal-chooser', theme: 'dark', width: 1280, height: 800, name: 'center-terminal-chooser-dark.png' },
  { scene: 'terminal-split', theme: 'light', width: 1280, height: 800, name: 'terminal-split-light.png' },
  { scene: 'terminal-split', theme: 'dark', width: 1280, height: 800, name: 'terminal-split-dark.png' },
  { scene: 'terminal-split-free', theme: 'light', width: 1280, height: 800, name: 'terminal-split-free-light.png' },
  { scene: 'terminal-split-free', theme: 'dark', width: 1280, height: 800, name: 'terminal-split-free-dark.png' },
  { scene: 'terminal-layout-card', theme: 'light', width: 1280, height: 800, name: 'terminal-layout-card-light.png' },
  { scene: 'terminal-layout-card', theme: 'dark', width: 1280, height: 800, name: 'terminal-layout-card-dark.png' },
  { scene: 'terminal-layout-card-swap', theme: 'light', width: 1280, height: 800, name: 'terminal-layout-card-swap-light.png' },
  { scene: 'terminal-layout-card-swap', theme: 'dark', width: 1280, height: 800, name: 'terminal-layout-card-swap-dark.png' },
  { scene: 'terminal-add-pane-menu', theme: 'light', width: 1280, height: 800, name: 'terminal-add-pane-menu-light.png' },
  { scene: 'terminal-add-pane-menu', theme: 'dark', width: 1280, height: 800, name: 'terminal-add-pane-menu-dark.png' },
  { scene: 'terminal-add-pane-tooltip', theme: 'light', width: 1280, height: 800, name: 'terminal-add-pane-tooltip-light.png' },
  { scene: 'terminal-add-pane-tooltip', theme: 'dark', width: 1280, height: 800, name: 'terminal-add-pane-tooltip-dark.png' },
  { scene: 'settings-general', theme: 'light', width: 1280, height: 800 },
  { scene: 'settings-general', theme: 'dark', width: 1280, height: 800 },
  { scene: 'settings-environment', theme: 'light', width: 1280, height: 800 },
  { scene: 'settings-environment', theme: 'dark', width: 1280, height: 800 },
  { scene: 'settings-terminal-wsl', theme: 'light', width: 1280, height: 800 },
  { scene: 'settings-terminal-wsl', theme: 'dark', width: 1280, height: 800 },
  { scene: 'settings-terminal-wsl-empty', theme: 'light', width: 1280, height: 800 },
  { scene: 'settings-terminal-wsl-empty', theme: 'dark', width: 1280, height: 800 },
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
      const name = testCase.name ?? `${testCase.scene}-${testCase.theme}.png`;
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
          ...(testCase.script ? ['--script', path.join(ADLO_ROOT, testCase.script)] : []),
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
