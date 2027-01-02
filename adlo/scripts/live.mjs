#!/usr/bin/env node
// Live evidence runner: starts an isolated adlo-server on an ephemeral port,
// opens a seeded workspace, drives adlo.exe headlessly against it with
// --realtime, then saves the png/tree/log plus server state snapshots and
// evaluates declarative assertions.
//
// Legacy Rune script mode:
//   node scripts/live.mjs --script scripts/r4b-live-terminal-theme-cursor.json \
//     --prefix r4b-terminal-theme-cursor --theme dark [--theme light] \
//     [--out docs/parity/evidence] [--keep] [--timeout N] [--no-build]
//
// Declarative spec mode (`scripts/live/*.json`):
//   node scripts/live.mjs --list
//   node scripts/live.mjs --spec terminal-theme-cursor[,navigator-hover] \
//     [--only prefix] [--jobs N] [--out DIR] [--keep] [--timeout N] [--no-build]
//
// Spec fields:
//   name, prefix, scene (default "shell"; null/"none" omits --scene),
//   size (default "1280x800"), scale (default 1),
//   variants [{theme, suffix}] or themes ["dark","light"],
//   workspace: { files: { "rel/path": "content" } } (aliases: workspaceFiles,
//     seedFiles, files),
//   events: Rune script event array,
//   artifacts: ["png","tree","ui-state","sessions","workspaces","current","log"],
//   assertions: {
//     tree: { has, absent, rects, label/labels },
//     sessions: { count, running, shell },
//     uiState: { pathEquals: { "a.b.0": value | { $regex/$startsWith/... } } },
//     marks: ["name"] | { required: ["name"] },
//     artifacts: [...]
//   }
//
// Evidence files are written as
//   <prefix><suffix>.{png,tree.json,ui-state.json,sessions.json,workspaces.json,
//                     current.json,log}
// where dark => suffix "-live" and light => suffix "-light-live".

import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import crypto from 'node:crypto';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

import {
  ARTIFACTS,
  artifactFilenames,
  evaluateAssertions,
  evaluateArtifacts,
  extractEvents,
  normalizeSuffix,
  parseMarks,
  suffixForTheme,
  validateSpec,
} from './lib/evidence.mjs';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
export const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const LIVE_SPEC_DIR = path.join(SCRIPT_DIR, 'live');
const DEFAULT_OUT = path.join(ADLO_ROOT, 'docs', 'parity', 'evidence');
const DEFAULT_SIZE = '1280x800';
const DEFAULT_SCALE = 1;
const DEFAULT_TIMEOUT_SECONDS = 120;
const SERVER_READY_CAP_MS = 20000;
const FETCH_TIMEOUT_MS = 10000;

function usage() {
  return [
    'Usage:',
    '  node scripts/live.mjs --script <script.json> --prefix <prefix> [--theme dark] [--theme light]',
    '                        [--suffix -custom] [--out DIR] [--keep] [--timeout N] [--no-build]',
    '  node scripts/live.mjs --spec <name[,name]> [--only <prefix[,prefix]>] [--jobs N]',
    '                        [--out DIR] [--keep] [--timeout N] [--no-build]',
    '  node scripts/live.mjs --only <prefix[,prefix]> [--out DIR] [--keep] [--timeout N] [--no-build]',
    '  node scripts/live.mjs --list',
    '',
    'Options:',
    '  --script FILE       legacy Rune script JSON (array or {events:[...]})',
    '  --prefix NAME       evidence filename prefix for legacy script mode',
    '  --theme THEME       dark (suffix -live) or light (suffix -light-live); repeatable',
    '  --suffix SUFFIX     override suffix in legacy mode (single theme only)',
    '  --spec NAME[,NAME]  declarative spec name(s) from scripts/live/*.json',
    '  --only PREFIX       filter specs by name/prefix (exact or prefix match)',
    '  --out DIR           evidence output directory (default adlo/docs/parity/evidence)',
    '  --jobs N            concurrent variant runs (default 1)',
    '  --timeout N         per-variant adlo timeout in seconds (default 120)',
    '  --no-build          skip cargo build -p adlo-rune -p adlo-server --offline',
    '  --keep              keep isolated target/live-<name>-<random> run directories',
    '  --list              list declarative specs and exit',
    '  --help, -h          show this help',
  ].join('\n');
}

export function parseArgs(argv) {
  const options = {
    script: null,
    prefix: null,
    themes: [],
    suffix: null,
    specs: [],
    only: [],
    out: null,
    keep: false,
    timeout: DEFAULT_TIMEOUT_SECONDS,
    noBuild: false,
    jobs: 1,
    size: null,
    scale: null,
    list: false,
    help: false,
  };
  const nextValue = (index, arg) => {
    if (index + 1 >= argv.length) throw new Error(`${arg} requires a value`);
    return argv[index + 1];
  };
  const splitList = (value) => value.split(',').map((part) => part.trim()).filter(Boolean);
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--script') {
      options.script = nextValue(i, arg);
      i += 1;
    } else if (arg === '--prefix') {
      options.prefix = nextValue(i, arg);
      i += 1;
    } else if (arg === '--theme') {
      options.themes.push(...splitList(nextValue(i, arg)));
      i += 1;
    } else if (arg === '--suffix') {
      options.suffix = nextValue(i, arg);
      i += 1;
    } else if (arg === '--spec') {
      options.specs.push(...splitList(nextValue(i, arg)));
      i += 1;
    } else if (arg === '--only') {
      options.only.push(...splitList(nextValue(i, arg)));
      i += 1;
    } else if (arg === '--out') {
      options.out = nextValue(i, arg);
      i += 1;
    } else if (arg === '--keep') {
      options.keep = true;
    } else if (arg === '--timeout') {
      const value = Number(nextValue(i, arg));
      if (!Number.isFinite(value) || value <= 0) throw new Error('--timeout must be a positive number of seconds');
      options.timeout = value;
      i += 1;
    } else if (arg === '--no-build') {
      options.noBuild = true;
    } else if (arg === '--jobs') {
      const value = Number(nextValue(i, arg));
      if (!Number.isInteger(value) || value < 1) throw new Error('--jobs must be a positive integer');
      options.jobs = value;
      i += 1;
    } else if (arg === '--size') {
      options.size = nextValue(i, arg);
      i += 1;
    } else if (arg === '--scale') {
      options.scale = nextValue(i, arg);
      i += 1;
    } else if (arg === '--list') {
      options.list = true;
    } else if (arg === '--help' || arg === '-h') {
      options.help = true;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return options;
}

function resolveBinaries() {
  const exe = process.platform === 'win32' ? '.exe' : '';
  return {
    adloBin: process.env.ADLO_BIN
      ? path.resolve(process.env.ADLO_BIN)
      : path.join(ADLO_ROOT, 'target', 'debug', `adlo${exe}`),
    serverBin: process.env.ADLO_SERVER_BIN
      ? path.resolve(process.env.ADLO_SERVER_BIN)
      : path.join(ADLO_ROOT, 'target', 'debug', `adlo-server${exe}`),
  };
}

function runBuild() {
  console.log('live: cargo build -p adlo-rune -p adlo-server --offline');
  const cargo = process.env.CARGO || 'cargo';
  const result = spawnSync(cargo, ['build', '-p', 'adlo-rune', '-p', 'adlo-server', '--offline'], {
    cwd: ADLO_ROOT,
    stdio: 'inherit',
    windowsHide: true,
  });
  if (result.error) {
    console.error(`live: failed to run cargo: ${result.error.message}`);
    return 1;
  }
  return result.status ?? 1;
}

function assertBinaries(binaries) {
  for (const [kind, file] of [
    ['adlo', binaries.adloBin],
    ['adlo-server', binaries.serverBin],
  ]) {
    if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
      throw new Error(`${kind} binary not found: ${file} (build with cargo or drop --no-build)`);
    }
  }
}

function delay(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function killTree(pid) {
  if (!pid) return;
  if (process.platform === 'win32') {
    try {
      spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], {
        stdio: 'ignore',
        windowsHide: true,
        timeout: 10000,
      });
    } catch {
      // process may already be gone
    }
    try {
      process.kill(pid, 'SIGKILL');
    } catch {
      // already gone
    }
    return;
  }
  try {
    process.kill(-pid, 'SIGKILL');
  } catch {
    // not a process group leader
  }
  try {
    process.kill(pid, 'SIGKILL');
  } catch {
    // already gone
  }
}

function stopChild(child, timeoutMs = 5000) {
  return new Promise((resolve) => {
    if (!child || !child.pid) {
      resolve();
      return;
    }
    if (child.exitCode !== null || child.signalCode !== null) {
      resolve();
      return;
    }
    let settled = false;
    let timer = null;
    const finish = () => {
      if (settled) return;
      settled = true;
      if (timer) clearTimeout(timer);
      resolve();
    };
    child.once('close', finish);
    timer = setTimeout(() => {
      try {
        child.kill('SIGKILL');
      } catch {
        // already gone
      }
      finish();
    }, timeoutMs);
    killTree(child.pid);
  });
}

function waitForChild(child, timeoutMs) {
  return new Promise((resolve) => {
    let settled = false;
    let timedOut = false;
    let fallbackTimer = null;
    const finish = (info) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      if (fallbackTimer) clearTimeout(fallbackTimer);
      resolve(info);
    };
    const timer = setTimeout(() => {
      timedOut = true;
      killTree(child.pid);
      fallbackTimer = setTimeout(() => {
        try {
          child.kill('SIGKILL');
        } catch {
          // already gone
        }
        finish({ code: child.exitCode, signal: child.signalCode, timedOut: true });
      }, 5000);
    }, timeoutMs);
    child.once('error', (error) => finish({ error, code: null, signal: null, timedOut }));
    child.once('close', (code, signal) => finish({ code, signal, timedOut }));
  });
}

function cleanEnv(base) {
  const env = { ...base };
  for (const key of [
    'ADLO_DATA_DIR',
    'ADLO_LOG_DIR',
    'ADLO_LOG_LEVEL',
    'ADLO_SERVER_PORT',
    'ADLO_SERVER_URL',
  ]) {
    delete env[key];
  }
  return env;
}

function sanitizeName(value) {
  return String(value || 'run').replace(/[^A-Za-z0-9._-]+/g, '-').slice(0, 60) || 'run';
}

function loadSpecs(specDir = LIVE_SPEC_DIR) {
  if (!fs.existsSync(specDir)) return [];
  const files = fs
    .readdirSync(specDir)
    .filter((entry) => entry.toLowerCase().endsWith('.json'))
    .sort();
  const specs = [];
  const names = new Set();
  for (const file of files) {
    const full = path.join(specDir, file);
    let raw;
    try {
      raw = JSON.parse(fs.readFileSync(full, 'utf8'));
    } catch (error) {
      throw new Error(`${file}: invalid JSON: ${error.message}`);
    }
    let spec;
    try {
      spec = validateSpec(raw, path.basename(file, '.json'));
    } catch (error) {
      throw new Error(`${file}: ${error.message}`);
    }
    if (names.has(spec.name)) throw new Error(`${file}: duplicate spec name ${JSON.stringify(spec.name)}`);
    names.add(spec.name);
    specs.push({ ...spec, file, source: full });
  }
  return specs;
}

function selectSpecs(all, wantedNames, onlyTokens) {
  let selected = all;
  if (wantedNames.length) {
    const byName = new Map(all.map((spec) => [spec.name, spec]));
    selected = [];
    for (const name of wantedNames) {
      const spec = byName.get(name);
      if (!spec) {
        const available = all.map((entry) => entry.name).join(', ') || 'none';
        throw new Error(`unknown spec ${JSON.stringify(name)} (available: ${available})`);
      }
      if (!selected.includes(spec)) selected.push(spec);
    }
  }
  if (onlyTokens.length) {
    selected = selected.filter((spec) =>
      onlyTokens.some(
        (token) => spec.name === token || spec.prefix === token || spec.name.startsWith(token) || spec.prefix.startsWith(token),
      ),
    );
  }
  if (!selected.length) {
    throw new Error(`no specs matched${onlyTokens.length ? ` --only ${onlyTokens.join(',')}` : ''}`);
  }
  return selected;
}

function resolveScriptPath(value) {
  const candidates = [];
  if (path.isAbsolute(value)) candidates.push(value);
  else {
    candidates.push(path.resolve(process.cwd(), value));
    candidates.push(path.resolve(ADLO_ROOT, value));
  }
  for (const candidate of candidates) {
    if (fs.existsSync(candidate) && fs.statSync(candidate).isFile()) return candidate;
  }
  throw new Error(`script not found: ${value}`);
}

function buildLegacyTasks(options) {
  if (!options.prefix) throw new Error('--script requires --prefix');
  if (!options.script) throw new Error('--script is required in legacy mode');
  const scriptPath = resolveScriptPath(options.script);
  let raw;
  try {
    raw = JSON.parse(fs.readFileSync(scriptPath, 'utf8'));
  } catch (error) {
    throw new Error(`${options.script}: invalid JSON: ${error.message}`);
  }
  const events = extractEvents(raw, options.script);
  const rawThemes = options.themes.length ? options.themes : ['dark'];
  const themes = [];
  for (const theme of rawThemes) {
    if (!['dark', 'light'].includes(theme)) {
      throw new Error(`unsupported theme: ${JSON.stringify(theme)} (expected dark or light)`);
    }
    if (!themes.includes(theme)) themes.push(theme);
  }
  if (options.suffix && themes.length > 1) {
    throw new Error('--suffix can only be combined with a single --theme');
  }
  const variants = themes.map((theme) => ({
    theme,
    suffix: options.suffix ? normalizeSuffix(options.suffix) : suffixForTheme(theme),
  }));
  const spec = validateSpec(
    {
      name: options.prefix,
      prefix: options.prefix,
      scene: null,
      size: options.size ?? DEFAULT_SIZE,
      scale: options.scale ?? DEFAULT_SCALE,
      variants,
      events,
      artifacts: [...ARTIFACTS],
      assertions: {},
    },
    options.prefix,
  );
  spec.legacy = true;
  spec.scriptPath = scriptPath;
  return spec.variants.map((variant) => ({
    spec,
    variant,
    label: `${spec.prefix}${variant.suffix}`,
  }));
}

function buildSpecTasks(options) {
  const all = loadSpecs();
  const selected = selectSpecs(all, options.specs, options.only);
  return selected.flatMap((spec) =>
    spec.variants.map((variant) => ({
      spec,
      variant,
      label: `${spec.prefix}${variant.suffix}`,
    })),
  );
}

function removeDirQuietly(dir) {
  try {
    fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    return true;
  } catch (error) {
    console.error(`live: failed to remove ${dir}: ${error.message}`);
    return false;
  }
}

function printResult(result) {
  const marks = result.marks?.length
    ? result.marks.map((mark) => `${mark.name}@${mark.t}`).join(',')
    : '-';
  if (result.ok) {
    const artifactCount = result.artifacts
      ? Object.values(result.artifacts).filter(Boolean).length
      : 0;
    const artifactTotal = result.artifacts ? Object.keys(result.artifacts).length : 0;
    console.log(
      `ok ${result.label} marks=${marks}${artifactTotal ? ` artifacts=${artifactCount}/${artifactTotal}` : ''}`,
    );
  } else {
    console.log(`FAIL ${result.label} marks=${marks}`);
    for (const failure of result.failures) console.log(`  - ${failure}`);
  }
  if (result.runDir) console.log(`  kept: ${result.runDir}`);
}

async function runVariant(task, context) {
  const { spec, variant, label } = task;
  const { binaries, outDir, keep, timeoutMs } = context;
  const failures = [];
  const result = {
    ok: false,
    label,
    failures,
    marks: [],
    artifacts: {},
    runDir: null,
    exitCode: null,
    timedOut: false,
  };
  let runDir = null;
  let adloChild = null;
  let server = null;
  let fixtureServer = null;

  try {
    const filenames = artifactFilenames(spec.prefix, variant.suffix);
    const targets = {};
    fs.mkdirSync(outDir, { recursive: true });
    for (const kind of ARTIFACTS) {
      const target = path.join(outDir, filenames[kind]);
      targets[kind] = target;
      try {
        fs.rmSync(target, { force: true });
      } catch {
        // overwrite is attempted by the producing step
      }
    }

    const random = crypto.randomBytes(8).toString('hex');
    const runRoot = process.env.ADLO_LIVE_RUN_ROOT
      ? path.resolve(process.env.ADLO_LIVE_RUN_ROOT)
      : path.join(ADLO_ROOT, 'target');
    runDir = path.join(runRoot, `live-${sanitizeName(spec.name)}-${random}`);
    fs.mkdirSync(runDir, { recursive: true });
    result.runDir = keep ? runDir : null;
    const dataDir = path.join(runDir, 'data');
    const workspaceDir = path.join(runDir, 'workspace');
    fs.mkdirSync(dataDir, { recursive: true });
    fs.mkdirSync(workspaceDir, { recursive: true });

    for (const [relativePath, content] of Object.entries(spec.workspaceFiles ?? {})) {
      const destination = path.join(workspaceDir, ...relativePath.split('/'));
      fs.mkdirSync(path.dirname(destination), { recursive: true });
      fs.writeFileSync(destination, content, 'utf8');
    }

    let scriptPath;
    if (spec.scriptPath) {
      scriptPath = spec.scriptPath;
    } else {
      scriptPath = path.join(runDir, 'script.json');
      fs.writeFileSync(scriptPath, `${JSON.stringify({ events: spec.events }, null, 2)}\n`, 'utf8');
    }

    const serverLogPath = path.join(runDir, 'server.log');
    const serverFd = fs.openSync(serverLogPath, 'w');
    let serverExit = null;
    let serverSpawnError = null;
    server = spawn(binaries.serverBin, ['--port', '0', '--data-dir', dataDir], {
      cwd: ADLO_ROOT,
      env: cleanEnv(process.env),
      stdio: ['ignore', serverFd, serverFd],
      detached: process.platform !== 'win32',
      windowsHide: true,
    });
    fs.closeSync(serverFd);
    server.on('error', (error) => {
      serverSpawnError = error;
    });
    server.on('exit', (code, signal) => {
      serverExit = { code, signal };
    });

    const startupTimeout = Math.min(timeoutMs, SERVER_READY_CAP_MS);
    const readyDeadline = Date.now() + startupTimeout;
    let baseUrl = null;
    let ready = false;
    while (Date.now() < readyDeadline) {
      if (serverSpawnError) throw new Error(`adlo-server failed to start: ${serverSpawnError.message}`);
      if (serverExit) {
        throw new Error(
          `adlo-server exited before ready (code ${serverExit.code}${serverExit.signal ? `, signal ${serverExit.signal}` : ''})`,
        );
      }
      let logText = '';
      try {
        logText = fs.readFileSync(serverLogPath, 'utf8');
      } catch {
        // log not written yet
      }
      const match = /http:\/\/127\.0\.0\.1:\d+/.exec(logText);
      if (match) {
        const candidate = match[0];
        try {
          const remaining = Math.max(250, Math.min(1000, readyDeadline - Date.now()));
          const response = await fetch(`${candidate}/api/v1/health`, {
            signal: AbortSignal.timeout(remaining),
          });
          if (response.ok) {
            const health = await response.json().catch(() => null);
            if (health && health.ok) {
              baseUrl = candidate;
              ready = true;
              break;
            }
          }
        } catch {
          // server still starting or shutting down
        }
      }
      await delay(50);
    }
    if (!ready || !baseUrl) {
      let tail = '';
      try {
        tail = fs.readFileSync(serverLogPath, 'utf8').trim().split(/\r?\n/).slice(-4).join(' | ');
      } catch {
        // ignore
      }
      throw new Error(
        `adlo-server did not become ready within ${(startupTimeout / 1000).toFixed(1)}s${tail ? `: ${tail}` : ''}`,
      );
    }

    if (spec.httpFixture) {
      const fixture = spec.httpFixture;
      fixtureServer = http.createServer((req, res) => {
        const pathname = (req.url || '/').split('?')[0];
        const file = fixture.files[pathname] || fixture.files['/'];
        if (!file) {
          res.writeHead(404, { 'content-type': 'text/plain' });
          res.end('not found');
          return;
        }
        const headers = { 'content-type': file.contentType, ...(file.headers || {}) };
        if (file.stream) {
          const stream = file.stream;
          headers['content-length'] = String(stream.chunkSize * stream.count);
          res.writeHead(file.status ?? 200, headers);
          let written = 0;
          let closed = false;
          let timer = null;
          const pump = () => {
            if (closed) return;
            if (written >= stream.count) {
              res.end();
              return;
            }
            res.write(Buffer.alloc(stream.chunkSize, stream.chunk));
            written += 1;
            timer = setTimeout(pump, stream.delayMs);
          };
          res.on('close', () => {
            closed = true;
            if (timer) clearTimeout(timer);
          });
          pump();
          return;
        }
        res.writeHead(file.status ?? 200, headers);
        res.end(file.body);
      });
      await new Promise((resolve, reject) => {
        fixtureServer.once('error', reject);
        fixtureServer.listen(fixture.port, '127.0.0.1', resolve);
      });
      result.fixtureUrl = `http://127.0.0.1:${fixture.port}`;
    }

    const openResponse = await fetch(`${baseUrl}/api/v1/workspace/open`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ workspacePath: workspaceDir, create: true }),
      signal: AbortSignal.timeout(FETCH_TIMEOUT_MS),
    });
    if (!openResponse.ok) {
      const body = await openResponse.text().catch(() => '');
      throw new Error(`workspace/open failed: HTTP ${openResponse.status} ${body.slice(0, 200)}`);
    }
    await openResponse.arrayBuffer();

    const adloArgs = [];
    if (spec.scene) adloArgs.push('--scene', spec.scene);
    adloArgs.push(
      '--script',
      scriptPath,
      '--realtime',
      '--tree',
      targets.tree,
      '--snap',
      targets.png,
      '--theme',
      variant.theme,
      '--size',
      spec.size,
      '--scale',
      String(spec.scale),
    );
    const adloEnv = cleanEnv(process.env);
    adloEnv.ADLO_SERVER_URL = baseUrl;
    const logFd = fs.openSync(targets.log, 'w');
    adloChild = spawn(binaries.adloBin, adloArgs, {
      cwd: ADLO_ROOT,
      env: adloEnv,
      stdio: ['ignore', logFd, logFd],
      detached: process.platform !== 'win32',
      windowsHide: true,
    });
    fs.closeSync(logFd);

    const exitInfo = await waitForChild(adloChild, timeoutMs);
    result.exitCode = exitInfo.code;
    result.timedOut = Boolean(exitInfo.timedOut);
    if (exitInfo.error) {
      failures.push(`adlo failed to start: ${exitInfo.error.message}`);
    } else if (exitInfo.timedOut) {
      failures.push(`adlo timed out after ${(timeoutMs / 1000).toFixed(1)}s`);
    } else if (exitInfo.code !== 0) {
      failures.push(
        `adlo exited with code ${exitInfo.code}${exitInfo.signal ? ` (signal ${exitInfo.signal})` : ''}`,
      );
    }

    await stopChild(adloChild);

    if (spec.clipboardCheck !== null && spec.clipboardCheck !== undefined) {
      const clip = spawnSync('powershell', ['-NoProfile', '-Command', 'Get-Clipboard -Raw'], {
        encoding: 'utf8',
        windowsHide: true,
      });
      const clipboard = (clip.stdout || '').replace(/\r?\n$/, '');
      result.clipboard = clipboard;
      const clipboardFile = path.join(outDir, `${spec.prefix}${variant.suffix}.clipboard.txt`);
      fs.writeFileSync(clipboardFile, clipboard, 'utf8');
      if (clipboard !== spec.clipboardCheck) {
        failures.push(`clipboard expected ${JSON.stringify(spec.clipboardCheck)} but read ${JSON.stringify(clipboard)}`);
      }
    }

    let logText = '';
    try {
      logText = fs.readFileSync(targets.log, 'utf8');
    } catch {
      // log missing means adlo never wrote anything
    }
    const marks = parseMarks(logText);
    result.marks = marks;

    const fetched = {};
    const endpoints = [
      ['sessions', '/api/v1/pty/list', targets.sessions],
      ['uiState', '/api/v1/ui-state', targets['ui-state']],
      ['workspaces', '/api/v1/workspace/list', targets.workspaces],
      ['current', '/api/v1/workspace/current', targets.current],
    ];
    for (const [key, endpoint, filename] of endpoints) {
      try {
        const response = await fetch(`${baseUrl}${endpoint}`, {
          signal: AbortSignal.timeout(FETCH_TIMEOUT_MS),
        });
        const text = await response.text();
        if (!response.ok) throw new Error(`HTTP ${response.status} ${text.slice(0, 160)}`);
        fs.writeFileSync(filename, text, 'utf8');
        fetched[key] = JSON.parse(text);
      } catch (error) {
        failures.push(`fetch ${endpoint} failed: ${error.message}`);
      }
    }

    let tree = null;
    if (fs.existsSync(targets.tree)) {
      try {
        tree = JSON.parse(fs.readFileSync(targets.tree, 'utf8'));
      } catch (error) {
        failures.push(`tree JSON invalid: ${error.message}`);
      }
    }

    const availability = {};
    for (const kind of ARTIFACTS) {
      let stat = null;
      try {
        stat = fs.statSync(targets[kind]);
      } catch {
        // missing artifact
      }
      availability[kind] = {
        exists: Boolean(stat && stat.isFile()),
        size: stat ? stat.size : 0,
        path: targets[kind],
      };
    }
    result.artifacts = Object.fromEntries(
      ARTIFACTS.map((kind) => [kind, availability[kind].exists && availability[kind].size > 0]),
    );

    const artifactChecks = evaluateArtifacts(availability, spec.artifacts ?? ARTIFACTS);
    const evaluated = evaluateAssertions({
      tree,
      uiState: fetched.uiState ?? null,
      sessions: fetched.sessions ?? null,
      marks,
      assertions: spec.assertions ?? {},
      artifacts: availability,
    });
    for (const entry of [...artifactChecks, ...evaluated.checks]) {
      if (!entry.ok) failures.push(entry.message);
    }
    result.ok = failures.length === 0;
  } catch (error) {
    failures.push(error?.message || String(error));
    result.ok = false;
  } finally {
    if (adloChild) await stopChild(adloChild);
    if (fixtureServer) {
      await new Promise((resolve) => {
        fixtureServer.close(() => resolve());
        fixtureServer.closeAllConnections?.();
      });
    }
    if (server) await stopChild(server);
    if (runDir && !keep) removeDirQuietly(runDir);
  }
  return result;
}

async function runWithJobs(tasks, jobs, context) {
  const results = new Array(tasks.length);
  let nextIndex = 0;
  const workerCount = Math.max(1, Math.min(jobs, tasks.length));
  const worker = async () => {
    while (true) {
      const index = nextIndex;
      nextIndex += 1;
      if (index >= tasks.length) return;
      let result;
      try {
        result = await runVariant(tasks[index], context);
      } catch (error) {
        result = {
          ok: false,
          label: tasks[index].label,
          failures: [`unexpected error: ${error?.stack || error}`],
          marks: [],
          artifacts: {},
          runDir: null,
        };
      }
      results[index] = result;
      printResult(result);
    }
  };
  await Promise.all(Array.from({ length: workerCount }, () => worker()));
  return results;
}

export async function main(argv = process.argv.slice(2)) {
  let options;
  try {
    options = parseArgs(argv);
  } catch (error) {
    console.error(`live: ${error.message}`);
    console.error(usage());
    return 2;
  }
  if (options.help) {
    console.log(usage());
    return 0;
  }
  if (options.list) {
    try {
      const specs = loadSpecs();
      if (!specs.length) {
        console.log('live: no specs found in scripts/live');
        return 0;
      }
      for (const spec of specs) {
        const variants = spec.variants.map((variant) => `${variant.theme}:${variant.suffix}`).join(',');
        const description = spec.description ? `  ${spec.description}` : '';
        console.log(`${spec.name}  prefix=${spec.prefix}  variants=${variants}  source=live/${spec.file}${description}`);
      }
    } catch (error) {
      console.error(`live: ${error.message}`);
      return 2;
    }
    return 0;
  }
  if (options.script && (options.specs.length || options.only.length)) {
    console.error('live: --script cannot be combined with --spec or --only');
    return 2;
  }
  if (!options.script && !options.specs.length && !options.only.length) {
    console.error('live: specify --script, --spec, --only, or --list');
    console.error(usage());
    return 2;
  }

  let tasks;
  try {
    tasks = options.script ? buildLegacyTasks(options) : buildSpecTasks(options);
  } catch (error) {
    console.error(`live: ${error.message}`);
    return 2;
  }
  if (!tasks.length) {
    console.error('live: no variants to run');
    return 2;
  }

  const outDir = options.out ? path.resolve(options.out) : DEFAULT_OUT;
  const timeoutMs = Math.round(options.timeout * 1000);
  const binaries = resolveBinaries();
  if (!options.noBuild) {
    const buildStatus = runBuild();
    if (buildStatus !== 0) {
      console.error(`live: cargo build failed with exit code ${buildStatus}`);
      return 1;
    }
  }
  try {
    assertBinaries(binaries);
  } catch (error) {
    console.error(`live: ${error.message}`);
    return 1;
  }

  console.log(
    `live: ${tasks.length} variant(s), jobs=${Math.min(options.jobs, tasks.length)}, out=${outDir}`,
  );
  const results = await runWithJobs(tasks, options.jobs, {
    binaries,
    outDir,
    keep: options.keep,
    timeoutMs,
  });
  const failed = results.filter((result) => !result.ok).length;
  console.log(`live: ${results.length - failed}/${results.length} variant(s) ok${failed ? `, ${failed} failed` : ''}`);
  return failed ? 1 : 0;
}

const isEntryPoint =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));

if (isEntryPoint) {
  main(process.argv.slice(2))
    .then((code) => {
      process.exitCode = code;
    })
    .catch((error) => {
      console.error(`live: ${error?.stack || error}`);
      process.exitCode = 1;
    });
}
