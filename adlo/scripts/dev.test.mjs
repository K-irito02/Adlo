import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import {
  buildAppArgs,
  buildAppEnv,
  buildServerArgs,
  buildServerEnv,
  markerProcessState,
  parseArgs,
  parseEnvEntry,
  parsePort,
  readMarker,
  removeMarkerIfOwned,
  resolveBinaries,
  resolveInstancePaths,
  usage,
  validateInstanceName,
  writeMarker,
} from './dev.mjs';

test('dev help documents start, isolation, options, status/stop and examples', () => {
  const help = usage();
  for (const token of [
    'node scripts/dev.mjs [start]',
    'status',
    'stop',
    '--help',
    '.adlo-instance/<instance>',
    '--instance',
    '--port',
    '--data-dir',
    '--log-dir',
    '--theme',
    '--lang',
    '--size',
    '--scale',
    '--env',
    '--fresh',
    '--no-build',
    '--',
    '--json',
    '--all',
    'ADLO_BIN',
    'ADLO_SERVER_BIN',
    'CARGO_TARGET_DIR',
    'pnpm run dev',
  ]) {
    assert.ok(help.includes(token), `help missing ${token}`);
  }
  assert.equal(parseArgs(['--help']).help, true);
  assert.equal(parseArgs(['help']).help, true);
  assert.equal(parseArgs(['-h']).help, true);
});

test('dev parses start options, repeatable env and passthrough app args', () => {
  const options = parseArgs([
    'start',
    '--instance', 'r29',
    '--port', '4321',
    '--theme', 'DARK',
    '--lang', 'en-us',
    '--size', '1024X768',
    '--scale', '1.5',
    '--env', 'ADLO_BROWSER_ENGINE=C:/cef/engine.exe',
    '--env=ADLO_LOG_LEVEL=debug',
    '--env', 'PAYLOAD=a=b',
    '--no-build',
    '--fresh',
    '--',
    '--scene', 'shell', '--tree', 'tree.json',
  ]);
  assert.equal(options.command, 'start');
  assert.equal(options.instance, 'r29');
  assert.equal(options.port, 4321);
  assert.equal(options.theme, 'dark');
  assert.equal(options.lang, 'en-US');
  assert.equal(options.size, '1024x768');
  assert.equal(options.scale, 1.5);
  assert.deepEqual(options.env, {
    ADLO_BROWSER_ENGINE: 'C:/cef/engine.exe',
    ADLO_LOG_LEVEL: 'debug',
    PAYLOAD: 'a=b',
  });
  assert.equal(options.noBuild, true);
  assert.equal(options.fresh, true);
  assert.deepEqual(options.appArgs, ['--scene', 'shell', '--tree', 'tree.json']);

  const defaults = parseArgs([]);
  assert.equal(defaults.command, 'start');
  assert.equal(defaults.instance, 'default');
  assert.equal(defaults.port, 0);
  assert.equal(defaults.dataDir, null);
  assert.equal(defaults.logDir, null);
  assert.equal(defaults.theme, null);
  assert.equal(defaults.lang, null);
  assert.equal(defaults.appArgs.length, 0);

  assert.equal(parseArgs(['--port=0']).port, 0);
  assert.equal(parseArgs(['status', '--instance', 'r29', '--json']).json, true);
  assert.equal(parseArgs(['stop', '--all']).all, true);
});

test('dev rejects invalid options and mode mismatches', () => {
  assert.throws(() => parseArgs(['--nope']), /unknown argument/);
  assert.throws(() => parseArgs(['status', 'extra']), /unknown argument/);
  assert.throws(() => parseArgs(['--port']), /requires a value/);
  assert.throws(() => parseArgs(['--port', '-1']), /0\.\.65535/);
  assert.throws(() => parseArgs(['--port', '65536']), /0\.\.65535/);
  assert.throws(() => parseArgs(['--port', '1.5']), /0\.\.65535/);
  assert.throws(() => parseArgs(['--port', 'abc']), /0\.\.65535/);
  assert.throws(() => parseArgs(['--instance', '../other']), /--instance/);
  assert.throws(() => parseArgs(['--instance', '.hidden']), /--instance/);
  assert.throws(() => parseArgs(['--instance', 'a/b']), /--instance/);
  assert.throws(() => parseArgs(['--instance', '']), /--instance/);
  assert.throws(() => parseArgs(['--theme', 'neon']), /light, dark or system/);
  assert.throws(() => parseArgs(['--lang', 'fr']), /zh-CN or en-US/);
  assert.throws(() => parseArgs(['--size', '1280']), /WxH/);
  assert.throws(() => parseArgs(['--size', '0x800']), /positive dimensions/);
  assert.throws(() => parseArgs(['--scale', '0']), /above 0/);
  assert.throws(() => parseArgs(['--env', 'NO_EQUALS']), /KEY=VALUE/);
  assert.throws(() => parseArgs(['--env', '1BAD=x']), /invalid variable name/);
  assert.throws(() => parseArgs(['--no-build=1']), /does not take a value/);
  assert.throws(() => parseArgs(['--data-dir=']), /non-empty path/);
  assert.throws(() => parseArgs(['--all']), /only supported with stop/);
  assert.throws(() => parseArgs(['--json']), /only supported with status/);
  assert.throws(() => parseArgs(['start', '--all']), /only supported with stop/);
  assert.throws(() => parseArgs(['status', '--json', '--port', '0']), /only supported with start/);
  assert.throws(() => parseArgs(['stop', '--', '--scene', 'shell']), /only supported with start/);
  assert.equal(validateInstanceName('  slot-1.test_ok  '), 'slot-1.test_ok');
  assert.equal(parsePort('0'), 0);
  assert.deepEqual(parseEnvEntry('KEY=value=more'), ['KEY', 'value=more']);
});

test('dev instance paths are isolated per worktree root and instance name', () => {
  const rootA = path.join(os.tmpdir(), 'adlo-dev-worktree-a', 'adlo');
  const rootB = path.join(os.tmpdir(), 'adlo-dev-worktree-b', 'adlo');
  const a = resolveInstancePaths({ instance: 'default' }, { root: rootA, cwd: rootA });
  const b = resolveInstancePaths({ instance: 'default' }, { root: rootB, cwd: rootB });
  assert.equal(a.stateDir, path.join(rootA, '.adlo-instance', 'default'));
  assert.equal(a.dataDir, path.join(a.stateDir, 'data'));
  assert.equal(a.logDir, path.join(a.stateDir, 'logs'));
  assert.equal(a.markerPath, path.join(a.stateDir, 'instance.json'));
  assert.notEqual(a.dataDir, b.dataDir);
  assert.notEqual(a.markerPath, b.markerPath);
  assert.ok(a.dataDir.startsWith(rootA));
  assert.ok(b.dataDir.startsWith(rootB));

  const second = resolveInstancePaths({ instance: 'r29' }, { root: rootA, cwd: rootA });
  assert.notEqual(second.dataDir, a.dataDir);
  assert.equal(second.stateDir, path.join(rootA, '.adlo-instance', 'r29'));
  assert.equal(second.markerPath, path.join(second.stateDir, 'instance.json'));

  const custom = resolveInstancePaths(
    { instance: 'r29', dataDir: 'custom-data', logDir: path.join(os.tmpdir(), 'adlo-custom-logs') },
    { root: rootA, cwd: rootA },
  );
  assert.equal(custom.dataDir, path.resolve(rootA, 'custom-data'));
  assert.equal(custom.logDir, path.resolve(os.tmpdir(), 'adlo-custom-logs'));
});

test('dev resolves debug binaries from the local target dir and env overrides', () => {
  const root = path.join(os.tmpdir(), 'adlo-dev-binaries', 'adlo');
  const defaults = resolveBinaries({ root, env: {}, platform: 'win32' });
  assert.equal(defaults.server, path.join(root, 'target', 'debug', 'adlo-server.exe'));
  assert.equal(defaults.app, path.join(root, 'target', 'debug', 'adlo.exe'));
  const posix = resolveBinaries({ root, env: {}, platform: 'linux' });
  assert.equal(posix.server, path.join(root, 'target', 'debug', 'adlo-server'));
  assert.equal(posix.app, path.join(root, 'target', 'debug', 'adlo'));

  const customTarget = resolveBinaries({
    root,
    env: { CARGO_TARGET_DIR: 'custom-target' },
    platform: 'linux',
  });
  assert.equal(customTarget.server, path.join(root, 'custom-target', 'debug', 'adlo-server'));
  const absoluteTarget = path.join(os.tmpdir(), 'adlo-target-elsewhere');
  assert.equal(
    resolveBinaries({ root, env: { CARGO_TARGET_DIR: absoluteTarget }, platform: 'linux' }).app,
    path.join(absoluteTarget, 'debug', 'adlo'),
  );

  const overridden = resolveBinaries({
    root,
    env: { ADLO_BIN: path.join(root, 'bin', 'adlo'), ADLO_SERVER_BIN: path.join(root, 'bin', 'server') },
    platform: 'linux',
  });
  assert.equal(overridden.app, path.join(root, 'bin', 'adlo'));
  assert.equal(overridden.server, path.join(root, 'bin', 'server'));
});

test('dev builds isolated child env and server/app args', () => {
  const options = parseArgs([
    '--theme', 'dark',
    '--lang', 'en-US',
    '--size', '1280x800',
    '--scale', '2',
    '--env', 'ADLO_BROWSER_ENGINE=override-engine',
    '--', '--scene', 'shell',
  ]);
  const parentEnv = {
    PATH: '/usr/bin',
    ADLO_SERVER_URL: 'http://127.0.0.1:9999',
    ADLO_SERVER_PORT: '9999',
    ADLO_DATA_DIR: '/other/data',
    ADLO_LOG_DIR: '/other/logs',
    ADLO_BROWSER_ENGINE: 'parent-engine',
    ADLO_THEME: 'light',
    ADLO_LANG: 'zh-CN',
  };
  const serverEnv = buildServerEnv(options, parentEnv);
  assert.equal(serverEnv.PATH, '/usr/bin');
  assert.equal(serverEnv.ADLO_SERVER_URL, undefined);
  assert.equal(serverEnv.ADLO_SERVER_PORT, undefined);
  assert.equal(serverEnv.ADLO_DATA_DIR, undefined);
  assert.equal(serverEnv.ADLO_LOG_DIR, undefined);
  assert.equal(serverEnv.ADLO_BROWSER_ENGINE, 'override-engine');

  const appEnv = buildAppEnv(options, 'http://127.0.0.1:54321', parentEnv);
  assert.equal(appEnv.ADLO_SERVER_URL, 'http://127.0.0.1:54321');
  assert.equal(appEnv.ADLO_SERVER_PORT, undefined);
  assert.equal(appEnv.ADLO_BROWSER_ENGINE, 'override-engine');
  assert.equal(appEnv.ADLO_THEME, 'dark');
  assert.equal(appEnv.ADLO_LANG, 'en-US');

  const paths = resolveInstancePaths({ instance: 'r29' }, { root: path.join(os.tmpdir(), 'adlo'), cwd: os.tmpdir() });
  assert.deepEqual(buildServerArgs(options, paths), [
    '--port', '0',
    '--data-dir', paths.dataDir,
    '--log-dir', paths.logDir,
  ]);
  assert.deepEqual(buildAppArgs(options), ['--theme', 'dark', '--size', '1280x800', '--scale', '2', '--scene', 'shell']);
  assert.deepEqual(buildServerArgs(parseArgs(['--port', '4100']), paths).slice(0, 2), ['--port', '4100']);
});

test('dev marker helpers round-trip state and only remove owned markers', () => {
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'adlo-dev-marker-test-'));
  try {
    const markerPath = path.join(temp, 'instance', 'instance.json');
    assert.equal(readMarker(markerPath).status, 'missing');
    const marker = { launcherPid: 111, serverPid: 222, appPid: 333, startedAt: '2027-01-02T00:00:00.000Z' };
    writeMarker(markerPath, marker);
    assert.deepEqual(readMarker(markerPath), { status: 'ok', marker });
    fs.writeFileSync(markerPath, '{broken', 'utf8');
    assert.equal(readMarker(markerPath).status, 'corrupt');

    writeMarker(markerPath, marker);
    removeMarkerIfOwned(markerPath, { launcherPid: 111, startedAt: 'other-run' });
    assert.equal(readMarker(markerPath).status, 'ok');
    removeMarkerIfOwned(markerPath, marker);
    assert.equal(readMarker(markerPath).status, 'missing');

    const aliveServerOnly = markerProcessState({ launcherPid: 10, serverPid: 20, appPid: 30 }, (pid) => pid === 20 || pid === 99);
    assert.deepEqual(aliveServerOnly, { alive: ['server'], running: true });
    const dead = markerProcessState({ launcherPid: 10, serverPid: 20, appPid: 30 }, () => false);
    assert.deepEqual(dead, { alive: [], running: false });
    assert.deepEqual(markerProcessState(null, () => true), { alive: [], running: false });
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
});
