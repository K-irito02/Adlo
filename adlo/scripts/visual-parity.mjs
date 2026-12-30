#!/usr/bin/env node
// Old desktop Oracle vs the new Rune scenes, with explicit degradation and
// manual screenshot input. Pixel differences are reported, never a hard gate.

import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

import { decodePng, diffImages, encodePng } from './lib/png.mjs';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const REPO_ROOT = path.resolve(ADLO_ROOT, '..');
const DEFAULT_SCENES = ['base', 'gallery', 'shell', 'settings-general', 'settings-environment', 'wizard'];
const DEFAULT_THEMES = ['light', 'dark'];
const ORACLE_MESSAGE =
  'The old Tauri desktop Oracle has no automated headless screenshot endpoint in this workspace. ' +
  'Pass --manual-old DIR (files named <scene>-<theme>.png), --oracle-url BASE (GET BASE/<scene>-<theme>.png), ' +
  'or --oracle-cmd CMD (use {scene} {theme} {size} {width} {height} {out} placeholders).';

export function parseSize(value) {
  const match = /^(\d+)x(\d+)$/i.exec(String(value || '').trim());
  if (!match) throw new Error(`--size must be WxH, received ${JSON.stringify(value)}`);
  const width = Number(match[1]);
  const height = Number(match[2]);
  if (width < 64 || height < 64 || width > 8192 || height > 8192) {
    throw new Error(`--size out of range: ${value}`);
  }
  return { width, height, text: `${width}x${height}` };
}

export function parseArgs(argv) {
  const options = {
    scenes: [],
    themes: [],
    size: '1280x800',
    out: path.join(REPO_ROOT, '.screenshots', 'parity'),
    adlo: process.env.ADLO_BIN || path.join(ADLO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'adlo.exe' : 'adlo'),
    manualOld: null,
    manualNew: null,
    oracleUrl: null,
    oracleCmd: null,
    strict: false,
    help: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    const next = () => {
      if (i + 1 >= argv.length) throw new Error(`${arg} requires a value`);
      i += 1;
      return argv[i];
    };
    if (arg === '--scene') options.scenes.push(...next().split(',').map((s) => s.trim()).filter(Boolean));
    else if (arg === '--theme') options.themes.push(...next().split(',').map((s) => s.trim()).filter(Boolean));
    else if (arg === '--size') options.size = next();
    else if (arg === '--out') options.out = path.resolve(next());
    else if (arg === '--adlo') options.adlo = path.resolve(next());
    else if (arg === '--manual-old') options.manualOld = path.resolve(next());
    else if (arg === '--manual-new') options.manualNew = path.resolve(next());
    else if (arg === '--oracle-url') options.oracleUrl = next();
    else if (arg === '--oracle-cmd') options.oracleCmd = next();
    else if (arg === '--strict') options.strict = true;
    else if (arg === '--help' || arg === '-h') options.help = true;
    else throw new Error(`unknown argument: ${arg}`);
  }
  if (options.scenes.length === 0) options.scenes = [...DEFAULT_SCENES];
  if (options.themes.length === 0) options.themes = [...DEFAULT_THEMES];
  for (const theme of options.themes) {
    if (!['light', 'dark'].includes(theme)) throw new Error(`unsupported theme: ${theme}`);
  }
  options.parsedSize = parseSize(options.size);
  return options;
}

function findManual(dir, names) {
  if (!dir) return null;
  for (const name of names) {
    const candidate = path.join(dir, name);
    if (fs.existsSync(candidate) && fs.statSync(candidate).isFile()) return candidate;
  }
  return null;
}

function run(command, args, options = {}) {
  return spawnSync(command, args, {
    encoding: 'utf8',
    timeout: options.timeout || 180000,
    shell: options.shell || false,
    cwd: options.cwd || undefined,
  });
}

function copyManual(source, destination) {
  fs.mkdirSync(path.dirname(destination), { recursive: true });
  fs.copyFileSync(source, destination);
}

async function resolveOracle(options, scene, theme, caseDir) {
  const names = [`old-${scene}-${theme}.png`, `${scene}-${theme}.png`, `${scene}-${theme}-old.png`];
  if (options.manualOld) {
    const source = findManual(options.manualOld, names);
    if (source) {
      const destination = path.join(caseDir, 'old.png');
      copyManual(source, destination);
      return { mode: 'manual-old', status: 'ok', path: destination, source, message: 'manual old screenshot' };
    }
    return { mode: 'manual-old', status: 'unavailable', path: null, message: `manual old screenshot not found in ${options.manualOld} (expected ${names[0]})` };
  }
  if (options.oracleUrl) {
    const base = options.oracleUrl.replace(/\/+$/, '');
    const url = `${base}/${scene}-${theme}.png`;
    try {
      const response = await fetch(url, { signal: AbortSignal.timeout(8000) });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const bytes = Buffer.from(await response.arrayBuffer());
      decodePng(bytes);
      const destination = path.join(caseDir, 'old.png');
      fs.writeFileSync(destination, bytes);
      return { mode: 'oracle-url', status: 'ok', path: destination, source: url, message: 'downloaded from Oracle URL convention' };
    } catch (error) {
      return { mode: 'oracle-url', status: 'unavailable', path: null, message: `Oracle URL ${url} failed: ${error.message}` };
    }
  }
  if (options.oracleCmd) {
    const destination = path.join(caseDir, 'old.png');
    const replacements = {
      '{scene}': scene,
      '{theme}': theme,
      '{size}': options.parsedSize.text,
      '{width}': String(options.parsedSize.width),
      '{height}': String(options.parsedSize.height),
      '{out}': destination,
    };
    let command = options.oracleCmd;
    for (const [key, value] of Object.entries(replacements)) command = command.split(key).join(value);
    const result = run(command, [], { shell: true });
    if (result.status === 0 && fs.existsSync(destination)) {
      return { mode: 'oracle-cmd', status: 'ok', path: destination, source: command, message: 'old screenshot produced by oracle command' };
    }
    return { mode: 'oracle-cmd', status: 'unavailable', path: null, message: `oracle command failed (${result.status}): ${(result.stderr || result.stdout || '').trim().slice(0, 300)}` };
  }
  return { mode: 'unavailable', status: 'unavailable', path: null, message: ORACLE_MESSAGE };
}

function summarizeTree(tree) {
  if (!tree || !Array.isArray(tree.elements)) return null;
  const elements = tree.elements;
  const texts = elements.filter((e) => typeof e.text === 'string' && e.text.trim()).map((e) => e.text.trim());
  const regions = elements
    .filter((e) => ['region', 'toolbar', 'tablist', 'navigation', 'dialog'].includes(e.role))
    .slice(0, 40)
    .map((e) => ({ key: e.key, role: e.role, label: e.label, rect: e.rect }));
  const visibleKeys = elements.map((e) => e.key).filter(Boolean);
  return {
    elementCount: elements.length,
    viewport: tree.viewport,
    scale: tree.scale,
    warnings: tree.warnings || [],
    regions,
    texts: texts.slice(0, 120),
    textCount: texts.length,
    keys: visibleKeys.slice(0, 240),
    keyCount: visibleKeys.length,
  };
}

function generateNew(options, scene, theme, caseDir) {
  const newPath = path.join(caseDir, 'new.png');
  const treePath = path.join(caseDir, 'tree.json');
  fs.mkdirSync(caseDir, { recursive: true });
  if (options.manualNew) {
    const source = findManual(options.manualNew, [`${scene}-${theme}.png`, `new-${scene}-${theme}.png`]);
    if (!source) throw new Error(`manual new screenshot not found in ${options.manualNew} for ${scene}/${theme}`);
    copyManual(source, newPath);
    return { newPath, tree: null, treePath: null };
  }
  if (!fs.existsSync(options.adlo)) throw new Error(`adlo binary not found: ${options.adlo}`);
  const args = [
    '--scene', scene,
    '--theme', theme,
    '--size', options.parsedSize.text,
    '--scale', '1',
    '--snap', newPath,
    '--tree', treePath,
  ];
  const result = run(options.adlo, args);
  if (result.status !== 0 || !fs.existsSync(newPath)) {
    throw new Error(`adlo scene ${scene}/${theme} failed (${result.status}): ${(result.stderr || result.stdout || '').trim().slice(0, 500)}`);
  }
  let tree = null;
  if (fs.existsSync(treePath)) {
    try {
      tree = JSON.parse(fs.readFileSync(treePath, 'utf8'));
    } catch {
      tree = null;
    }
  }
  return { newPath, tree, treePath };
}

function relativeTo(root, file) {
  return path.relative(root, file).split(path.sep).join('/');
}

export async function runCase(options, scene, theme, outRoot) {
  const caseDir = path.join(outRoot, scene, theme);
  fs.mkdirSync(caseDir, { recursive: true });
  const generated = generateNew(options, scene, theme, caseDir);
  const newImage = decodePng(fs.readFileSync(generated.newPath));
  const oracle = await resolveOracle(options, scene, theme, caseDir);
  const report = {
    scene,
    theme,
    requestedSize: options.size,
    new: { path: 'new.png', width: newImage.width, height: newImage.height },
    tree: generated.treePath ? 'tree.json' : null,
    layout: summarizeTree(generated.tree),
    oracle: {
      mode: oracle.mode,
      status: oracle.status,
      old: oracle.status === 'ok' ? 'old.png' : null,
      source: oracle.source || null,
      message: oracle.message,
    },
    diff: null,
  };
  if (oracle.status === 'ok') {
    const oldImage = decodePng(fs.readFileSync(path.join(caseDir, 'old.png')));
    const result = diffImages(oldImage, newImage);
    const diffPath = path.join(caseDir, 'diff.png');
    fs.writeFileSync(diffPath, encodePng(result.width, result.height, result.diff));
    report.old = { path: 'old.png', width: oldImage.width, height: oldImage.height };
    report.diff = {
      path: 'diff.png',
      width: result.width,
      height: result.height,
      changedPixels: result.changedPixels,
      totalPixels: result.totalPixels,
      pixelDiffRatio: Number(result.diffRatio.toFixed(6)),
      maxChannelDelta: result.maxChannelDelta,
      meanChannelDelta: Number(result.meanChannelDelta.toFixed(4)),
      sizeMismatch: result.sizeMismatch,
    };
  } else {
    report.old = null;
  }
  fs.writeFileSync(path.join(caseDir, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  return report;
}

export async function main(argv = process.argv.slice(2)) {
  let options;
  try {
    options = parseArgs(argv);
  } catch (error) {
    console.error(`visual-parity: ${error.message}`);
    return 2;
  }
  if (options.help) {
    console.log(`adlo visual parity
usage: node scripts/visual-parity.mjs [--scene S]... [--theme light|dark]... [--size WxH]
       [--out DIR] [--adlo BIN] [--manual-old DIR] [--manual-new DIR]
       [--oracle-url BASE] [--oracle-cmd CMD] [--strict]

Pixel differences are reported only (exit 0) unless generation fails or --strict is set.
Oracle unavailable is an explicit degraded report, never a silent success.`);
    return 0;
  }
  fs.mkdirSync(options.out, { recursive: true });
  const cases = [];
  let failed = 0;
  for (const scene of options.scenes) {
    for (const theme of options.themes) {
      try {
        const result = await runCase(options, scene, theme, options.out);
        cases.push({ scene, theme, report: `${scene}/${theme}/report.json`, ...result });
        const state = result.oracle.status === 'ok' ? `diff=${result.diff.pixelDiffRatio}` : 'oracle unavailable (degraded)';
        console.log(`${scene}/${theme}: new ${result.new.width}x${result.new.height}, ${state}`);
        if (result.oracle.status !== 'ok') console.log(`  ${result.oracle.message}`);
      } catch (error) {
        failed += 1;
        cases.push({ scene, theme, error: error.message });
        console.error(`${scene}/${theme}: FAILED ${error.message}`);
      }
    }
  }
  const degraded = cases.some((item) => item.oracle?.status === 'unavailable');
  const status = failed > 0 ? 'failed' : degraded ? 'degraded' : 'complete';
  const report = {
    generatedAt: new Date().toISOString(),
    tool: 'adlo/scripts/visual-parity.mjs',
    policy: 'pixel differences are report-only; intentional differences belong in adlo/docs/parity/feature-ledger.md',
    size: options.parsedSize.text,
    oracle: {
      mode: options.manualOld ? 'manual-old' : options.oracleUrl ? 'oracle-url' : options.oracleCmd ? 'oracle-cmd' : 'unavailable',
      message: degraded ? ORACLE_MESSAGE : 'Oracle screenshots supplied by caller.',
    },
    status,
    cases,
  };
  fs.writeFileSync(path.join(options.out, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
  console.log(`visual-parity: ${status}; report ${path.join(options.out, 'report.json')}`);
  if (failed > 0) return 1;
  if (options.strict && degraded) return 1;
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = await main();
}
