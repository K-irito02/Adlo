#!/usr/bin/env node
// Real harness live evidence: system DSH open/restart/port-conflict and
// OpenCode terminal env injection (isolated DB, host shim PATH, user DB wins).
// Requires real `dsh` in PATH for the DSH part; uses a real server + PTY for
// OpenCode env checks. Writes docs/parity/evidence/r6-harness-real-api.json.

import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const SERVER_BIN = process.env.ADLO_SERVER_BIN || path.join(ADLO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'adlo-server.exe' : 'adlo-server');
const OUT = process.argv.includes('--out') ? path.resolve(process.argv[process.argv.indexOf('--out') + 1]) : path.join(ADLO_ROOT, 'docs', 'parity', 'evidence', 'r6-harness-real-api.json');
const TIMEOUT_MS = 20000;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function tempDir(tag) {
  return fs.mkdtempSync(path.join(os.tmpdir(), `adlo-harness-real-${tag}-`));
}

function redactUrl(value) {
  if (!value) return value;
  return String(value).replace(/([?&]token=)[^&]+/g, '$1<redacted>');
}

async function startServer(dataDir, env = {}) {
  const child = spawn(SERVER_BIN, ['--port', '0', '--data-dir', dataDir], {
    cwd: ADLO_ROOT,
    env: { ...process.env, ...env },
    stdio: ['ignore', 'pipe', 'pipe'],
    windowsHide: true,
  });
  let output = '';
  child.stdout.on('data', (chunk) => { output += chunk; });
  child.stderr.on('data', (chunk) => { output += chunk; });
  const deadline = Date.now() + TIMEOUT_MS;
  let base = null;
  while (Date.now() < deadline) {
    const match = /http:\/\/127\.0\.0\.1:\d+/.exec(output);
    if (match) { base = match[0]; break; }
    await sleep(50);
  }
  if (!base) {
    child.kill();
    throw new Error(`adlo-server did not start: ${output.slice(0, 400)}`);
  }
  return {
    child,
    base,
    async stop() {
      if (!child.killed) child.kill();
      await sleep(400);
    },
  };
}

async function requestJson(url, options = {}) {
  const response = await fetch(url, { ...options, signal: AbortSignal.timeout(TIMEOUT_MS) });
  const text = await response.text();
  let body = null;
  try { body = text ? JSON.parse(text) : null; } catch { body = text; }
  return { status: response.status, body };
}

async function dshLive(evidence) {
  const root = tempDir('dsh');
  const dataDir = path.join(root, 'data');
  const occupant = http.createServer((_req, res) => {
    res.writeHead(200, { 'content-type': 'text/plain' });
    res.end('occupied');
  });
  await new Promise((resolve, reject) => {
    occupant.once('error', reject);
    occupant.listen(3080, '127.0.0.1', resolve);
  });
  const server = await startServer(dataDir);
  try {
    const blocked = await requestJson(`${server.base}/api/v1/dsh/open`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: '{}',
    });
    await new Promise((resolve) => { occupant.close(() => resolve()); occupant.closeAllConnections?.(); });
    evidence.dsh.conflict = {
      status: blocked.status,
      openStatus: blocked.body?.status,
      port: blocked.body?.occupant?.port,
      occupantPid: blocked.body?.occupant?.processes?.[0]?.pid,
      occupantName: blocked.body?.occupant?.processes?.[0]?.name,
      isDsh: blocked.body?.occupant?.processes?.[0]?.isDsh,
    };
    const opened = await requestJson(`${server.base}/api/v1/dsh/open`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: '{}',
    });
    const running = await requestJson(`${server.base}/api/v1/dsh/running`);
    evidence.dsh.open = {
      status: opened.status,
      openStatus: opened.body?.status,
      url: redactUrl(opened.body?.url),
      hasToken: /[?&]token=[A-Za-z0-9_-]{16,}/.test(String(opened.body?.url || '')),
      running: running.body?.running ? {
        url: redactUrl(running.body.running.url),
        port: running.body.running.port,
        managed: running.body.running.managed,
        version: running.body.running.version,
        source: running.body.running.source,
      } : null,
    };
    const restarted = await requestJson(`${server.base}/api/v1/dsh/restart`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: '{}',
    });
    const runningAfter = await requestJson(`${server.base}/api/v1/dsh/running`);
    evidence.dsh.restart = {
      status: restarted.status,
      restarted: restarted.body?.restarted,
      url: redactUrl(restarted.body?.url),
      hasToken: /[?&]token=[A-Za-z0-9_-]{16,}/.test(String(restarted.body?.url || '')),
      runningUrlMatches: runningAfter.body?.running?.url === restarted.body?.url,
      version: runningAfter.body?.running?.version,
      source: runningAfter.body?.running?.source,
    };
    evidence.dsh.checks = {
      conflictDetected: blocked.status === 200 && blocked.body?.status === 'port_occupied' && blocked.body?.occupant?.port === 3080,
      openedWithToken: opened.status === 200 && opened.body?.status === 'opened' && /[?&]token=[A-Za-z0-9_-]{16,}/.test(String(opened.body?.url || '')),
      runningManaged: running.body?.running?.managed === true && Boolean(running.body?.running?.version),
      restartedWithNewToken: restarted.status === 200 && restarted.body?.restarted === true && /[?&]token=[A-Za-z0-9_-]{16,}/.test(String(restarted.body?.url || '')),
    };
  } finally {
    await server.stop();
    await new Promise((resolve) => occupant.close(() => resolve()));
    await sleep(800);
  }
}

function writeOpenCodeConfig(dataDir) {
  const dir = path.join(dataDir, 'config');
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'download-sources.json'), JSON.stringify({
    version: 1,
    opencode_version_source: 'host',
    opencode_isolated_session_db: true,
  }, null, 2));
  const installed = path.join(dataDir, 'harnesses', 'opencode', 'versions', 'installed', '2.2.5', 'bin');
  fs.mkdirSync(installed, { recursive: true });
  const target = path.join(installed, process.platform === 'win32' ? 'opencode.exe' : 'opencode');
  fs.writeFileSync(target, 'stub');
  fs.writeFileSync(path.join(dataDir, 'harnesses', 'opencode', 'versions', 'selected.txt'), '2.2.5\n');
  return { installed, target };
}

function flattenStrings(value, out) {
  if (typeof value === 'string') out.push(value);
  else if (Array.isArray(value)) for (const item of value) flattenStrings(item, out);
  else if (value && typeof value === 'object') for (const item of Object.values(value)) flattenStrings(item, out);
  return out;
}

async function openTerminalAndRead(base, marker) {
  const cwd = tempDir('cwd');
  const outFile = path.join(tempDir('out'), 'result.txt').replace(/\\/g, '/');
  const created = await requestJson(`${base}/api/v1/pty/create`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ shell: 'powershell', cwd, cols: 160, rows: 30 }),
  });
  const sessionId = created.body?.sessionId;
  if (!sessionId) throw new Error(`pty create failed: ${created.status} ${JSON.stringify(created.body)}`);
  await sleep(1800);
  const cmd = `$o = @(("DB=" + $env:OPENCODE_DB), ("OPENCODE=" + [string]((Get-Command opencode -ErrorAction SilentlyContinue).Source)), ("PATH0=" + $env:PATH.Split(';')[0])); Set-Content -Encoding ASCII -LiteralPath '${outFile}' -Value $o\r`;
  await requestJson(`${base}/api/v1/pty/input`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ sessionId, data: cmd }),
  });
  let foundDb = null;
  let foundOpencode = null;
  let foundPath0 = null;
  const deadline = Date.now() + 12000;
  while (Date.now() < deadline) {
    await sleep(400);
    if (!fs.existsSync(outFile)) continue;
    const lines = fs.readFileSync(outFile, 'utf8').split(/\r?\n/);
    for (const line of lines) {
      if (line.startsWith('DB=')) foundDb = line.slice(3).trim();
      if (line.startsWith('OPENCODE=')) foundOpencode = line.slice(9).trim();
      if (line.startsWith('PATH0=')) foundPath0 = line.slice(6).trim();
    }
    if (foundDb !== null && foundOpencode !== null && foundPath0 !== null) break;
  }
  await requestJson(`${base}/api/v1/pty/kill`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ sessionId }),
  });
  return { sessionId, cwd, foundDb, foundOpencode, foundPath0, marker };
}

async function opencodeLive(evidence) {
  const rootA = tempDir('oc-isolated');
  const dataA = path.join(rootA, 'data');
  const { installed, target } = writeOpenCodeConfig(dataA);
  const envA = { ...process.env };
  delete envA.OPENCODE_DB;
  const serverA = await startServer(dataA, envA);
  try {
    const out = await openTerminalAndRead(serverA.base, 'isolated');
    const expectedDb = path.join(dataA, 'harnesses', 'opencode', 'managed', 'v2', 'opencode.db');
    const shim = path.join(dataA, 'harnesses', 'opencode', 'managed', 'shim', process.platform === 'win32' ? 'opencode.cmd' : 'opencode');
    evidence.opencode.isolated = {
      db: out.foundDb ? path.normalize(out.foundDb) : null,
      expectedDb: path.normalize(expectedDb),
      dbInjected: Boolean(out.foundDb) && path.normalize(out.foundDb) === path.normalize(expectedDb),
      opencodeSource: out.foundOpencode,
      path0: out.foundPath0,
      shimPath: shim,
      shimUsed: Boolean(out.foundOpencode) && path.normalize(out.foundOpencode) === path.normalize(shim),
      shimExists: fs.existsSync(shim),
      installedTarget: target,
      installedDir: installed,
    };
  } finally {
    await serverA.stop();
  }

  const rootB = tempDir('oc-user-db');
  const dataB = path.join(rootB, 'data');
  writeOpenCodeConfig(dataB);
  const serverB = await startServer(dataB, { ...process.env, OPENCODE_DB: 'D:/user/opencode.db' });
  try {
    const out = await openTerminalAndRead(serverB.base, 'user');
    evidence.opencode.userOverride = {
      db: out.foundDb,
      userValueWins: out.foundDb === 'D:/user/opencode.db',
      opencodeSource: out.foundOpencode,
    };
  } finally {
    await serverB.stop();
  }
  evidence.opencode.checks = {
    isolatedDbInjected: evidence.opencode.isolated.dbInjected,
    hostShimPreparedAndUsed: evidence.opencode.isolated.shimExists && evidence.opencode.isolated.shimUsed,
    userOpencodeDbWins: evidence.opencode.userOverride.userValueWins,
  };
}

const evidence = {
  generatedAt: new Date().toISOString(),
  platform: process.platform,
  dsh: {},
  opencode: {},
};
await dshLive(evidence);
await opencodeLive(evidence);
evidence.ok = [...Object.values(evidence.dsh.checks || {}), ...Object.values(evidence.opencode.checks || {})].every(Boolean);
fs.mkdirSync(path.dirname(OUT), { recursive: true });
fs.writeFileSync(OUT, JSON.stringify(evidence, null, 2) + '\n');
console.log(JSON.stringify(evidence, null, 2));
if (!evidence.ok) process.exit(1);
