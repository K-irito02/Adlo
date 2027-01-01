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
//   node scripts/worktree-gc.mjs [--apply] [--force] [--keep name1,name2] [--max-workers 2]

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

export const DEFAULT_MAX_WORKERS = 2;

export function parseArgs(argv) {
  const options = { apply: false, force: false, keep: new Set(), maxWorkers: DEFAULT_MAX_WORKERS, help: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--apply') options.apply = true;
    else if (arg === '--force') options.force = true;
    else if (arg === '--help' || arg === '-h') options.help = true;
    else if (arg.startsWith('--keep=')) {
      for (const value of arg.slice('--keep='.length).split(',')) if (value.trim()) options.keep.add(value.trim());
    } else if (arg === '--keep') {
      for (const value of (argv[i + 1] ?? '').split(',')) if (value.trim()) options.keep.add(value.trim());
      i += 1;
    } else if (arg.startsWith('--max-workers=')) options.maxWorkers = Number(arg.slice('--max-workers='.length));
    else if (arg === '--max-workers') {
      options.maxWorkers = Number(argv[i + 1]);
      i += 1;
    } else throw new Error(`unknown argument: ${arg}`);
  }
  if (!Number.isInteger(options.maxWorkers) || options.maxWorkers < 1) {
    throw new Error('--max-workers requires a positive integer');
  }
  return options;
}

export function parseWorktreePorcelain(text) {
  const entries = [];
  let current = null;
  for (const line of String(text).split(/\r?\n/)) {
    if (line.startsWith('worktree ')) {
      if (current) entries.push(current);
      current = { path: line.slice('worktree '.length).trim() };
    } else if (line.startsWith('branch ') && current) {
      current.branch = line.slice('branch '.length).trim().replace(/^refs\/heads\//, '');
    }
  }
  if (current) entries.push(current);
  return entries;
}

export function isManagedWorkerPath(entryPath, workersRoot) {
  const normalizedPath = path.resolve(entryPath);
  const parent = path.resolve(path.dirname(normalizedPath));
  return (
    path.basename(normalizedPath).startsWith('slot-1-') &&
    parent.toLowerCase() === path.resolve(workersRoot).toLowerCase()
  );
}

export function workerEntries(entries, workersRoot) {
  return entries.filter((entry) => isManagedWorkerPath(entry.path, workersRoot));
}

export function budgetWarning(activeWorkers, maxWorkers = DEFAULT_MAX_WORKERS) {
  if (activeWorkers <= maxWorkers) return null;
  return `worktree-gc: ${activeWorkers} active slot-1 worker worktrees (recommended <= ${maxWorkers}); reuse existing workers and clean merged ones with --apply`;
}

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

function main(argv = process.argv.slice(2)) {
  const options = parseArgs(argv);
  if (options.help) {
    console.log(`usage: node scripts/worktree-gc.mjs [--apply] [--force] [--keep name1,name2] [--max-workers 2]`);
    return 0;
  }
  const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
  const worktreesRoot = path.dirname(repoRoot);
  const listing = execFileSync('git', ['worktree', 'list', '--porcelain'], { cwd: repoRoot, encoding: 'utf8' });
  const entries = parseWorktreePorcelain(listing);
  const slot1 = entries.find((entry) => entry.branch === 'slot-1');
  if (!slot1) {
    console.error('worktree-gc: slot-1 worktree not found');
    return 1;
  }
  const workers = workerEntries(entries, worktreesRoot);
  const warning = budgetWarning(workers.length, options.maxWorkers);
  if (warning) console.error(warning);

  let freed = 0;
  const candidates = [];
  for (const entry of workers) {
    if (entry.branch === 'slot-1' || entry.branch === 'slot-2' || entry.branch === 'main') continue;
    if (!entry.branch || !entry.branch.startsWith('adlo-')) continue;
    const normalizedPath = path.resolve(entry.path);
    const name = path.basename(normalizedPath);
    if (options.keep.has(name) || options.keep.has(entry.branch)) continue;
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
    if (!clean && !options.force) {
      console.log(`skip ${name} (${entry.branch}): working tree has uncommitted changes (use --force to drop)`);
      continue;
    }
    const bytes = dirBytes(path.join(entry.path, 'adlo', 'target'));
    candidates.push({ ...entry, name, bytes });
  }

  if (candidates.length === 0) {
    console.log('worktree-gc: nothing to remove');
  } else {
    for (const item of candidates) {
      freed += item.bytes;
      console.log(`${options.apply ? 'remove' : 'would remove'} ${item.name} (${item.branch}) target=${gb(item.bytes)}`);
      if (!options.apply) continue;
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
    console.log(`worktree-gc: ${options.apply ? 'freed' : 'reclaimable'} ${gb(freed)}`);
    if (!options.apply) console.log('worktree-gc: dry run; rerun with --apply to remove candidates');
  }
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exit(main());
  } catch (error) {
    console.error(`worktree-gc: ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
