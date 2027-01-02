#!/usr/bin/env node
// Real deterministic plugin live evidence: imports a host-local sample plugin
// through the real server, enables/grants it, and verifies panel host/assets,
// storage, content-script match/mismatch, and inject with no active tab.
// Writes docs/parity/evidence/r7-plugin-real-api.json.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const SERVER_BIN =
  process.env.ADLO_SERVER_BIN ||
  path.join(ADLO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'adlo-server.exe' : 'adlo-server');
const OUT =
  process.argv.includes('--out')
    ? path.resolve(process.argv[process.argv.indexOf('--out') + 1])
    : path.join(ADLO_ROOT, 'docs', 'parity', 'evidence', 'r7-plugin-real-api.json');
const TIMEOUT_MS = 20000;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function startServer(dataDir) {
  const child = spawn(SERVER_BIN, ['--port', '0', '--data-dir', dataDir], {
    cwd: ADLO_ROOT,
    env: process.env,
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
  return { child, base, async stop() { child.kill(); await sleep(300); } };
}

async function request(base, route, options = {}) {
  const response = await fetch(`${base}${route}`, {
    ...options,
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  const text = await response.text();
  let body = null;
  try { body = text ? JSON.parse(text) : null; } catch { body = text; }
  return { status: response.status, body, headers: response.headers };
}

function writeSamplePlugin(root) {
  const dir = path.join(root, 'sample-plugin');
  fs.mkdirSync(path.join(dir, 'panel'), { recursive: true });
  fs.writeFileSync(
    path.join(dir, 'adlo-plugin.json'),
    JSON.stringify(
      {
        spec: 'adlo-plugin/0.1',
        id: 'dev.example.sample',
        name: 'Adlo Sample Plugin',
        version: '1.0.0',
        entry: { panel: 'panel/index.html' },
        capabilities: [
          { id: 'panel.ui' },
          { id: 'plugin.storage' },
          {
            id: 'browser.contentScript',
            matches: ['https://example.com/*'],
            js: 'content.js',
          },
        ],
      },
      null,
      2,
    ),
  );
  fs.writeFileSync(
    path.join(dir, 'panel/index.html'),
    '<!doctype html><html><body><h1>Adlo Sample Plugin</h1><script>document.body.dataset.sample="1";</script></body></html>',
  );
  fs.writeFileSync(path.join(dir, 'content.js'), "document.body.dataset.adloSample = 'matched';");
  return dir;
}

const evidence = { generatedAt: new Date().toISOString(), plugin: {}, checks: {} };
const root = fs.mkdtempSync(path.join(os.tmpdir(), 'adlo-plugin-real-'));
const source = writeSamplePlugin(root);
const server = await startServer(path.join(root, 'data'));
const base = server.base;
try {
  const imported = await request(base, '/api/v1/plugin/import', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ sourcePath: source }),
  });
  evidence.plugin.import = {
    status: imported.status,
    id: imported.body?.id,
    statusValue: imported.body?.status,
    grants: imported.body?.grants,
    origins: imported.body?.origins,
  };
  const enabled = await request(base, '/api/v1/plugin/status', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: 'dev.example.sample', status: 'enabled' }),
  });
  const ungrantedPanel = await request(
    base,
    '/api/v1/plugin/panel-host?id=dev.example.sample',
  );
  const ungrantedScripts = await request(
    base,
    '/api/v1/plugin/content-scripts?url=https%3A%2F%2Fexample.com%2Fpage',
  );
  const granted = await request(base, '/api/v1/plugin/grants', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      id: 'dev.example.sample',
      grants: ['panel.ui', 'plugin.storage', 'browser.contentScript'],
    }),
  });
  const panelHost = await request(
    base,
    '/api/v1/plugin/panel-host?id=dev.example.sample',
  );
  const panelAsset = await request(
    base,
    '/api/v1/plugin-asset?id=dev.example.sample&path=panel%2Findex.html',
  );
  const matching = await request(
    base,
    '/api/v1/plugin/content-scripts?url=https%3A%2F%2Fexample.com%2Fpage',
  );
  const mismatched = await request(
    base,
    '/api/v1/plugin/content-scripts?url=https%3A%2F%2Fother.test%2F',
  );
  const injectNoTab = await request(base, '/api/v1/plugin/inject', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: 'dev.example.sample' }),
  });
  const storageSet = await request(base, '/api/v1/plugin/storage/set', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: 'dev.example.sample', key: 'theme', value: 'dark' }),
  });
  const storageGet = await request(base, '/api/v1/plugin/storage/get', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: 'dev.example.sample', key: 'theme' }),
  });
  const storageClear = await request(base, '/api/v1/plugin/storage/clear', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: 'dev.example.sample' }),
  });
  const storageAfterClear = await request(base, '/api/v1/plugin/storage/get', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ id: 'dev.example.sample', key: 'theme' }),
  });

  const hostHtml = typeof panelHost.body === 'string' ? panelHost.body : JSON.stringify(panelHost.body);
  const scripts = Array.isArray(matching.body?.scripts) ? matching.body.scripts : [];
  evidence.plugin.enabled = { status: enabled.status, value: enabled.body?.status };
  evidence.plugin.grants = granted.body?.grants;
  evidence.plugin.panel = {
    ungrantedStatus: ungrantedPanel.status,
    hostStatus: panelHost.status,
    hostContentType: panelHost.headers.get('content-type'),
    hostHasSandbox: hostHtml.includes('sandbox="allow-scripts"'),
    hostHasStorageBridge: hostHtml.includes('plugin.storage.get'),
    assetStatus: panelAsset.status,
    assetHasHtml: typeof panelAsset.body === 'string' && panelAsset.body.includes('Adlo Sample Plugin'),
  };
  evidence.plugin.contentScripts = {
    ungrantedSkipped: ungrantedScripts.body?.skipped?.[0]?.reason,
    matching: scripts.length,
    wrappedMatch: scripts[0]?.js?.includes("dataset.adloSample = 'matched'") ?? false,
    mismatchReason: mismatched.body?.skipped?.[0]?.reason,
    injectDispatched: injectNoTab.body?.dispatched,
    injectSkipped: injectNoTab.body?.skipped,
  };
  evidence.plugin.storage = {
    setStatus: storageSet.status,
    getValue: storageGet.body,
    clearDeleted: storageClear.body,
    afterClear: storageAfterClear.body,
    persistedPath: imported.body?.installedPath,
  };
  evidence.checks = {
    importedDisabledWithNoGrants:
      imported.status === 200 &&
      imported.body?.id === 'dev.example.sample' &&
      imported.body?.status === 'disabled' &&
      Array.isArray(imported.body?.grants) &&
      imported.body.grants.length === 0,
    enabled: enabled.status === 200 && enabled.body?.status === 'enabled',
    ungrantedBlocked:
      ungrantedPanel.status === 400 && ungrantedScripts.body?.skipped?.[0]?.reason === 'NOT_GRANTED',
    grantedPanelServed:
      panelHost.status === 200 &&
      hostHtml.includes('sandbox="allow-scripts"') &&
      hostHtml.includes('plugin.storage.get') &&
      panelAsset.status === 200,
    contentScriptMatchAndMismatch:
      scripts.length === 1 &&
      scripts[0]?.pluginId === 'dev.example.sample' &&
      (scripts[0]?.js || '').includes('__adloPluginInjected') &&
      mismatched.body?.skipped?.[0]?.reason === 'ORIGIN_MISMATCH',
    injectWithoutActiveTabTruthful:
      injectNoTab.status === 200 &&
      injectNoTab.body?.dispatched === false &&
      injectNoTab.body?.skipped === 'NO_ACTIVE_TAB',
    storageRoundTrip:
      storageSet.status === 200 &&
      storageGet.body === 'dark' &&
      storageClear.body === 1 &&
      storageAfterClear.body === null,
  };
  evidence.ok = Object.values(evidence.checks).every(Boolean);
} catch (error) {
  evidence.error = error?.message || String(error);
  evidence.ok = false;
} finally {
  await server.stop();
  fs.rmSync(root, { recursive: true, force: true });
}
fs.mkdirSync(path.dirname(OUT), { recursive: true });
fs.writeFileSync(OUT, JSON.stringify(evidence, null, 2) + '\n');
console.log(JSON.stringify(evidence, null, 2));
if (!evidence.ok) process.exit(1);
