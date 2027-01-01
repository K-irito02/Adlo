#!/usr/bin/env node
// Remove completed temporary git worktrees (and their cargo target caches)
// so parallel agent worktrees never accumulate and fill the disk.
//
// Default is a dry run. Use --apply to remove candidates.
// A worktree is removable only when:
//   - its branch starts with adlo- and is an ancestor of `slot-1`
//   - its working tree is clean (unless --force is passed)
//   - it is not listed in --keep
//   - it is not the main slot-1 or slot-2 oracle worktree
//
// Usage:
//   node scripts/worktree-gc.mjs [--apply] [--force] [--keep name1,name2]

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';

const args = new Set(process.argv.slice(2));
const apply = args.has('--apply');
const force = args.has('--force');
const keepArg = process.argv.find((arg) => arg.startsWith('--keep='));
const keep = new Set((keepArg?.slice('--keep='.length) ?? '').split(',').filter(Boolean));

function git(cwd, ...gitArgs) {
  return execFileSync('git', gitArgs, { cwd, encoding: 'utf8' }).trim();
}

function dirBytes(dir) {
  if (!fs.existsSync(dir)) return 0;
  let total = 0;
  const stack = [dir];
  while (stack.length) {
    const current = stack.pop();
    let entries;
    try {
      entries = fs.readdirSync(current, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const full = path.join(current, entry.name);
      if (entry.isDirectory()) stack.push(full);
      else if (entry.isFile()) {
        try {
          total += fs.statSync(full).size;
        } catch {
          // ignore transient files
        }
      }
    }
  }
  return total;
}

function gb(bytes) {
  return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
}

const repoRoot = path.resolve(import.meta.dirname, '..', '..');
const worktreesRoot = path.dirname(repoRoot);
const listing = execFileSync('git', ['worktree', 'list', '--porcelain'], { cwd: repoRoot, encoding: 'utf8' });
const entries = [];
let current = null;
for (const line of listing.split(/\r?\n/)) {
  if (line.startsWith('worktree ')) {
    if (current) entries.push(current);
    current = { path: line.slice('worktree '.length).trim() };
  } else if (line.startsWith('branch ') && current) {
    current.branch = line.slice('branch '.length).trim().replace(/^refs\/heads\//, '');
  }
}
if (current) entries.push(current);

const slot1 = entries.find((entry) => entry.branch === 'slot-1');
if (!slot1) {
  console.error('worktree-gc: slot-1 worktree not found');
  process.exit(1);
}

let freed = 0;
const candidates = [];
for (const entry of entries) {
  if (entry.branch === 'slot-1' || entry.branch === 'slot-2' || entry.branch === 'main') continue;
  if (!entry.branch || !entry.branch.startsWith('adlo-')) continue;
  const normalizedPath = path.resolve(entry.path);
  const name = path.basename(normalizedPath);
  const parent = path.resolve(path.dirname(normalizedPath));
  if (
    !name.startsWith('slot-1-') ||
    parent.toLowerCase() !== path.resolve(worktreesRoot).toLowerCase()
  ) {
    continue;
  }
  if (keep.has(name) || keep.has(entry.branch)) continue;
  let merged = false;
  try {
    execFileSync('git', ['merge-base', '--is-ancestor', entry.branch, 'slot-1'], { cwd: repoRoot });
    merged = true;
  } catch {
    merged = false;
  }
  if (!merged) {
    console.log(`skip ${name} (${entry.branch}): not merged into slot-1`);
    continue;
  }
  let clean = true;
  try {
    clean = git(entry.path, 'status', '--porcelain').length === 0;
  } catch {
    clean = false;
  }
  if (!clean && !force) {
    console.log(`skip ${name} (${entry.branch}): working tree has uncommitted changes (use --force to drop)`);
    continue;
  }
  const targetDir = path.join(entry.path, 'adlo', 'target');
  const bytes = dirBytes(targetDir);
  candidates.push({ ...entry, name, bytes });
}

if (candidates.length === 0) {
  console.log('worktree-gc: nothing to remove');
} else {
  for (const item of candidates) {
    freed += item.bytes;
    console.log(`${apply ? 'remove' : 'would remove'} ${item.name} (${item.branch}) target=${gb(item.bytes)}`);
    if (!apply) continue;
    try {
      execFileSync('git', ['worktree', 'remove', '--force', item.path], { cwd: repoRoot, stdio: 'inherit' });
    } catch {
      fs.rmSync(item.path, { recursive: true, force: true });
    }
    try {
      execFileSync('git', ['branch', '-d', item.branch], { cwd: repoRoot, stdio: 'ignore' });
    } catch {
      // Branch may still be referenced by another worktree; worktree removal already succeeded.
    }
  }
  console.log(`worktree-gc: ${apply ? 'freed' : 'reclaimable'} ${gb(freed)}`);
  if (!apply) console.log('worktree-gc: dry run; rerun with --apply to remove candidates');
}
