import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import {
  GATE_CACHE_VERSION,
  computeCodeDigest,
  isCacheHit,
  isTestIrrelevantPath,
  readGateCache,
  writeGateCache,
} from './check-changed-tests-cache.mjs';

function write(root, file, text) {
  const full = join(root, file);
  mkdirSync(join(full, '..'), { recursive: true });
  writeFileSync(full, text, 'utf8');
}

test('isTestIrrelevantPath classifies docs, markdown and prototypes only', () => {
  for (const file of [
    'docs/root-cause-to-close/2026-12/progress-x.md',
    '.agents/rules/commands.md',
    '.agents/skills/root-cause-to-close/SKILL.md',
    'CONTEXT.md',
    'adlo/AGENTS.md',
    'adlo/frontend/prototype/README.md',
    'adlo/frontend/prototype/seam-gap/index.html',
    'adlo/frontend/src/notes.md',
  ]) {
    assert.equal(isTestIrrelevantPath(file), true, file);
  }
  for (const file of [
    'adlo/frontend/src/app/App.tsx',
    'adlo/frontend/src/styles/a.css',
    'adlo/frontend/scripts/check-changed.mjs',
    'adlo/scripts/dev-port.mjs',
    'adlo/src-tauri/Cargo.toml',
    'adlo/package.json',
  ]) {
    assert.equal(isTestIrrelevantPath(file), false, file);
  }
});

test('computeCodeDigest hashes changed code and untracked files, ignoring docs-only deltas', () => {
  const root = mkdtempSync(join(tmpdir(), 'adl-gate-cache-'));
  try {
    write(root, 'adlo/frontend/src/a.ts', 'v1');
    write(root, 'adlo/scripts/new.mjs', 'untracked-code');
    write(root, 'docs/x.md', 'doc-1');
    write(root, 'adlo/frontend/prototype/demo/index.html', 'proto-1');
    write(root, 'adlo/frontend/src/renamed.ts', 'renamed');
    const statusEntries = new Map([
      ['adlo/frontend/src/a.ts', null],
      ['docs/x.md', null],
      ['adlo/frontend/src/renamed.ts', null],
      ['adlo/scripts/new.mjs', null],
      ['docs/extra.md', null],
      ['adlo/frontend/prototype/demo/index.html', null],
    ]);
    const first = computeCodeDigest({ repoRoot: root, statusEntries });
    assert.deepEqual(first.files, [
      'adlo/frontend/src/a.ts',
      'adlo/frontend/src/renamed.ts',
      'adlo/scripts/new.mjs',
    ]);

    // Docs / prototype-only changes must not invalidate the digest.
    write(root, 'docs/x.md', 'doc-2');
    write(root, 'adlo/frontend/prototype/demo/index.html', 'proto-2');
    const docsOnly = computeCodeDigest({ repoRoot: root, statusEntries });
    assert.equal(docsOnly.digest, first.digest);

    // A source change invalidates it.
    write(root, 'adlo/frontend/src/a.ts', 'v2');
    const changed = computeCodeDigest({ repoRoot: root, statusEntries });
    assert.notEqual(changed.digest, first.digest);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('computeCodeDigest captures deletions and missing files from precomputed status entries', () => {
  const root = mkdtempSync(join(tmpdir(), 'adl-gate-cache-del-'));
  try {
    const deleted = computeCodeDigest({
      repoRoot: root,
      statusEntries: new Map([['adlo/frontend/src/old.ts', '<deleted>']]),
    });
    assert.deepEqual(deleted.files, ['adlo/frontend/src/old.ts']);
    const missing = computeCodeDigest({
      repoRoot: root,
      statusEntries: new Map([['adlo/frontend/src/old.ts', null]]),
    });
    assert.deepEqual(missing.files, ['adlo/frontend/src/old.ts']);
    assert.notEqual(missing.digest, deleted.digest);
    write(root, 'adlo/frontend/src/old.ts', 'present');
    const modified = computeCodeDigest({
      repoRoot: root,
      statusEntries: new Map([['adlo/frontend/src/old.ts', null]]),
    });
    assert.notEqual(modified.digest, deleted.digest);
    assert.notEqual(modified.digest, missing.digest);
    assert.throws(
      () => computeCodeDigest({ repoRoot: root, statusEntries: {} }),
      /statusEntries Map/,
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('gate cache round-trips and rejects corrupt or stale-version files', () => {
  const root = mkdtempSync(join(tmpdir(), 'adl-gate-cache-file-'));
  try {
    const cachePath = join(root, 'nested', 'check-changed-tests.json');
    assert.equal(readGateCache(cachePath), null);
    writeGateCache(cachePath, {
      digest: 'abc123',
      base: 'abc123',
      recordedAt: '2026-12-19T16:00:00.000Z',
    });
    const loaded = readGateCache(cachePath);
    assert.equal(loaded.version, GATE_CACHE_VERSION);
    assert.equal(loaded.digest, 'abc123');
    assert.equal(isCacheHit(loaded, 'abc123'), true);
    assert.equal(isCacheHit(loaded, 'other'), false);
    assert.equal(isCacheHit(null, 'abc123'), false);
    assert.equal(JSON.parse(readFileSync(cachePath, 'utf8')).digest, 'abc123');

    writeFileSync(cachePath, '{"version":1,', 'utf8');
    assert.equal(readGateCache(cachePath), null);
    writeFileSync(cachePath, JSON.stringify({ version: 999, digest: 'abc123' }), 'utf8');
    assert.equal(readGateCache(cachePath), null);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
