import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import { PluginSandbox } from './PluginSandbox';

const plugin: PluginSummary = {
  id: 'dev.example.demo',
  name: '演示插件',
  version: '1.0.0',
  domain: 'browser',
  status: 'enabled',
  consented: true,
  builtin: false,
  grants: ['plugin.storage'],
  capabilities: ['plugin.storage'],
  origins: [],
  panelEntry: 'panel/index.html',
  icon: null,
  installDir: 'C:/plugins/dev.example.demo',
  installedAt: '2026-12-03T00:00:00Z',
};

function stubHost(read: () => Promise<unknown>) {
  const host = { readStorage: vi.fn(read) };
  Object.defineProperty(window, 'digitalLife', {
    configurable: true,
    value: { plugin: host },
  });
  return host;
}

function emit(frame: HTMLIFrameElement, data: unknown) {
  window.dispatchEvent(
    new MessageEvent('message', { data, origin: 'null', source: frame.contentWindow }),
  );
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('PluginSandbox', () => {
  it('mounts an opaque-origin iframe without same-origin permission', () => {
    stubHost(async () => ({ ok: true, data: null }));

    render(
      <PluginSandbox
        plugin={plugin}
        url="http://plugin.localhost/dev.example.demo/panel/index.html"
      />,
    );

    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    expect(frame.getAttribute('sandbox')).toBe('allow-scripts');
    expect(frame.getAttribute('src')).toContain('/dev.example.demo/panel/index.html');
  });

  it('answers a bus request that comes from its own frame', async () => {
    const host = stubHost(async () => ({ ok: true, data: 'dark' }));
    render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);
    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    const post = vi.spyOn(frame.contentWindow!, 'postMessage');

    emit(frame, { kind: 'request', id: '1', method: 'plugin.storage.get', params: { key: 'k' } });

    await waitFor(() => expect(post).toHaveBeenCalledTimes(1));
    expect(post.mock.calls[0][0]).toEqual({
      kind: 'response',
      id: '1',
      ok: true,
      data: { value: 'dark' },
    });
    expect(host.readStorage).toHaveBeenCalledWith('dev.example.demo', 'k');
  });

  it('ignores messages from a window other than its frame', async () => {
    const host = stubHost(async () => ({ ok: true, data: null }));
    render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);
    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    const post = vi.spyOn(frame.contentWindow!, 'postMessage');

    window.dispatchEvent(
      new MessageEvent('message', {
        data: { kind: 'request', id: '2', method: 'plugin.storage.get', params: { key: 'k' } },
        origin: 'null',
        source: window,
      }),
    );

    await Promise.resolve();
    expect(host.readStorage).not.toHaveBeenCalled();
    expect(post).not.toHaveBeenCalled();
  });

  it('drops a late response after unmount', async () => {
    let settle: (value: unknown) => void = () => {};
    stubHost(
      () =>
        new Promise((resolve) => {
          settle = resolve;
        }),
    );
    const { unmount } = render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);
    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    const post = vi.spyOn(frame.contentWindow!, 'postMessage');

    emit(frame, { kind: 'request', id: '3', method: 'plugin.storage.get', params: { key: 'k' } });
    unmount();
    settle({ ok: true, data: 'late' });
    await Promise.resolve();
    await Promise.resolve();

    expect(post).not.toHaveBeenCalled();
  });
});
