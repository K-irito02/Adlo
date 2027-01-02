#!/usr/bin/env node
// Isolated dev-instance launcher for the Adlo Rune desktop.
//
// Starts one adlo-server and one adlo desktop as a pair, with per-instance
// state/data/logs under <adlo>/.adlo-instance/<instance>/ and an OS-assigned
// loopback port by default, so parallel worktrees/branches never collide.
//
// Usage:
//   node scripts/dev.mjs [start] [options] [-- <adlo app args...>]
//   node scripts/dev.mjs status [--instance NAME] [--json]
//   node scripts/dev.mjs stop [--instance NAME] [--all]
//   node scripts/dev.mjs --help

import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import process from 'node:process';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
export const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
export const INSTANCE_ROOT = path.join(ADLO_ROOT, '.adlo-instance');
export const DEFAULT_INSTANCE = 'default';
export const DEFAULT_STARTUP_TIMEOUT_MS = 30000;

const INSTANCE_NAME_PATTERN = /^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/;
const COMMANDS = new Set(['start', 'status', 'stop', 'help']);
const ISOLATION_ENV_KEYS = ['ADLO_SERVER_URL', 'ADLO_SERVER_PORT', 'ADLO_DATA_DIR', 'ADLO_LOG_DIR'];
const WINDOWS = process.platform === 'win32';

export function usage() {
  return `usage:
  node scripts/dev.mjs [start] [options] [-- <adlo app args...>]
  node scripts/dev.mjs status [--instance NAME] [--json]
  node scripts/dev.mjs stop [--instance NAME] [--all]
  node scripts/dev.mjs --help

Starts adlo-server and the adlo desktop together and stops the server when the
desktop exits or Ctrl+C is pressed.

Isolation:
  Default state lives in adlo/.adlo-instance/<instance>/ (gitignored):
    data/           isolated adlo-server data dir (preferences, workspaces, ...)
    logs/           adlo-server log dir
    instance.json   live instance marker (pids, URL, port)
  The script ignores inherited ADLO_SERVER_URL/PORT/DATA_DIR/LOG_DIR for the
  children and sets the desktop's ADLO_SERVER_URL to the server it started.
  By default the server binds port 0, so the OS assigns a free loopback port;
  multiple worktrees/branches can run at the same time without conflicts.
  Use --instance NAME for multiple isolated instances in the same worktree.

Start options:
  --instance NAME     isolated instance name (default: ${DEFAULT_INSTANCE})
  --port N            server port; 0 = OS-assigned free port (default: 0)
  --data-dir DIR      custom server data dir (default: managed instance data/)
  --log-dir DIR       custom server log dir (default: managed instance logs/)
  --theme MODE        light|dark|system (passed to the desktop as --theme)
  --lang LANG         zh-CN|en-US (sets ADLO_LANG for the desktop)
  --size WxH          initial window size, e.g. 1280x800 (passed to Rune)
  --scale N           UI scale factor above 0 (passed to Rune)
  --env KEY=VALUE     extra environment variable for both children (repeatable)
  --fresh             clear this managed instance's data/log dirs before start;
                      only valid with the default managed dirs
  --no-build          skip "cargo build -p adlo-rune -p adlo-server"
  --                  pass remaining arguments to the desktop (Rune flags such
                      as --scene, --tree, --snap, --script, --realtime, ...)

Status / stop options:
  --instance NAME     instance to inspect/stop (default: ${DEFAULT_INSTANCE})
  --json              status: print machine-readable JSON
  --all               stop: stop every instance recorded in this worktree

Common options:
  --help, -h          show this help and exit

Environment:
  ADLO_BIN            override the adlo desktop binary path
  ADLO_SERVER_BIN     override the adlo-server binary path
  CARGO               cargo executable (default: cargo)
  CARGO_TARGET_DIR    cargo target dir (default: <adlo>/target)

Examples:
  node scripts/dev.mjs
  node scripts/dev.mjs --theme dark --lang zh-CN
  node scripts/dev.mjs --instance r29 --fresh --port 0
  node scripts/dev.mjs --instance r29 --no-build -- --scene base --tree out.json
  node scripts/dev.mjs status --instance r29 --json
  node scripts/dev.mjs stop --instance r29
  node scripts/dev.mjs stop --all

pnpm shortcuts (from adlo):
  pnpm run dev -- --help
  pnpm run dev -- --theme dark
  pnpm run dev:status -- --instance r29 --json
  pnpm run dev:stop -- --all`;
}

export function validateInstanceName(value) {
  const text = String(value ?? '').trim();
  if (!INSTANCE_NAME_PATTERN.test(text)) {
    throw new Error('--instance requires a name matching [A-Za-z0-9][A-Za-z0-9._-]{0,63}');
  }
  return text;
}

export function parsePort(value) {
  const text = String(value ?? '').trim();
  if (!/^\d+$/.test(text)) throw new Error(`--port requires an integer 0..65535, got: ${value}`);
  const port = Number(text);
  if (!Number.isSafeInteger(port) || port < 0 || port > 65535) {
    throw new Error(`--port requires an integer 0..65535, got: ${value}`);
  }
  return port;
}

export function parseEnvEntry(value) {
  const text = String(value ?? '');
  const equals = text.indexOf('=');
  if (equals <= 0) throw new Error('--env requires KEY=VALUE');
  const key = text.slice(0, equals).trim();
  const envValue = text.slice(equals + 1);
  if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) {
    throw new Error(`--env has an invalid variable name: ${key}`);
  }
  return [key, envValue];
}

function parseSize(value) {
  const match = /^(\d+)[xX](\d+)$/.exec(String(value ?? '').trim());
  if (!match) throw new Error(`--size requires WxH, e.g. 1280x800, got: ${value}`);
  const width = Number(match[1]);
  const height = Number(match[2]);
  if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height) || width < 1 || height < 1) {
    throw new Error(`--size requires positive dimensions, got: ${value}`);
  }
  return `${width}x${height}`;
}

function parseScale(value) {
  const scale = Number(String(value ?? '').trim());
  if (!Number.isFinite(scale) || scale <= 0) {
    throw new Error(`--scale requires a number above 0, got: ${value}`);
  }
  return scale;
}

export function parseArgs(argv) {
  const options = {
    command: 'start',
    instance: DEFAULT_INSTANCE,
    port: 0,
    dataDir: null,
    logDir: null,
    theme: null,
    lang: null,
    size: null,
    scale: null,
    env: {},
    appArgs: [],
    noBuild: false,
    fresh: false,
    all: false,
    json: false,
    help: false,
  };
  const startOnlyFlags = [];
  let commandChosen = false;
  let index = 0;
  const takeValue = (flag, inline) => {
    if (inline !== undefined) return inline;
    if (index + 1 >= argv.length) throw new Error(`${flag} requires a value`);
    index += 1;
    return argv[index];
  };
  const forbidInline = (flag, inline) => {
    if (inline !== undefined) throw new Error(`${flag} does not take a value`);
  };

  for (; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === '--') {
      options.appArgs = argv.slice(index + 1);
      break;
    }
    if (!arg.startsWith('-')) {
      if (!commandChosen && COMMANDS.has(arg)) {
        options.command = arg;
        commandChosen = true;
        continue;
      }
      throw new Error(`unknown argument: ${arg}`);
    }
    if (arg === '-h') {
      options.help = true;
      continue;
    }
    const equals = arg.startsWith('--') ? arg.indexOf('=') : -1;
    const flag = equals > 2 ? arg.slice(0, equals) : arg;
    const inline = equals > 2 ? arg.slice(equals + 1) : undefined;
    switch (flag) {
      case '--help':
        forbidInline(flag, inline);
        options.help = true;
        break;
      case '--instance':
        options.instance = validateInstanceName(takeValue(flag, inline));
        break;
      case '--port':
        startOnlyFlags.push(flag);
        options.port = parsePort(takeValue(flag, inline));
        break;
      case '--data-dir': {
        startOnlyFlags.push(flag);
        const value = takeValue(flag, inline);
        if (!value.trim()) throw new Error('--data-dir requires a non-empty path');
        options.dataDir = value;
        break;
      }
      case '--log-dir': {
        startOnlyFlags.push(flag);
        const value = takeValue(flag, inline);
        if (!value.trim()) throw new Error('--log-dir requires a non-empty path');
        options.logDir = value;
        break;
      }
      case '--theme': {
        startOnlyFlags.push(flag);
        const value = String(takeValue(flag, inline)).trim().toLowerCase();
        if (!['light', 'dark', 'system'].includes(value)) {
          throw new Error('--theme must be light, dark or system');
        }
        options.theme = value;
        break;
      }
      case '--lang': {
        startOnlyFlags.push(flag);
        const value = String(takeValue(flag, inline)).trim().toLowerCase();
        const languages = { 'zh-cn': 'zh-CN', 'en-us': 'en-US' };
        if (!Object.hasOwn(languages, value)) throw new Error('--lang must be zh-CN or en-US');
        options.lang = languages[value];
        break;
      }
      case '--size':
        startOnlyFlags.push(flag);
        options.size = parseSize(takeValue(flag, inline));
        break;
      case '--scale':
        startOnlyFlags.push(flag);
        options.scale = parseScale(takeValue(flag, inline));
        break;
      case '--env': {
        startOnlyFlags.push(flag);
        const [key, value] = parseEnvEntry(takeValue(flag, inline));
        options.env[key] = value;
        break;
      }
      case '--no-build':
        startOnlyFlags.push(flag);
        forbidInline(flag, inline);
        options.noBuild = true;
        break;
      case '--fresh':
        startOnlyFlags.push(flag);
        forbidInline(flag, inline);
        options.fresh = true;
        break;
      case '--all':
        forbidInline(flag, inline);
        options.all = true;
        break;
      case '--json':
        forbidInline(flag, inline);
        options.json = true;
        break;
      default:
        throw new Error(`unknown argument: ${arg}`);
    }
  }

  if (options.command === 'help') options.help = true;
  if (options.help) return options;
  if (options.all && options.command !== 'stop') throw new Error('--all is only supported with stop');
  if (options.json && options.command !== 'status') throw new Error('--json is only supported with status');
  if (options.command !== 'start') {
    if (options.appArgs.length > 0) throw new Error('arguments after -- are only supported with start');
    if (startOnlyFlags.length > 0) {
      throw new Error(`${startOnlyFlags[0]} is only supported with start`);
    }
  }
  return options;
}

export function resolveInstancePaths(options = {}, { root = ADLO_ROOT, cwd = process.cwd() } = {}) {
  const instance = validateInstanceName(options.instance ?? DEFAULT_INSTANCE);
  const stateDir = path.join(root, '.adlo-instance', instance);
  const managedDataDir = path.join(stateDir, 'data');
  const managedLogDir = path.join(stateDir, 'logs');
  return {
    instance,
    root,
    stateDir,
    managedDataDir,
    managedLogDir,
    dataDir: options.dataDir ? path.resolve(cwd, options.dataDir) : managedDataDir,
    logDir: options.logDir ? path.resolve(cwd, options.logDir) : managedLogDir,
    markerPath: path.join(stateDir, 'instance.json'),
    serverOutLog: path.join(stateDir, 'server-console.log'),
    appOutLog: path.join(stateDir, 'app-console.log'),
  };
}

export function resolveBinaries({ root = ADLO_ROOT, env = process.env, platform = process.platform } = {}) {
  const executable = platform === 'win32' ? '.exe' : '';
  const targetDir = env.CARGO_TARGET_DIR
    ? path.resolve(root, env.CARGO_TARGET_DIR)
    : path.join(root, 'target');
  return {
    targetDir,
    server: env.ADLO_SERVER_BIN
      ? path.resolve(env.ADLO_SERVER_BIN)
      : path.join(targetDir, 'debug', `adlo-server${executable}`),
    app: env.ADLO_BIN
      ? path.resolve(env.ADLO_BIN)
      : path.join(targetDir, 'debug', `adlo${executable}`),
  };
}

export function buildServerArgs(options, paths) {
  return ['--port', String(options.port ?? 0), '--data-dir', paths.dataDir, '--log-dir', paths.logDir];
}

export function buildAppArgs(options) {
  const args = [];
  if (options.theme) args.push('--theme', options.theme);
  if (options.size) args.push('--size', options.size);
  if (options.scale !== null && options.scale !== undefined) args.push('--scale', String(options.scale));
  args.push(...(options.appArgs ?? []));
  return args;
}

export function buildServerEnv(options, parentEnv = process.env) {
  const env = { ...parentEnv };
  for (const key of ISOLATION_ENV_KEYS) delete env[key];
  Object.assign(env, options.env ?? {});
  return env;
}

export function buildAppEnv(options, serverUrl, parentEnv = process.env) {
  const env = buildServerEnv(options, parentEnv);
  delete env.ADLO_SERVER_PORT;
  env.ADLO_SERVER_URL = serverUrl;
  if (options.theme) env.ADLO_THEME = options.theme;
  if (options.lang) env.ADLO_LANG = options.lang;
  return env;
}

export function readMarker(markerPath) {
  try {
    const raw = fs.readFileSync(markerPath, 'utf8');
    const marker = JSON.parse(raw);
    if (!marker || typeof marker !== 'object') {
      return { status: 'corrupt', marker: null, error: 'marker is not an object' };
    }
    return { status: 'ok', marker };
  } catch (error) {
    if (error?.code === 'ENOENT') return { status: 'missing', marker: null };
    return { status: 'corrupt', marker: null, error: error instanceof Error ? error.message : String(error) };
  }
}

export function writeMarker(markerPath, marker) {
  fs.mkdirSync(path.dirname(markerPath), { recursive: true });
  const temp = `${markerPath}.${process.pid}.${Date.now()}.tmp`;
  try {
    fs.writeFileSync(temp, `${JSON.stringify(marker, null, 2)}\n`, 'utf8');
    fs.renameSync(temp, markerPath);
  } finally {
    try {
      fs.rmSync(temp, { force: true });
    } catch {
      // rename already removed the temp file
    }
  }
}

function claimMarker(markerPath, marker) {
  fs.mkdirSync(path.dirname(markerPath), { recursive: true });
  try {
    const fd = fs.openSync(markerPath, 'wx');
    try {
      fs.writeSync(fd, `${JSON.stringify(marker, null, 2)}\n`);
    } finally {
      fs.closeSync(fd);
    }
    return true;
  } catch (error) {
    if (error?.code === 'EEXIST') return false;
    throw error;
  }
}

export function removeMarkerIfOwned(markerPath, marker) {
  const current = readMarker(markerPath);
  if (
    current.status === 'ok' &&
    current.marker.launcherPid === marker.launcherPid &&
    current.marker.startedAt === marker.startedAt
  ) {
    fs.rmSync(markerPath, { force: true });
  }
}

export function isProcessAlive(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error?.code === 'EPERM';
  }
}

export function markerProcessState(marker, alive = isProcessAlive) {
  const roles = [
    ['launcher', Number(marker?.launcherPid)],
    ['server', Number(marker?.serverPid)],
    ['app', Number(marker?.appPid)],
  ];
  const aliveRoles = [];
  for (const [role, pid] of roles) {
    if (Number.isInteger(pid) && pid > 0 && alive(pid)) aliveRoles.push(role);
  }
  return { alive: aliveRoles, running: aliveRoles.length > 0 };
}

function inspectInstance(options, paths) {
  const read = readMarker(paths.markerPath);
  if (read.status !== 'ok') return { status: read.status, marker: null, alive: [], running: false, error: read.error ?? null };
  const state = markerProcessState(read.marker);
  return {
    status: state.running ? 'running' : 'stale',
    marker: read.marker,
    alive: state.alive,
    running: state.running,
    error: null,
  };
}

function delay(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitUntil(predicate, timeoutMs, intervalMs = 50) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (predicate()) return true;
    await delay(intervalMs);
  }
  return Boolean(predicate());
}

async function stopProcessTree(pid, { timeoutMs = 2500 } = {}) {
  if (!Number.isInteger(pid) || pid <= 0 || !isProcessAlive(pid)) return false;
  if (process.platform === 'win32') {
    spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true });
    await waitUntil(() => !isProcessAlive(pid), timeoutMs);
    return true;
  }
  try {
    process.kill(pid, 'SIGINT');
  } catch {
    // already gone
  }
  if (await waitUntil(() => !isProcessAlive(pid), timeoutMs)) return true;
  try {
    process.kill(pid, 'SIGKILL');
  } catch {
    // already gone
  }
  await waitUntil(() => !isProcessAlive(pid), 500);
  return true;
}

function forwardOutput(stream, label, logPath) {
  let pending = '';
  const writeLog = (chunk) => {
    try {
      fs.appendFileSync(logPath, chunk);
    } catch {
      // console forwarding is best-effort; the server also has its own log dir
    }
  };
  const writeLine = (line) => {
    process.stdout.write(`[${label}] ${line}\n`);
  };
  const flush = () => {
    if (!pending) return;
    writeLine(pending.replace(/\r$/, ''));
    pending = '';
  };
  if (!stream) return { close() {} };
  stream.setEncoding('utf8');
  stream.on('data', (chunk) => {
    writeLog(chunk);
    pending += chunk;
    let newline = pending.indexOf('\n');
    while (newline !== -1) {
      writeLine(pending.slice(0, newline).replace(/\r$/, ''));
      pending = pending.slice(newline + 1);
      newline = pending.indexOf('\n');
    }
  });
  stream.on('end', flush);
  stream.on('error', () => {});
  return { close: flush };
}

function probeHealth(url) {
  return new Promise((resolve) => {
    let settled = false;
    const finish = (ok) => {
      if (settled) return;
      settled = true;
      resolve(ok);
    };
    const request = http.get(url, { timeout: 1000 }, (response) => {
      response.resume();
      finish(response.statusCode === 200);
    });
    request.on('timeout', () => {
      request.destroy();
      finish(false);
    });
    request.on('error', () => finish(false));
  });
}

async function waitForServerReady({ child, dataDir, timeoutMs, getError = () => null }) {
  let exitInfo = null;
  const onExit = (code, signal) => {
    exitInfo = { code, signal };
  };
  child.once('exit', onExit);
  try {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
      const spawnError = getError();
      if (spawnError) throw new Error(`failed to start adlo-server: ${spawnError.message}`);
      if (exitInfo) {
        throw new Error(
          `adlo-server exited before it was ready (code ${exitInfo.code ?? 'null'}${exitInfo.signal ? `, signal ${exitInfo.signal}` : ''})`,
        );
      }
      try {
        const parsed = JSON.parse(fs.readFileSync(path.join(dataDir, 'server.json'), 'utf8'));
        const port = Number(parsed.port);
        if (Number(parsed.pid) === child.pid && typeof parsed.url === 'string' && Number.isInteger(port) && port >= 0) {
          if (await probeHealth(`${parsed.url}/api/v1/health`)) {
            return { url: parsed.url, port };
          }
        }
      } catch {
        // server.json is not written yet (or still being replaced)
      }
      await delay(50);
    }
    const spawnError = getError();
    if (spawnError) throw new Error(`failed to start adlo-server: ${spawnError.message}`);
    throw new Error(`timed out after ${timeoutMs}ms waiting for adlo-server to become ready`);
  } finally {
    child.off('exit', onExit);
  }
}

function waitForExit(child) {
  return new Promise((resolve) => {
    let settled = false;
    const finish = (result) => {
      if (settled) return;
      settled = true;
      resolve(result);
    };
    child.once('exit', (code, signal) => finish({ code: code ?? null, signal: signal ?? null, error: null }));
    child.once('error', (error) => finish({ code: null, signal: null, error }));
  });
}

function waitForOutcome(app, server) {
  const handlers = [];
  const signals = process.platform === 'win32' ? ['SIGINT', 'SIGBREAK'] : ['SIGINT', 'SIGTERM', 'SIGHUP'];
  const signalPromise = new Promise((resolve) => {
    for (const signal of signals) {
      const handler = () => resolve({ source: 'signal', signal });
      try {
        process.once(signal, handler);
        handlers.push([signal, handler]);
      } catch {
        // signal name unsupported on this platform
      }
    }
  });
  const appExit = waitForExit(app).then((result) =>
    result.error ? { source: 'error', error: result.error } : { source: 'app', code: result.code, signal: result.signal },
  );
  const serverExit = waitForExit(server).then((result) =>
    result.error
      ? { source: 'error', error: result.error }
      : { source: 'server', code: result.code, signal: result.signal },
  );
  return Promise.race([appExit, serverExit, signalPromise]).finally(() => {
    for (const [signal, handler] of handlers) process.off(signal, handler);
  });
}

function runBuild() {
  const cargo = process.env.CARGO || 'cargo';
  console.log('dev: cargo build -p adlo-rune -p adlo-server');
  const result = spawnSync(cargo, ['build', '-p', 'adlo-rune', '-p', 'adlo-server'], {
    cwd: ADLO_ROOT,
    stdio: 'inherit',
    shell: false,
    env: process.env,
  });
  if (result.error) throw new Error(`failed to run cargo: ${result.error.message}`);
  if (result.status !== 0) throw new Error(`cargo build failed (exit ${result.status ?? 'unknown'})`);
}

function assertBinary(file, label, buildHint) {
  if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
    throw new Error(`${label} binary not found: ${file}${buildHint ? ` (${buildHint})` : ''}`);
  }
}

function activeMarkerError(paths, markerState) {
  const alive = markerState.alive.length > 0 ? markerState.alive.join(', ') : 'launcher';
  return (
    `instance "${paths.instance}" is already running (${alive}; ` +
    `pid launcher=${markerState.marker?.launcherPid ?? '-'} server=${markerState.marker?.serverPid ?? '-'} ` +
    `app=${markerState.marker?.appPid ?? '-'}; ` +
    `url=${markerState.marker?.serverUrl ?? '-'}). ` +
    `Use "node scripts/dev.mjs status --instance ${paths.instance}", ` +
    `"node scripts/dev.mjs stop --instance ${paths.instance}", ` +
    `or choose another --instance.`
  );
}

function printStartSummary(paths, marker, binaries) {
  console.log(`dev: instance "${paths.instance}" running`);
  console.log(`  server: ${marker.serverUrl} (pid ${marker.serverPid})`);
  console.log(`  app:    pid ${marker.appPid} (${path.basename(binaries.app)})`);
  console.log(`  data:   ${paths.dataDir}`);
  console.log(`  logs:   ${paths.logDir}`);
  console.log(`  stop:   Ctrl+C, or: node scripts/dev.mjs stop --instance ${paths.instance}`);
}

async function runStart(options) {
  const paths = resolveInstancePaths(options);
  if (
    options.fresh &&
    (paths.dataDir !== paths.managedDataDir || paths.logDir !== paths.managedLogDir)
  ) {
    throw new Error('--fresh only clears managed instance dirs; omit --data-dir/--log-dir or clear them yourself');
  }

  fs.mkdirSync(paths.stateDir, { recursive: true });
  const existing = readMarker(paths.markerPath);
  if (existing.status === 'ok') {
    const state = markerProcessState(existing.marker);
    if (state.running) throw new Error(activeMarkerError(paths, { ...state, marker: existing.marker }));
  }
  if (existing.status !== 'missing') fs.rmSync(paths.markerPath, { force: true });

  const startedAt = new Date().toISOString();
  const marker = {
    version: 1,
    instance: paths.instance,
    adloRoot: ADLO_ROOT,
    worktree: path.dirname(ADLO_ROOT),
    launcherPid: process.pid,
    serverPid: null,
    appPid: null,
    port: null,
    serverUrl: null,
    dataDir: paths.dataDir,
    logDir: paths.logDir,
    startedAt,
    status: 'starting',
  };
  if (!claimMarker(paths.markerPath, marker)) {
    const current = readMarker(paths.markerPath);
    throw new Error(
      `instance "${paths.instance}" is already starting or running; see "node scripts/dev.mjs status --instance ${paths.instance}"`,
    );
  }

  let server = null;
  let app = null;
  const forwarders = [];
  try {
    if (options.fresh) {
      for (const dir of [paths.managedDataDir, paths.managedLogDir]) {
        fs.rmSync(dir, { recursive: true, force: true });
      }
      for (const file of [paths.serverOutLog, paths.appOutLog]) fs.rmSync(file, { force: true });
    }
    fs.mkdirSync(paths.dataDir, { recursive: true });
    fs.mkdirSync(paths.logDir, { recursive: true });

    if (!options.noBuild) runBuild(options);
    const binaries = resolveBinaries();
    const buildHint = options.noBuild
      ? 'run without --no-build or build with cargo build -p adlo-rune -p adlo-server'
      : 'rebuild with cargo build -p adlo-rune -p adlo-server';
    assertBinary(binaries.server, 'adlo-server', buildHint);
    assertBinary(binaries.app, 'adlo', buildHint);

    fs.rmSync(path.join(paths.dataDir, 'server.json'), { force: true });
    fs.writeFileSync(paths.serverOutLog, '');
    console.log(`dev: starting adlo-server on ${options.port === 0 ? 'an OS-assigned free port' : `port ${options.port}`} ...`);
    let serverSpawnError = null;
    server = spawn(binaries.server, buildServerArgs(options, paths), {
      cwd: ADLO_ROOT,
      env: buildServerEnv(options),
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsHide: true,
    });
    server.on('error', (error) => {
      serverSpawnError = error;
    });
    forwarders.push(forwardOutput(server.stdout, 'server', paths.serverOutLog));
    forwarders.push(forwardOutput(server.stderr, 'server', paths.serverOutLog));
    const ready = await waitForServerReady({
      child: server,
      dataDir: paths.dataDir,
      timeoutMs: DEFAULT_STARTUP_TIMEOUT_MS,
      getError: () => serverSpawnError,
    });
    marker.serverPid = server.pid;
    marker.port = ready.port;
    marker.serverUrl = ready.url;
    marker.status = 'running';
    writeMarker(paths.markerPath, marker);

    console.log(`dev: starting adlo desktop against ${ready.url} ...`);
    fs.writeFileSync(paths.appOutLog, '');
    app = spawn(binaries.app, buildAppArgs(options), {
      cwd: ADLO_ROOT,
      env: buildAppEnv(options, ready.url),
      stdio: ['ignore', 'pipe', 'pipe'],
      windowsHide: true,
    });
    forwarders.push(forwardOutput(app.stdout, 'app', paths.appOutLog));
    forwarders.push(forwardOutput(app.stderr, 'app', paths.appOutLog));
    marker.appPid = app.pid;
    writeMarker(paths.markerPath, marker);
    printStartSummary(paths, marker, binaries);

    const outcome = await waitForOutcome(app, server);
    if (outcome.source === 'signal') {
      console.log(`dev: received ${outcome.signal}; stopping instance "${paths.instance}" ...`);
      await stopProcessTree(app.pid);
      await stopProcessTree(server.pid);
      return 0;
    }
    if (outcome.source === 'server') {
      console.error(
        `dev: adlo-server exited unexpectedly (code ${outcome.code ?? 'null'}${outcome.signal ? `, signal ${outcome.signal}` : ''})`,
      );
      await stopProcessTree(app.pid);
      return outcome.code && outcome.code !== 0 ? outcome.code : 1;
    }
    if (outcome.source === 'error') {
      throw outcome.error;
    }
    await stopProcessTree(server.pid);
    if (outcome.code && outcome.code !== 0) {
      console.error(`dev: adlo desktop exited with code ${outcome.code}`);
      return outcome.code;
    }
    console.log(`dev: adlo desktop exited; stopped instance "${paths.instance}"`);
    return 0;
  } catch (error) {
    if (app) await stopProcessTree(app.pid);
    if (server) await stopProcessTree(server.pid);
    throw error;
  } finally {
    for (const forwarder of forwarders) forwarder.close();
    removeMarkerIfOwned(paths.markerPath, marker);
  }
}

function runStatus(options) {
  const paths = resolveInstancePaths(options);
  const info = inspectInstance(options, paths);
  const marker = info.marker;
  const record = {
    instance: paths.instance,
    running: info.running,
    status: info.status,
    serverUrl: info.running ? marker?.serverUrl ?? null : null,
    port: marker?.port ?? null,
    launcherPid: marker?.launcherPid ?? null,
    serverPid: marker?.serverPid ?? null,
    appPid: marker?.appPid ?? null,
    alive: info.alive,
    worktree: marker?.worktree ?? path.dirname(ADLO_ROOT),
    dataDir: paths.dataDir,
    logDir: paths.logDir,
    startedAt: marker?.startedAt ?? null,
    error: info.error,
  };
  if (options.json) {
    console.log(JSON.stringify(record, null, 2));
    return info.running ? 0 : 1;
  }
  if (info.running) {
    console.log(`dev: instance "${paths.instance}" is running`);
    console.log(`  server: ${record.serverUrl} (pid ${record.serverPid ?? '-'})`);
    console.log(`  app:    pid ${record.appPid ?? '-'}`);
    console.log(`  alive:  ${info.alive.join(', ')}`);
    console.log(`  since:  ${record.startedAt ?? '-'}`);
    console.log(`  data:   ${record.dataDir}`);
    console.log(`  logs:   ${record.logDir}`);
    return 0;
  }
  if (info.status === 'stale') {
    console.log(`dev: instance "${paths.instance}" has a stale marker (no live processes); run start to replace it or stop to clear it`);
  } else if (info.status === 'corrupt') {
    console.log(`dev: instance "${paths.instance}" marker is corrupt: ${info.error}; run stop to clear it`);
  } else {
    console.log(`dev: instance "${paths.instance}" is not running`);
  }
  console.log(`  data: ${record.dataDir}`);
  console.log(`  logs: ${record.logDir}`);
  return 1;
}

function listInstances() {
  let entries;
  try {
    entries = fs.readdirSync(INSTANCE_ROOT, { withFileTypes: true });
  } catch (error) {
    if (error?.code === 'ENOENT') return [];
    throw error;
  }
  return entries
    .filter((entry) => entry.isDirectory() && INSTANCE_NAME_PATTERN.test(entry.name))
    .map((entry) => entry.name)
    .filter((name) => fs.existsSync(path.join(INSTANCE_ROOT, name, 'instance.json')))
    .sort();
}

async function stopInstance(name) {
  const paths = resolveInstancePaths({ instance: name });
  const info = inspectInstance({ instance: name }, paths);
  const marker = info.marker;
  if (!marker) {
    if (info.status === 'corrupt') {
      fs.rmSync(paths.markerPath, { force: true });
      console.log(`dev: cleared corrupt instance marker "${name}"`);
      return { name, stopped: false, clearedStale: true };
    }
    console.log(`dev: instance "${name}" is not running`);
    return { name, stopped: false, clearedStale: false };
  }
  const stoppedPids = [];
  const seen = new Set();
  for (const pid of [marker.appPid, marker.serverPid]) {
    const number = Number(pid);
    if (!Number.isInteger(number) || number <= 0 || number === process.pid || seen.has(number)) continue;
    seen.add(number);
    if (await stopProcessTree(number)) stoppedPids.push(number);
  }
  const launcherPid = Number(marker.launcherPid);
  if (Number.isInteger(launcherPid) && launcherPid > 0 && launcherPid !== process.pid && isProcessAlive(launcherPid)) {
    const cleaned = await waitUntil(() => !fs.existsSync(paths.markerPath), 1500);
    if (!cleaned && isProcessAlive(launcherPid) && marker.startedAt === readMarker(paths.markerPath).marker?.startedAt) {
      await stopProcessTree(launcherPid);
    }
  }
  removeMarkerIfOwned(paths.markerPath, marker);
  if (info.status === 'stale' || stoppedPids.length === 0) {
    console.log(`dev: cleared stale instance "${name}" (pids were already gone)`);
    return { name, stopped: false, clearedStale: true };
  }
  console.log(`dev: stopped instance "${name}" (pids ${stoppedPids.join(', ')})`);
  return { name, stopped: true, clearedStale: false };
}

async function runStop(options) {
  if (options.all) {
    const names = listInstances();
    if (names.length === 0) {
      console.log('dev: no recorded instances in this worktree');
      return 0;
    }
    let stopped = 0;
    for (const name of names) {
      const result = await stopInstance(name);
      if (result.stopped || result.clearedStale) stopped += 1;
    }
    console.log(`dev: processed ${stopped} instance(s)`);
    return 0;
  }
  await stopInstance(options.instance);
  return 0;
}

export async function main(argv = process.argv.slice(2)) {
  let options;
  try {
    options = parseArgs(argv);
  } catch (error) {
    console.error(`dev: ${error instanceof Error ? error.message : String(error)}`);
    console.error('dev: run "node scripts/dev.mjs --help" for usage');
    return 2;
  }
  if (options.help) {
    console.log(usage());
    return 0;
  }
  try {
    if (options.command === 'start') return await runStart(options);
    if (options.command === 'status') return runStatus(options);
    if (options.command === 'stop') return await runStop(options);
    return 2;
  } catch (error) {
    console.error(`dev: ${error instanceof Error ? error.message : String(error)}`);
    return 1;
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main()
    .then((code) => {
      process.exitCode = code;
    })
    .catch((error) => {
      console.error(`dev: ${error instanceof Error ? error.message : String(error)}`);
      process.exitCode = 1;
    });
}
