#!/usr/bin/env node
// Enforce the module-layout rule for new production Rust files:
//   adlo/docs/architecture/module-layout.md — non-test files <= 800 lines.
//
// Existing oversized files are frozen in file-size-baseline.json so they can be
// split over time without allowing new debt or further growth.
//
// Usage:
//   node scripts/check-file-size.mjs [--list] [--max 800] [--root <adlo>]

import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
export const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
export const DEFAULT_MAX_LINES = 800;
export const BASELINE_FILE = path.join(SCRIPT_DIR, 'file-size-baseline.json');

export function countLines(text) {
  if (!text) return 0;
  const normalized = text.replace(/\r\n/g, '\n');
  const lines = normalized.split('\n');
  if (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  return lines.length;
}

export function sourceFiles(root) {
  const roots = [
    path.join(root, 'rune-app', 'src'),
    path.join(root, 'browser-engine', 'src'),
  ];
  const cratesDir = path.join(root, 'crates');
  if (fs.existsSync(cratesDir)) {
    for (const entry of fs.readdirSync(cratesDir, { withFileTypes: true })) {
      if (entry.isDirectory()) roots.push(path.join(cratesDir, entry.name, 'src'));
    }
  }
  const files = [];
  const stack = roots.filter((dir) => fs.existsSync(dir));
  while (stack.length > 0) {
    const current = stack.pop();
    for (const entry of fs.readdirSync(current, { withFileTypes: true })) {
      const full = path.join(current, entry.name);
      if (entry.isDirectory()) {
        if (entry.name === 'tests' || entry.name === 'test_support' || entry.name === 'target') continue;
        stack.push(full);
      } else if (entry.isFile() && entry.name.endsWith('.rs')) {
        if (entry.name === 'test_support.rs' || entry.name === 'tests.rs') continue;
        files.push(full);
      }
    }
  }
  return files.sort();
}

export function evaluateFileSize(root, maxLines = DEFAULT_MAX_LINES, baseline = {}) {
  const violations = [];
  const oversized = [];
  for (const file of sourceFiles(root)) {
    const relative = path.relative(root, file).replaceAll('\\', '/');
    const lines = countLines(fs.readFileSync(file, 'utf8'));
    const allowed = Number.isInteger(baseline[relative]) ? baseline[relative] : maxLines;
    if (lines > maxLines) oversized.push({ file: relative, lines, allowed: baseline[relative] ?? null });
    if (lines > allowed) {
      violations.push({
        file: relative,
        lines,
        allowed,
        reason: Object.hasOwn(baseline, relative) ? 'baseline growth' : 'over 800 lines',
      });
    }
  }
  return { oversized, violations };
}

export function loadBaseline(file = BASELINE_FILE) {
  if (!fs.existsSync(file)) return {};
  const parsed = JSON.parse(fs.readFileSync(file, 'utf8'));
  return parsed && typeof parsed === 'object' && !Array.isArray(parsed) ? parsed : {};
}

function main(argv = process.argv.slice(2)) {
  const list = argv.includes('--list');
  const maxIndex = argv.indexOf('--max');
  const maxLines = maxIndex >= 0 ? Number(argv[maxIndex + 1]) : DEFAULT_MAX_LINES;
  const rootIndex = argv.indexOf('--root');
  const root = rootIndex >= 0 ? path.resolve(argv[rootIndex + 1]) : ADLO_ROOT;
  if (!Number.isInteger(maxLines) || maxLines <= 0) {
    console.error('check-file-size: --max requires a positive integer');
    return 2;
  }
  const result = evaluateFileSize(root, maxLines, loadBaseline());
  if (list) {
    for (const entry of result.oversized) {
      console.log(`${entry.lines}\t${entry.file}${entry.allowed === null ? '' : `\t(baseline ${entry.allowed})`}`);
    }
    console.log(`check-file-size: ${result.oversized.length} file(s) over ${maxLines} lines`);
  }
  if (result.violations.length > 0) {
    for (const item of result.violations) {
      console.error(`check-file-size: ${item.file} has ${item.lines} lines (allowed ${item.allowed}; ${item.reason})`);
    }
    console.error('check-file-size: split production Rust files to <= 800 lines or keep existing files within their frozen baseline');
    return 1;
  }
  if (!list) console.log(`check-file-size: OK (<= ${maxLines} lines for new files; existing oversized files frozen in baseline)`);
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exit(main());
}
