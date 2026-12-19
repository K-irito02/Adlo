/**
 * Cache for the "docs-only delta after a passing full gate" fast path.
 *
 * `check:changed` normally re-runs the affected vitest suite and Rust tests as
 * long as the diff vs `base` contains code changes. P5 docs sync only touches
 * `docs/**`, Markdown, and prototypes, so after a full gate already passed for
 * the same non-doc code state those tests would repeat for the exact same code.
 *
 * The cache stores a digest of every changed non-doc file's current content
 * (tracked diff vs base + untracked files). Static/style/docs checks still run;
 * only vitest and Rust tests are skipped when the digest matches the last
 * passing full run. Any code/config change invalidates the digest.
 */
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { isDocsPath } from './changed-gate-plan.mjs';

export const GATE_CACHE_VERSION = 1;

/** Paths that cannot change test behaviour: docs/governance, any Markdown, prototypes. */
export function isTestIrrelevantPath(file) {
  const normalized = String(file).replace(/\\/g, '/');
  return (
    isDocsPath(normalized) ||
    /\.md$/i.test(normalized) ||
    normalized.startsWith('adlo/frontend/prototype/')
  );
}

function readFileDigest(repoRoot, file) {
  try {
    return createHash('sha256')
      .update(readFileSync(join(repoRoot, file)))
      .digest('hex');
  } catch {
    return '<missing>';
  }
}

function parseNameStatus(raw) {
  const entries = new Map();
  const tokens = String(raw ?? '').split('\0');
  for (let index = 0; index < tokens.length; ) {
    const status = tokens[index];
    index += 1;
    if (!status) {
      continue;
    }
    if (status.startsWith('R') || status.startsWith('C')) {
      index += 1; // old path
      const newPath = tokens[index];
      index += 1;
      if (newPath) {
        entries.set(newPath.replace(/\\/g, '/'), null);
      }
      continue;
    }
    const file = tokens[index];
    index += 1;
    if (!file) {
      continue;
    }
    entries.set(file.replace(/\\/g, '/'), status.startsWith('D') ? '<deleted>' : null);
  }
  return entries;
}

/**
 * Digest the non-doc part of the current working tree vs `base`.
 * `git(args, options)` is the `createGit(repoRoot)` runner (injectable for tests).
 */
export function computeCodeDigest({ git, repoRoot, base }) {
  const entries = parseNameStatus(git(['diff', '--name-status', '-z', base], { trim: false }));
  const untracked = git(['ls-files', '--others', '--exclude-standard', '-z'], { trim: false });
  for (const raw of String(untracked ?? '').split('\0')) {
    if (raw) {
      entries.set(raw.replace(/\\/g, '/'), null);
    }
  }
  const relevant = [...entries.entries()]
    .filter(([file]) => !isTestIrrelevantPath(file))
    .sort(([left], [right]) => left.localeCompare(right));

  const digest = createHash('sha256');
  for (const [file, marker] of relevant) {
    digest.update(file);
    digest.update('\0');
    digest.update(marker ?? readFileDigest(repoRoot, file));
    digest.update('\n');
  }
  return { digest: digest.digest('hex'), files: relevant.map(([file]) => file) };
}

/** Read the gate cache; corrupt/old-version files are treated as a miss. */
export function readGateCache(cachePath) {
  try {
    const parsed = JSON.parse(readFileSync(cachePath, 'utf8'));
    if (
      !parsed ||
      typeof parsed !== 'object' ||
      parsed.version !== GATE_CACHE_VERSION ||
      typeof parsed.digest !== 'string'
    ) {
      return null;
    }
    return parsed;
  } catch {
    return null;
  }
}

/** Atomically persist the last passing full-gate code digest. */
export function writeGateCache(cachePath, payload) {
  const data = { version: GATE_CACHE_VERSION, ...payload };
  mkdirSync(dirname(cachePath), { recursive: true });
  const temp = `${cachePath}.${process.pid}.${Date.now()}.tmp`;
  try {
    writeFileSync(temp, `${JSON.stringify(data, null, 2)}\n`, 'utf8');
    renameSync(temp, cachePath);
  } finally {
    try {
      rmSync(temp, { force: true });
    } catch {
      // rename already moved the temp file
    }
  }
  return data;
}

export function isCacheHit(cache, digest) {
  return Boolean(
    cache &&
    cache.version === GATE_CACHE_VERSION &&
    typeof cache.digest === 'string' &&
    cache.digest === digest,
  );
}
