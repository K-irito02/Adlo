import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { decodePng, diffImages, encodePng } from './lib/png.mjs';
import { main as visualParity, parseArgs, parseSize } from './visual-parity.mjs';
import {
  DOMAINS,
  goldenCaseName,
  goldenCases as manifestGoldenCases,
  matchesOnly,
  parseOnlyPatterns,
  sceneEntry,
  scenes,
  selectGoldenCases,
  selectScenes,
} from './lib/scenes.mjs';
import { defaultJobs, parseJobs, runPool } from './lib/process.mjs';
import { goldenCases, parseArgs as parseGoldenArgs } from './golden.mjs';
import { parseArgs as parseSmokeArgs, SCENES, validateScene } from './scene-smoke.mjs';

const ADLO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

function solid(width, height, rgba) {
  const data = Buffer.alloc(width * height * 4);
  for (let i = 0; i < width * height; i += 1) rgba.forEach((value, channel) => { data[i * 4 + channel] = value; });
  return encodePng(width, height, data);
}

test('png round-trips RGBA pixels', () => {
  const png = solid(4, 3, [10, 20, 30, 255]);
  const image = decodePng(png);
  assert.equal(image.width, 4);
  assert.equal(image.height, 3);
  assert.deepEqual([...image.data.subarray(0, 4)], [10, 20, 30, 255]);
});

test('pixel diff reports identical and changed pixels', () => {
  const before = decodePng(solid(4, 4, [0, 0, 0, 255]));
  const same = decodePng(solid(4, 4, [0, 0, 0, 255]));
  assert.equal(diffImages(before, same).diffRatio, 0);
  const changedData = Buffer.from(before.data);
  changedData[0] = 255;
  const after = { width: 4, height: 4, data: changedData };
  const result = diffImages(before, after);
  assert.equal(result.changedPixels, 1);
  assert.equal(result.diffRatio, 1 / 16);
  assert.equal(result.sizeMismatch, false);
});

test('size parsing rejects malformed values', () => {
  assert.deepEqual(parseSize('1280x800'), { width: 1280, height: 800, text: '1280x800' });
  assert.throws(() => parseSize('1280'));
  assert.throws(() => parseArgs(['--theme', 'neon']));
});

test('visual parity success path writes old/new/diff and a complete report', async () => {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'adlo-parity-test-'));
  try {
    const oldDir = path.join(temp, 'old');
    const newDir = path.join(temp, 'new');
    const out = path.join(temp, 'out');
    fs.mkdirSync(oldDir, { recursive: true });
    fs.mkdirSync(newDir, { recursive: true });
    fs.writeFileSync(path.join(oldDir, 'base-light.png'), solid(64, 64, [0, 0, 0, 255]));
    const newData = Buffer.alloc(64 * 64 * 4);
    for (let i = 0; i < 64 * 64; i += 1) newData.set([255, 255, 255, 255], i * 4);
    fs.writeFileSync(path.join(newDir, 'base-light.png'), encodePng(64, 64, newData));
    const code = await visualParity([
      '--scene', 'base', '--theme', 'light', '--size', '64x64',
      '--manual-old', oldDir, '--manual-new', newDir, '--out', out,
    ]);
    assert.equal(code, 0);
    const report = JSON.parse(fs.readFileSync(path.join(out, 'report.json'), 'utf8'));
    assert.equal(report.status, 'complete');
    assert.equal(report.cases.length, 1);
    assert.equal(report.cases[0].diff.pixelDiffRatio, 1);
    for (const file of ['old.png', 'new.png', 'diff.png', 'report.json']) {
      assert.ok(fs.existsSync(path.join(out, 'base', 'light', file)), `${file} missing`);
    }
    assert.ok(report.cases[0].layout === null);
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
});

test('missing oracle is an explicit degraded report, not a silent success', async () => {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'adlo-parity-degraded-'));
  try {
    const newDir = path.join(temp, 'new');
    const out = path.join(temp, 'out');
    fs.mkdirSync(newDir, { recursive: true });
    fs.writeFileSync(path.join(newDir, 'base-light.png'), solid(64, 64, [10, 10, 10, 255]));
    const code = await visualParity([
      '--scene', 'base', '--theme', 'light', '--size', '64x64',
      '--manual-new', newDir, '--out', out,
    ]);
    assert.equal(code, 0);
    const report = JSON.parse(fs.readFileSync(path.join(out, 'report.json'), 'utf8'));
    assert.equal(report.status, 'degraded');
    assert.equal(report.cases[0].oracle.status, 'unavailable');
    assert.equal(report.cases[0].old, null);
    assert.equal(report.cases[0].diff, null);
    assert.match(report.cases[0].oracle.message, /--manual-old/);
    assert.equal(fs.existsSync(path.join(out, 'base', 'light', 'old.png')), false);
    assert.equal(fs.existsSync(path.join(out, 'base', 'light', 'diff.png')), false);
    assert.ok(fs.existsSync(path.join(out, 'base', 'light', 'new.png')));
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
});

test('bad CLI configuration exits non-zero', async () => {
  const code = await visualParity(['--scene', 'base', '--size', 'bad']);
  assert.equal(code, 2);
});

test('scene manifest carries 36 scenes and 82 golden cases with smoke coverage', () => {
  assert.equal(scenes.length, 36);
  assert.equal(goldenCases.length, 82);
  assert.equal(manifestGoldenCases, goldenCases);
  assert.equal(new Set(scenes.map((entry) => entry.name)).size, 36);
  assert.equal(new Set(goldenCases.map(goldenCaseName)).size, 82);
  assert.equal(Object.keys(SCENES).length, 36);
  for (const entry of scenes) {
    assert.ok(DOMAINS.includes(entry.domain), `${entry.name} has unknown domain ${entry.domain}`);
    assert.ok(Array.isArray(entry.golden));
    assert.ok(Array.isArray(entry.smoke.keys) && entry.smoke.keys.length > 0, `${entry.name} has no smoke keys`);
    assert.ok(Object.hasOwn(entry.smoke, 'validate'));
    assert.ok(entry.smoke.validate === null || typeof entry.smoke.validate === 'function');
    assert.deepEqual(SCENES[entry.name], entry.smoke.keys);
  }
  for (const testCase of goldenCases) {
    const entry = sceneEntry(testCase.scene);
    assert.ok(entry, `golden case ${goldenCaseName(testCase)} has no scene entry`);
    assert.ok(Array.isArray(entry.smoke.keys) && entry.smoke.keys.length > 0, `${testCase.scene} has no smoke entry`);
    assert.ok(['light', 'dark'].includes(testCase.theme));
    assert.ok(Number.isInteger(testCase.width) && testCase.width > 0);
    assert.ok(Number.isInteger(testCase.height) && testCase.height > 0);
    if (testCase.script) {
      assert.ok(fs.existsSync(path.join(ADLO_ROOT, testCase.script)), `missing script ${testCase.script}`);
    }
  }
});

test('golden and smoke arg parsing support jobs, domain, list and only patterns', () => {
  const goldenOptions = parseGoldenArgs(['--only', 'shell,terminal-split', '--domain', 'terminal', '--jobs', '1', '--list']);
  assert.equal(goldenOptions.only, 'shell,terminal-split');
  assert.equal(goldenOptions.domain, 'terminal');
  assert.equal(goldenOptions.jobs, 1);
  assert.equal(goldenOptions.list, true);
  assert.throws(() => parseGoldenArgs(['--jobs', '0']), /positive integer/);
  assert.throws(() => parseGoldenArgs(['--jobs', '2.5']), /positive integer/);
  assert.throws(() => parseGoldenArgs(['--domain', 'nope']), /unknown domain/);
  assert.throws(() => parseGoldenArgs(['--only']), /requires/);
  assert.equal(parseGoldenArgs([]).jobs, defaultJobs());
  assert.equal(parseGoldenArgs(['--only', 'shell']).only, 'shell');

  const smokeOptions = parseSmokeArgs(['--only', 'files,leftbar', '--domain', 'files', '--jobs', '3', '--list']);
  assert.equal(smokeOptions.only, 'files,leftbar');
  assert.equal(smokeOptions.domain, 'files');
  assert.equal(smokeOptions.jobs, 3);
  assert.equal(smokeOptions.list, true);
  assert.throws(() => parseSmokeArgs(['--domain', 'nope']), /unknown domain/);
  assert.throws(() => parseSmokeArgs(['--jobs', '0']), /positive integer/);
});

test('only filtering keeps exact scene matches and accepts comma-separated substrings', () => {
  assert.deepEqual(parseOnlyPatterns(' a, b ,,c '), ['a', 'b', 'c']);
  assert.deepEqual(parseOnlyPatterns(null), []);
  assert.equal(matchesOnly([], ['anything']), true);
  assert.equal(matchesOnly(['shell'], ['shell', 'shell-light.png']), true);
  assert.equal(matchesOnly(['shell'], ['changes', 'changes-light.png']), false);

  const exactScene = selectGoldenCases(goldenCases, { only: 'shell' });
  assert.ok(exactScene.length > 0);
  assert.ok(exactScene.every((testCase) => testCase.scene === 'shell'));
  assert.deepEqual(
    selectGoldenCases(goldenCases, { only: 'shell-640x480' }).map(goldenCaseName),
    ['shell-640x480-light.png', 'shell-640x480-dark.png'],
  );
  assert.deepEqual(
    selectGoldenCases(goldenCases, { only: 'shell-overlay,changes-commit' }).map(goldenCaseName),
    [
      'shell-overlay-light.png',
      'shell-overlay-dark.png',
      'changes-commit-light.png',
    ],
  );

  const terminalCases = selectGoldenCases(goldenCases, { domain: 'terminal' });
  assert.ok(terminalCases.length > 0);
  assert.ok(terminalCases.every((testCase) => sceneEntry(testCase.scene).domain === 'terminal'));
  assert.equal(selectGoldenCases(goldenCases, { domain: 'terminal', only: 'settings' }).length, 0);

  assert.deepEqual(
    selectScenes(scenes, { domain: 'files' }).map((entry) => entry.name),
    ['files', 'files-search', 'files-preview', 'files-outline', 'files-markdown-preview', 'files-image-preview'],
  );
  assert.deepEqual(
    selectScenes(scenes, { only: 'settings-terminal-wsl' }).map((entry) => entry.name),
    ['settings-terminal-wsl', 'settings-terminal-wsl-empty'],
  );
  assert.throws(() => selectScenes(scenes, { domain: 'nope' }), /unknown domain/);
});

test('smoke validation keeps manifest keys and special hook ordering', () => {
  const errors = validateScene('base', { elements: [], accessibility: null });
  assert.equal(errors[0], 'missing element key base-root');
  assert.equal(errors.at(-1), 'base connection status is not Connected');
  assert.throws(() => validateScene('no-such-scene', { elements: [] }), /unknown scene/);
});

test('process helpers parse jobs and run pooled work in input order', async () => {
  assert.equal(parseJobs('1'), 1);
  assert.equal(parseJobs('4'), 4);
  assert.throws(() => parseJobs('0'), /positive integer/);
  assert.throws(() => parseJobs('abc'), /positive integer/);
  assert.ok(defaultJobs() >= 1 && defaultJobs() <= 4);

  let active = 0;
  let maxActive = 0;
  const results = await runPool([30, 10, 20, 5], async (delay, index) => {
    active += 1;
    maxActive = Math.max(maxActive, active);
    await new Promise((resolve) => setTimeout(resolve, delay));
    active -= 1;
    return index * 2;
  }, { concurrency: 2 });
  assert.deepEqual(results, [0, 2, 4, 6]);
  assert.ok(maxActive >= 1 && maxActive <= 2);

  const completion = [];
  const ordered = await runPool([25, 5, 15], async (delay, index) => {
    await new Promise((resolve) => setTimeout(resolve, delay));
    return index;
  }, { concurrency: 3, onResult(result, index) { completion.push([index, result]); } });
  assert.deepEqual(ordered, [0, 1, 2]);
  assert.equal(completion.length, 3);
});
