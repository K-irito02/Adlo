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

function fakeGit(outputs) {
  const calls = [];
  const git = (args, options = {}) => {
    calls.push({ args, options });
    if (args[0] === 'diff') {
      return args.includes('-z') ? outputs.status : '';
    }
    if (args[0] === 'ls-files') {
      return args.includes('-z') ? outputs.untracked : '';
    }
    throw new Error(`unexpected git args: ${args.join(' ')}`);
  };
  return { git, calls };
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
    const { git } = fakeGit({
      status:
        'M\0adlo/frontend/src/a.ts\0A\0docs/x.md\0R100\0adlo/old.ts\0adlo/frontend/src/renamed.ts\0',
      untracked: 'adlo/scripts/new.mjs\0docs/extra.md\0adlo/frontend/prototype/demo/index.html\0',
    });
    write(root, 'adlo/frontend/src/renamed.ts', 'renamed');
    const first = computeCodeDigest({ git, repoRoot: root, base: 'origin/main' });
    assert.deepEqual(first.files, [
      'adlo/frontend/src/a.ts',
      'adlo/frontend/src/renamed.ts',
      'adlo/scripts/new.mjs',
    ]);

    // Docs / prototype-only changes must not invalidate the digest.
    write(root, 'docs/x.md', 'doc-2');
    write(root, 'adlo/frontend/prototype/demo/index.html', 'proto-2');
    const docsOnly = computeCodeDigest({ git, repoRoot: root, base: 'origin/main' });
    assert.equal(docsOnly.digest, first.digest);

    // A source change invalidates it.
    write(root, 'adlo/frontend/src/a.ts', 'v2');
    const changed = computeCodeDigest({ git, repoRoot: root, base: 'origin/main' });
    assert.notEqual(changed.digest, first.digest);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test('computeCodeDigest captures deletions and requests untrimmed -z output', () => {
  const root = mkdtempSync(join(tmpdir(), 'adl-gate-cache-del-'));
  try {
    const outputs = { status: 'D\0adlo/frontend/src/old.ts\0', untracked: '' };
    const { git, calls } = fakeGit(outputs);
    const deleted = computeCodeDigest({ git, repoRoot: root, base: 'HEAD' });
    assert.deepEqual(deleted.files, ['adlo/frontend/src/old.ts']);
    assert.ok(calls.every((call) => call.options.trim === false));
    outputs.status = 'M\0adlo/frontend/src/old.ts\0';
    write(root, 'adlo/frontend/src/old.ts', 'present');
    const modified = computeCodeDigest({ git, repoRoot: root, base: 'HEAD' });
    assert.notEqual(modified.digest, deleted.digest);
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
