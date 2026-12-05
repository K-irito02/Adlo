import { describe, it, expect, vi, afterEach } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/plugin-shell', () => ({ open: vi.fn() }));

import type { PluginBridge } from '../plugin';
import { createHttpBridge } from '../../../httpBridge';
import { createTauriBridge } from '../../../tauri-bridge/index';
import { mockPlugin } from '../../../mock/mock-plugin';

const BASE_URL = 'http://127.0.0.1:9999';

const sortedKeys = (bridge: PluginBridge): string[] => Object.keys(bridge).sort();

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('plugin bridge parity', () => {
  it('exposes the same method set on tauri / http / mock', () => {
    const tauri = createTauriBridge(BASE_URL);
    const http = createHttpBridge({ baseUrl: BASE_URL });

    expect(sortedKeys(http.plugin)).toEqual(sortedKeys(mockPlugin));
    expect(sortedKeys(tauri.plugin)).toEqual(sortedKeys(mockPlugin));
  });

  it('mock import reports NOT_SUPPORTED instead of faking success', async () => {
    const result = await mockPlugin.importFolder('C:/plugins/demo');

    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.error.code).toBe('NOT_SUPPORTED');
    }
  });

  it('http list maps the /plugin/list envelope to summaries', async () => {
    const summary = {
      id: 'dev.example.demo',
      name: '演示插件',
      version: '1.0.0',
      domain: 'browser',
      status: 'disabled',
      consented: false,
      builtin: false,
      grants: [],
      capabilities: ['panel.ui'],
      installedAt: '2026-12-03T00:00:00Z',
    };
    const fetchMock = vi.fn(
      async (_input: RequestInfo | URL, _init?: RequestInit) =>
        new Response(JSON.stringify({ ok: true, data: [summary] }), { status: 200 }),
    );
    vi.stubGlobal('fetch', fetchMock);

    const result = await createHttpBridge({ baseUrl: BASE_URL }).plugin.list();

    expect(result).toEqual({ ok: true, data: [summary] });
    const [url, init] = fetchMock.mock.calls[0];
    expect(String(url)).toContain('/plugin/list');
    expect(init?.method).toBe('GET');
  });

  it('http import posts the source path', async () => {
    const fetchMock = vi.fn(
      async (_input: RequestInfo | URL, _init?: RequestInit) =>
        new Response(JSON.stringify({ ok: true, data: {} }), { status: 200 }),
    );
    vi.stubGlobal('fetch', fetchMock);

    await createHttpBridge({ baseUrl: BASE_URL }).plugin.importFolder('C:/plugins/demo');

    const [url, init] = fetchMock.mock.calls[0];
    expect(String(url)).toContain('/plugin/import');
    expect(init?.method).toBe('POST');
    expect(init?.body).toBe(JSON.stringify({ sourcePath: 'C:/plugins/demo' }));
  });

  it('http mutations post to their dedicated routes', async () => {
    const fetchMock = vi.fn(
      async (_input: RequestInfo | URL, _init?: RequestInit) =>
        new Response(JSON.stringify({ ok: true, data: {} }), { status: 200 }),
    );
    vi.stubGlobal('fetch', fetchMock);
    const bridge = createHttpBridge({ baseUrl: BASE_URL }).plugin;

    await bridge.setStatus('dev.example.demo', 'enabled');
    await bridge.recordConsent('dev.example.demo', ['panel.ui']);
    await bridge.setGrants('dev.example.demo', []);
    await bridge.reconsent('dev.example.demo');
    await bridge.uninstall('dev.example.demo');

    const calls = fetchMock.mock.calls.map(([url, init]) => ({
      url: String(url),
      body: init?.body,
    }));
    expect(calls.map((call) => call.url.split('/plugin/')[1])).toEqual([
      'status',
      'consent',
      'grants',
      'reconsent',
      'uninstall',
    ]);
    expect(calls[0].body).toBe(JSON.stringify({ id: 'dev.example.demo', status: 'enabled' }));
    expect(calls[1].body).toBe(JSON.stringify({ id: 'dev.example.demo', grants: ['panel.ui'] }));
    expect(calls[2].body).toBe(JSON.stringify({ id: 'dev.example.demo', grants: [] }));
    expect(calls[3].body).toBe(JSON.stringify({ id: 'dev.example.demo' }));
    expect(calls[4].body).toBe(JSON.stringify({ id: 'dev.example.demo' }));
  });

  it('http storage calls pass values straight through', async () => {
    const bodies: unknown[] = ['dark', null, true, 5];
    let index = 0;
    const fetchMock = vi.fn(
      async (_input: RequestInfo | URL, _init?: RequestInit) =>
        new Response(JSON.stringify({ ok: true, data: bodies[index++] }), { status: 200 }),
    );
    vi.stubGlobal('fetch', fetchMock);
    const bridge = createHttpBridge({ baseUrl: BASE_URL }).plugin;

    const read = await bridge.readStorage('dev.example.demo', 'theme');
    const write = await bridge.writeStorage('dev.example.demo', 'theme', 'dark');
    const removed = await bridge.deleteStorage('dev.example.demo', 'theme');
    const cleared = await bridge.clearStorage('dev.example.demo');

    expect(read).toEqual({ ok: true, data: 'dark' });
    expect(write.ok).toBe(true);
    expect(removed).toEqual({ ok: true, data: true });
    expect(cleared).toEqual({ ok: true, data: 5 });

    const calls = fetchMock.mock.calls.map(([url, init]) => ({
      route: String(url).split('/plugin/')[1],
      body: init?.body,
    }));
    expect(calls).toEqual([
      { route: 'storage/get', body: JSON.stringify({ id: 'dev.example.demo', key: 'theme' }) },
      {
        route: 'storage/set',
        body: JSON.stringify({ id: 'dev.example.demo', key: 'theme', value: 'dark' }),
      },
      { route: 'storage/delete', body: JSON.stringify({ id: 'dev.example.demo', key: 'theme' }) },
      { route: 'storage/clear', body: JSON.stringify({ id: 'dev.example.demo' }) },
    ]);
  });
  it('http injection is explicitly unsupported in browser mode', async () => {
    const result = await createHttpBridge({ baseUrl: BASE_URL }).plugin.injectContent(
      'dev.example.demo',
      'tab-1',
    );

    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.error.code).toBe('NOT_SUPPORTED');
    }
  });
  it('http and mock report localSpecDoc as NOT_SUPPORTED instead of a fake path', async () => {
    // 回归：本能力在浏览器端没有宿主文件系统；若返回伪造的成功路径，
    // 面板会拿它去打开文件（用户看到「已就位但打不开」而不是桌面端提示）。
    const http = createHttpBridge({ baseUrl: BASE_URL }).plugin;
    for (const result of [await http.localSpecDoc(), await mockPlugin.localSpecDoc()]) {
      expect(result.ok).toBe(false);
      if (!result.ok) {
        expect(result.error.code).toBe('NOT_SUPPORTED');
      }
    }
  });
  it('tauri localSpecDoc delegates to the desktop command', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    vi.mocked(invoke).mockResolvedValueOnce({ ok: true, data: 'C:/data/docs/plugin-spec/SPEC.md' });

    const result = await createTauriBridge(BASE_URL).plugin.localSpecDoc();

    expect(invoke).toHaveBeenCalledWith('plugin_local_spec_doc', undefined);
    expect(result).toEqual({ ok: true, data: 'C:/data/docs/plugin-spec/SPEC.md' });
  });
  it('capability availability matches the runtime (http=browser, tauri=desktop)', () => {
    const http = createHttpBridge({ baseUrl: BASE_URL }).plugin;
    const tauri = createTauriBridge(BASE_URL).plugin;

    // 浏览器模式：内容脚本注入不可用；其余能力可用。
    expect(http.capabilityUnsupportedReason('browser.contentScript')).toBe(
      'NOT_SUPPORTED_IN_BROWSER',
    );
    expect(http.capabilityUnsupportedReason('plugin.storage')).toBeNull();
    // 桌面壳：全部可用。
    expect(tauri.capabilityUnsupportedReason('browser.contentScript')).toBeNull();
  });
  it('tauri inject delegates to the desktop command', async () => {
    const { invoke } = await import('@tauri-apps/api/core');
    const report = {
      tabId: 'tab-1',
      url: 'https://example.com/',
      dispatched: ['dev.example.demo'],
      skipped: [],
    };
    vi.mocked(invoke).mockResolvedValueOnce({ ok: true, data: report });

    const result = await createTauriBridge(BASE_URL).plugin.injectContent(
      'dev.example.demo',
      'tab-1',
    );

    expect(invoke).toHaveBeenCalledWith('plugin_inject_content', {
      pluginId: 'dev.example.demo',
      tabId: 'tab-1',
    });
    expect(result).toEqual({ ok: true, data: report });
  });
  it('exposes the builtin catalog and restore on every end', async () => {
    const http = createHttpBridge({ baseUrl: BASE_URL });
    expect(typeof http.plugin.listBuiltin).toBe('function');
    expect(typeof http.plugin.restore).toBe('function');

    const tauri = createTauriBridge(BASE_URL);
    expect(typeof tauri.plugin.listBuiltin).toBe('function');
    expect(typeof tauri.plugin.restore).toBe('function');

    expect(typeof mockPlugin.listBuiltin).toBe('function');
    expect(typeof mockPlugin.restore).toBe('function');
  });

  it('reports activation as unsupported in browser mode', async () => {
    const result = await createHttpBridge({ baseUrl: BASE_URL }).plugin.toggleActivation(
      'adlo.builtin.translate',
      'browser-1',
      true,
    );
    expect(result.ok).toBe(false);
    if (!result.ok) {
      expect(result.error.code).toBe('NOT_SUPPORTED');
    }
  });
});
