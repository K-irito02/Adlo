#!/usr/bin/env node
// Real CEF favicon live evidence: serves a page with a real PNG icon and a
// broken-icon page from local HTTP, navigates real CEF OSR, and verifies the
// adapter favicon data URL/cache plus failure fallback (no fabricated icon).
// Writes docs/parity/evidence/r5c-browser-favicon-real-api.json.

import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { encodePng } from './lib/png.mjs';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = path.resolve(SCRIPT_DIR, '..');
const SERVER_BIN =
  process.env.ADLO_SERVER_BIN ||
  path.join(ADLO_ROOT, 'target', 'debug', process.platform === 'win32' ? 'adlo-server.exe' : 'adlo-server');
const ENGINE_BIN =
  process.env.ADLO_BROWSER_ENGINE ||
  path.join(ADLO_ROOT, 'target', 'cef-stage2', 'Adlo Browser Engine', 'adlo-browser-engine.exe');
const OUT =
  process.argv.includes('--out')
    ? path.resolve(process.argv[process.argv.indexOf('--out') + 1])
    : path.join(ADLO_ROOT, 'docs', 'parity', 'evidence', 'r5c-browser-favicon-real-api.json');
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const TIMEOUT_MS = 20000;

const iconRgba = Buffer.alloc(4 * 4 * 4);
for (let index = 0; index < 16; index += 1) {
  iconRgba[index * 4] = 220;
  iconRgba[index * 4 + 1] = 40;
  iconRgba[index * 4 + 2] = 40;
  iconRgba[index * 4 + 3] = 255;
}
const iconPng = encodePng(4, 4, iconRgba);

const fixture = http.createServer((req, res) => {
  const pathname = (req.url || '/').split('?')[0];
  if (pathname === '/favicon.png') {
    res.writeHead(200, { 'content-type': 'image/png', 'content-length': String(iconPng.length) });
    res.end(iconPng);
    return;
  }
  if (pathname === '/') {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    res.end('<!doctype html><html><head><title>Adlo Favicon Fixture</title><link rel="icon" type="image/png" href="/favicon.png"></head><body><h1>Favicon fixture</h1></body></html>');
    return;
  }
  if (pathname === '/other') {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    res.end('<!doctype html><html><head><title>Adlo Favicon Cached</title><link rel="icon" type="image/png" href="/favicon.png"></head><body><h1>Cached origin</h1></body></html>');
    return;
  }
  res.writeHead(404, { 'content-type': 'text/plain' });
  res.end('not found');
});
await new Promise((resolve, reject) => {
  fixture.once('error', reject);
  fixture.listen(0, '127.0.0.1', resolve);
});
const fixturePort = fixture.address().port;

// A second origin is required: the favicon cache is per-origin, so serving
// the broken icon page from the first origin would correctly reuse its cached
// valid icon instead of exercising a failed fetch.
const brokenFixture = http.createServer((req, res) => {
  const pathname = (req.url || '/').split('?')[0];
  if (pathname === '/broken') {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    res.end('<!doctype html><html><head><title>Adlo Broken Favicon</title><link rel="icon" type="image/png" href="/missing.png"></head><body><h1>Missing icon</h1></body></html>');
    return;
  }
  res.writeHead(404, { 'content-type': 'text/plain' });
  res.end('not found');
});
await new Promise((resolve, reject) => {
  brokenFixture.once('error', reject);
  brokenFixture.listen(0, '127.0.0.1', resolve);
});
const brokenFixturePort = brokenFixture.address().port;

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'adlo-fav-'));
const dataDir = path.join(root, 'data');
const server = spawn(SERVER_BIN, ['--port', '0', '--data-dir', dataDir], {
  cwd: ADLO_ROOT,
  env: { ...process.env, ADLO_BROWSER_ENGINE: ENGINE_BIN, ADLO_CEF_SOFTWARE: '1' },
  stdio: ['ignore', 'pipe', 'pipe'],
  windowsHide: true,
});
let output = '';
server.stdout.on('data', (chunk) => { output += chunk; });
server.stderr.on('data', (chunk) => { output += chunk; });

async function request(base, route, options = {}) {
  const response = await fetch(`${base}${route}`, { ...options, signal: AbortSignal.timeout(TIMEOUT_MS) });
  const text = await response.text();
  let body = null;
  try { body = text ? JSON.parse(text) : null; } catch { body = text; }
  return { status: response.status, body };
}

async function pollTab(base, tabId, predicate, timeoutMs = 20000) {
  const deadline = Date.now() + timeoutMs;
  let last = null;
  while (Date.now() < deadline) {
    const state = await request(base, '/api/v1/browser/state');
    last = state.body?.tabs?.find((tab) => tab.id === tabId) || null;
    if (last && predicate(last)) return last;
    await sleep(150);
  }
  return last;
}

const evidence = {
  generatedAt: new Date().toISOString(),
  page: {},
  broken: {},
  cache: {},
  checks: {},
};
let base = null;
try {
  const deadline = Date.now() + TIMEOUT_MS;
  while (Date.now() < deadline) {
    const match = /http:\/\/127\.0\.0\.1:\d+/.exec(output);
    if (match) { base = match[0]; break; }
    await sleep(50);
  }
  if (!base) throw new Error(`adlo-server did not start: ${output.slice(0, 300)}`);

  const created = await request(base, '/api/v1/browser/tabs', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ url: `http://127.0.0.1:${fixturePort}/`, widthPt: 640, heightPt: 480 }),
  });
  if (created.status !== 200) throw new Error(`create tab failed: ${created.status} ${JSON.stringify(created.body)}`);
  const tabId = created.body.id;
  const loaded = await pollTab(
    base,
    tabId,
    (tab) => typeof tab.favicon === 'string' && tab.favicon.startsWith('data:image/png;base64,'),
  );
  evidence.page = {
    tabId,
    url: loaded?.url,
    title: loaded?.title,
    faviconPrefix: loaded?.favicon ? loaded.favicon.slice(0, 40) : null,
    faviconLength: loaded?.favicon?.length ?? 0,
  };

  const second = await request(base, '/api/v1/browser/tabs', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ url: `http://127.0.0.1:${fixturePort}/other`, widthPt: 640, heightPt: 480 }),
  });
  const cachedTab = await pollTab(
    base,
    second.body?.id,
    (tab) => typeof tab.favicon === 'string' && tab.favicon.startsWith('data:image/png;base64,'),
    10000,
  );
  evidence.cache = {
    secondTabFavicon: typeof cachedTab?.favicon === 'string',
    cacheEntries: fs.existsSync(path.join(dataDir, 'browser', 'favicon-cache'))
      ? fs.readdirSync(path.join(dataDir, 'browser', 'favicon-cache')).filter((name) => name.endsWith('.png')).length
      : 0,
  };

  const broken = await request(base, '/api/v1/browser/tabs', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ url: `http://127.0.0.1:${brokenFixturePort}/broken`, widthPt: 640, heightPt: 480 }),
  });
  const brokenLoaded = await pollTab(
    base,
    broken.body?.id,
    (tab) => tab.title === 'Adlo Broken Favicon' && tab.loading === false,
    10000,
  );
  await sleep(1500);
  const brokenAfter = await pollTab(base, broken.body?.id, () => true, 1000);
  evidence.broken = {
    tabId: broken.body?.id,
    title: brokenAfter?.title ?? brokenLoaded?.title,
    favicon: brokenAfter?.favicon ?? null,
  };

  evidence.checks = {
    realFaviconDataUrl:
      typeof evidence.page.faviconPrefix === 'string' &&
      evidence.page.faviconPrefix.startsWith('data:image/png;base64,') &&
      evidence.page.faviconLength > 20,
    titleFromRealPage: evidence.page.title === 'Adlo Favicon Fixture',
    originCacheReused: evidence.cache.secondTabFavicon === true && evidence.cache.cacheEntries >= 1,
    brokenIconKeepsFallback: evidence.broken.favicon === null,
  };
  evidence.ok = Object.values(evidence.checks).every(Boolean);
} catch (error) {
  evidence.error = error?.message || String(error);
  evidence.ok = false;
} finally {
  if (process.platform === 'win32' && server.pid) {
    spawnSync('taskkill', ['/PID', String(server.pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true });
  } else {
    server.kill();
  }
  await sleep(800);
  await new Promise((resolve) => { fixture.close(() => resolve()); fixture.closeAllConnections?.(); });
  await new Promise((resolve) => { brokenFixture.close(() => resolve()); brokenFixture.closeAllConnections?.(); });
  try {
    fs.rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  } catch {
    // Best-effort cleanup; the harness prefix may be inspected when kept.
  }
}
fs.mkdirSync(path.dirname(OUT), { recursive: true });
fs.writeFileSync(OUT, JSON.stringify(evidence, null, 2) + '\n');
console.log(JSON.stringify(evidence, null, 2));
if (!evidence.ok) process.exit(1);
