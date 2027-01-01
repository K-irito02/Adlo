// Small async process and concurrency helpers shared by the verification scripts.

import os from 'node:os';
import { spawn } from 'node:child_process';

export function defaultJobs() {
  const available = typeof os.availableParallelism === 'function'
    ? os.availableParallelism()
    : (os.cpus()?.length || 1);
  return Math.max(1, Math.min(4, available || 1));
}

export function parseJobs(value) {
  const text = String(value ?? '').trim();
  if (!/^\d+$/.test(text)) throw new Error('--jobs must be a positive integer');
  const jobs = Number(text);
  if (!Number.isSafeInteger(jobs) || jobs < 1) throw new Error('--jobs must be a positive integer');
  return jobs;
}

// Async replacement for spawnSync so pooled scene runs can overlap while
// preserving the { status, stdout, stderr } shape the scripts already use.
export function runCommand(command, args, { timeout = 0 } = {}) {
  return new Promise((resolve) => {
    let settled = false;
    let stdout = '';
    let stderr = '';
    let timer = null;
    const finish = (result) => {
      if (settled) return;
      settled = true;
      if (timer) clearTimeout(timer);
      resolve(result);
    };
    let child;
    try {
      child = spawn(command, args, { shell: false, stdio: ['ignore', 'pipe', 'pipe'] });
    } catch (error) {
      finish({ status: null, signal: null, stdout, stderr: error.message, error });
      return;
    }
    child.stdout.setEncoding('utf8');
    child.stderr.setEncoding('utf8');
    child.stdout.on('data', (chunk) => { stdout += chunk; });
    child.stderr.on('data', (chunk) => { stderr += chunk; });
    child.on('error', (error) => {
      finish({ status: null, signal: null, stdout, stderr: stderr || error.message, error });
    });
    child.on('close', (code, signal) => {
      finish({ status: code, signal, stdout, stderr });
    });
    if (timeout > 0) {
      timer = setTimeout(() => {
        try {
          child.kill('SIGKILL');
        } catch {
          // Child already exited.
        }
        finish({ status: null, signal: 'SIGKILL', stdout, stderr, timedOut: true });
      }, timeout);
    }
  });
}

// Run worker(item, index) with bounded concurrency. Collected results are
// returned in input order; onResult fires as each task settles so callers can
// buffer and print deterministically.
export async function runPool(items, worker, { concurrency = defaultJobs(), onResult = null } = {}) {
  const list = Array.from(items);
  const results = new Array(list.length);
  const limit = Math.max(1, Math.min(Number.isFinite(concurrency) ? Math.floor(concurrency) : 1, list.length || 1));
  let next = 0;
  async function lane() {
    while (true) {
      const index = next;
      next += 1;
      if (index >= list.length) return;
      const result = await worker(list[index], index);
      results[index] = result;
      if (onResult) onResult(result, index);
    }
  }
  const settled = await Promise.allSettled(Array.from({ length: Math.min(limit, list.length) }, () => lane()));
  const rejected = settled.find((entry) => entry.status === 'rejected');
  if (rejected) throw rejected.reason;
  return results;
}
