import React from 'react';
import { render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import { PluginSandbox } from './PluginSandbox';

const plugin: PluginSummary = {
  id: 'dev.example.demo',
  name: '演示插件',
  version: '1.0.0',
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

  it('draws no separator line and no frame around the panel', () => {
    // 用户反馈 2026-12-08：区块标题下方多出一条分隔线、插件内容整体偏右。
    // 分隔线来自 iframe 的内联 borderTop，已经移交给面板自己的样式控制。
    stubHost(async () => ({ ok: true, data: null }));
    render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);

    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    // 只允许整体 `border: 0`：本用例断言 style 里没有 `border-top` 声明。
    expect(frame.style.border).toBe('0px');
    expect(frame.getAttribute('style') ?? '').not.toContain('border-top');
  });

  it('grows to the height the panel reports instead of scrolling inside the frame', () => {
    // 固定高度会形成内层滚动条（且沙箱文档的滚动条与宿主不同源）。面板上报
    // `adl-panel-resize` 后宿主把 iframe 撑开，让档案页统一滚动。
    stubHost(async () => ({ ok: true, data: null }));
    render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);

    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    expect(frame.style.height).toBe('240px');

    window.dispatchEvent(
      new MessageEvent('message', {
        data: { kind: 'adl-panel-resize', height: 372 },
        origin: 'null',
        source: frame.contentWindow,
      }),
    );

    return waitFor(() => expect(frame.style.height).toBe('372px'));
  });

  it('ignores a bogus resize payload instead of collapsing to zero height', () => {
    stubHost(async () => ({ ok: true, data: null }));
    render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);

    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    window.dispatchEvent(
      new MessageEvent('message', {
        data: { kind: 'adl-panel-resize', height: 0 },
        origin: 'null',
        source: frame.contentWindow,
      }),
    );

    expect(frame.style.height).toBe('240px');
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

  it('delivers an in-flight response when plugin grants refresh with a new array', async () => {
    let settle: (value: unknown) => void = () => {};
    stubHost(
      () =>
        new Promise((resolve) => {
          settle = resolve;
        }),
    );
    const { rerender } = render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);
    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    const post = vi.spyOn(frame.contentWindow!, 'postMessage');

    emit(frame, { kind: 'request', id: 'g1', method: 'plugin.storage.get', params: { key: 'k' } });
    rerender(
      <PluginSandbox
        plugin={{ ...plugin, grants: ['plugin.storage'] }}
        url="http://plugin.localhost/p"
      />,
    );
    settle({ ok: true, data: 'dark' });

    await waitFor(() => expect(post).toHaveBeenCalledTimes(1));
    expect(post.mock.calls[0][0]).toEqual({
      kind: 'response',
      id: 'g1',
      ok: true,
      data: { value: 'dark' },
    });
  });

  it('keeps the message listener attached across a plugin grants refresh', () => {
    stubHost(async () => ({ ok: true, data: null }));
    const addSpy = vi.spyOn(window, 'addEventListener');
    const removeSpy = vi.spyOn(window, 'removeEventListener');
    const messageAdds = () => addSpy.mock.calls.filter(([type]) => type === 'message').length;
    const messageRemoves = () => removeSpy.mock.calls.filter(([type]) => type === 'message').length;

    const { rerender } = render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);
    expect(messageAdds()).toBe(1);
    expect(messageRemoves()).toBe(0);

    rerender(
      <PluginSandbox
        plugin={{ ...plugin, grants: ['plugin.storage'] }}
        url="http://plugin.localhost/p"
      />,
    );

    expect(messageAdds()).toBe(1);
    expect(messageRemoves()).toBe(0);
  });

  it('handles later requests with the latest plugin version and grants', async () => {
    const host = stubHost(async () => ({ ok: true, data: null }));
    const { rerender } = render(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p" />);
    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    const post = vi.spyOn(frame.contentWindow!, 'postMessage');

    rerender(
      <PluginSandbox
        plugin={{ ...plugin, version: '2.0.0', grants: [] }}
        url="http://plugin.localhost/p"
      />,
    );

    emit(frame, { kind: 'request', id: 'h1', method: 'host.info' });
    await waitFor(() => expect(post).toHaveBeenCalledTimes(1));
    expect(post.mock.calls[0][0]).toEqual({
      kind: 'response',
      id: 'h1',
      ok: true,
      data: { busVersion: 1, pluginId: 'dev.example.demo', version: '2.0.0', grants: [] },
    });

    emit(frame, {
      kind: 'request',
      id: 's1',
      method: 'plugin.storage.get',
      params: { key: 'k' },
    });
    await waitFor(() => expect(post).toHaveBeenCalledTimes(2));
    const denied = post.mock.calls[1][0] as { ok: boolean; error?: { code: string } };
    expect(denied.ok).toBe(false);
    expect(denied.error?.code).toBe('PLUGIN_CAPABILITY_DENIED');
    expect(host.readStorage).not.toHaveBeenCalled();
  });

  it('drops a late response after switching to another frame document', async () => {
    let settle: (value: unknown) => void = () => {};
    stubHost(
      () =>
        new Promise((resolve) => {
          settle = resolve;
        }),
    );
    const { rerender } = render(
      <PluginSandbox plugin={plugin} url="http://plugin.localhost/p?lang=zh" />,
    );
    const frame = screen.getByTitle('演示插件') as HTMLIFrameElement;
    const post = vi.spyOn(frame.contentWindow!, 'postMessage');

    emit(frame, { kind: 'request', id: 'f1', method: 'plugin.storage.get', params: { key: 'k' } });
    rerender(<PluginSandbox plugin={plugin} url="http://plugin.localhost/p?lang=en" />);
    settle({ ok: true, data: 'late' });
    await Promise.resolve();
    await Promise.resolve();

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
