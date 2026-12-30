import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { decodePng, diffImages, encodePng } from './lib/png.mjs';
import { main as visualParity, parseArgs, parseSize } from './visual-parity.mjs';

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
