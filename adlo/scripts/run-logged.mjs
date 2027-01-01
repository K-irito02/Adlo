#!/usr/bin/env node
// Run a long/noisy command, keep the full output in a log file, and print only
// the tail. Keeps agent context small while preserving the evidence on disk.
//
// Usage:
//   node scripts/run-logged.mjs [--name NAME] [--tail 40] [--timeout 600] [--log-file PATH] [--shell] -- <command> [args...]

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
export const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');

export function parseRunArgs(argv) {
  const options = { name: 'command', tail: 40, timeout: 600, logFile: null, shell: false, command: [] };
  let index = 0;
  for (; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--') {
      index += 1;
      break;
    }
    if (arg === '--name') options.name = argv[++index] ?? 'command';
    else if (arg === '--tail') options.tail = Number(argv[++index]);
    else if (arg === '--timeout') options.timeout = Number(argv[++index]);
    else if (arg === '--log-file') options.logFile = argv[++index] ?? null;
    else if (arg === '--shell') options.shell = true;
    else if (arg === '--help' || arg === '-h') options.help = true;
    else throw new Error(`unknown argument: ${arg}`);
  }
  options.command = argv.slice(index);
  if (!Number.isInteger(options.tail) || options.tail < 0) throw new Error('--tail requires a non-negative integer');
  if (!Number.isFinite(options.timeout) || options.timeout <= 0) throw new Error('--timeout requires a positive number');
  return options;
}

export function tailLines(text, count) {
  if (count <= 0) return '';
  const lines = String(text).replace(/\r\n/g, '\n').split('\n');
  if (lines.length > 0 && lines[lines.length - 1] === '') lines.pop();
  return lines.slice(-count).join('\n');
}

function safeName(value) {
  return String(value).replace(/[^a-zA-Z0-9._-]+/g, '-').replace(/^-+|-+$/g, '') || 'command';
}

export function runLogged(options) {
  if (options.command.length === 0) throw new Error('missing command after --');
  const logFile = options.logFile
    ? path.resolve(options.logFile)
    : path.join(ADLO_ROOT, 'target', 'logs', `${safeName(options.name)}.log`);
  fs.mkdirSync(path.dirname(logFile), { recursive: true });
  const started = Date.now();
  const result = spawnSync(options.command[0], options.command.slice(1), {
    cwd: ADLO_ROOT,
    encoding: 'utf8',
    maxBuffer: 128 * 1024 * 1024,
    timeout: options.timeout > 0 ? Math.round(options.timeout * 1000) : undefined,
    shell: options.shell,
  });
  const elapsed = ((Date.now() - started) / 1000).toFixed(1);
  const body = [
    `# command: ${options.command.join(' ')}`,
    `# status: ${result.status ?? 'null'} signal: ${result.signal ?? 'null'} elapsed: ${elapsed}s`,
    '=== stdout ===',
    result.stdout ?? '',
    '=== stderr ===',
    result.stderr ?? '',
    '',
  ].join('\n');
  fs.writeFileSync(logFile, body);
  const tail = tailLines(body, options.tail);
  if (tail) console.log(tail);
  console.log(`run-logged: full log ${logFile} (exit ${result.status ?? 'timeout'}, ${elapsed}s)`);
  return { status: result.status ?? 124, logFile, stdout: result.stdout ?? '', stderr: result.stderr ?? '' };
}

function main(argv = process.argv.slice(2)) {
  const options = parseRunArgs(argv);
  if (options.help) {
    console.log(
      'usage: node scripts/run-logged.mjs [--name NAME] [--tail 40] [--timeout 600] [--log-file PATH] [--shell] -- <command> [args...]',
    );
    return 0;
  }
  const result = runLogged(options);
  return result.status;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exit(main());
  } catch (error) {
    console.error(`run-logged: ${error instanceof Error ? error.message : String(error)}`);
    process.exit(2);
  }
}
