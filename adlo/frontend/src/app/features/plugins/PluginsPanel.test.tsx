import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginsPanel } from './PluginsPanel';

function pluginFixture(overrides: Partial<PluginSummary> = {}): PluginSummary {
  return {
    id: 'dev.example.demo',
    name: '演示插件',
    version: '1.0.0',
    domain: 'browser',
    status: 'disabled',
    consented: false,
    grants: [],
    capabilities: ['panel.ui', 'plugin.storage'],
    origins: ['http://localhost:5173/*'],
    panelEntry: 'panel/index.html',
    installedAt: '2026-12-03T00:00:00Z',
    ...overrides,
  };
}

interface BridgeCalls {
  list: ReturnType<typeof vi.fn>;
  setStatus: ReturnType<typeof vi.fn>;
  recordConsent: ReturnType<typeof vi.fn>;
  setGrants: ReturnType<typeof vi.fn>;
}

/**
 * `unsupported` 模拟桥接层的环境能力判定：桌面传空（全可用），
 * 浏览器传 `browser.contentScript` 不可用——与 httpBridge 同源。
 */
function stubBridge(
  plugins: PluginSummary[],
  unsupported: Record<string, 'NOT_SUPPORTED_IN_BROWSER'> = {},
): BridgeCalls {
  const calls: BridgeCalls = {
    list: vi.fn(async () => ({ ok: true, data: plugins })),
    setStatus: vi.fn(async () => ({ ok: true, data: plugins[0] })),
    recordConsent: vi.fn(async () => ({ ok: true, data: plugins[0] })),
    setGrants: vi.fn(async () => ({ ok: true, data: plugins[0] })),
  };
  (window as unknown as { digitalLife: unknown }).digitalLife = {
    plugin: {
      list: calls.list,
      importFolder: vi.fn(),
      setStatus: calls.setStatus,
      recordConsent: calls.recordConsent,
      setGrants: calls.setGrants,
      uninstall: vi.fn(async () => ({ ok: true, data: undefined })),
      capabilityUnsupportedReason: vi.fn((id: string) => unsupported[id] ?? null),
      panelUrl: vi.fn((id: string, entry: string) => `plugin://${id}/${entry}`),
    },
    workspace: { pickDirectory: vi.fn(async () => ({ ok: true, data: undefined })) },
  };
  return calls;
}

function renderPanel() {
  render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <PluginsPanel />
    </TCopyProvider>,
  );
}

afterEach(() => {
  useAppStore.setState({ plugins: [], pluginsLoading: false, isTauri: true });
});

describe('PluginsPanel', () => {
  it('renders a registered plugin with version and consent state', async () => {
    stubBridge([pluginFixture()]);

    renderPanel();

    expect(await screen.findByText('演示插件')).toBeInTheDocument();
    expect(screen.getByText('v1.0.0')).toBeInTheDocument();
    expect(screen.getByText('待确认')).toBeInTheDocument();
  });

  it('shows the empty hint after loading with no plugins', async () => {
    stubBridge([]);

    renderPanel();

    expect(await screen.findByText(/还没有插件/)).toBeInTheDocument();
  });

  it('disables the import entry in browser mode and explains why', async () => {
    stubBridge([]);
    useAppStore.setState({ isTauri: false });

    renderPanel();

    const importButton = screen.getByRole('button', { name: '导入插件' });
    expect(importButton).toBeDisabled();
    expect(importButton).toHaveAttribute('title', expect.stringContaining('桌面端'));
  });

  it('asks for consent before enabling and records the accepted capabilities', async () => {
    const calls = stubBridge([pluginFixture()]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));
    fireEvent.click(screen.getByRole('button', { name: '启用' }));

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('启用前确认授权');
    expect(dialog).toHaveTextContent('http://localhost:5173/*');

    fireEvent.click(screen.getByRole('button', { name: '确认授权' }));

    await waitFor(() => expect(calls.recordConsent).toHaveBeenCalledTimes(1));
    expect(calls.recordConsent).toHaveBeenCalledWith('dev.example.demo', [
      'panel.ui',
      'plugin.storage',
    ]);
    await waitFor(() =>
      expect(calls.setStatus).toHaveBeenCalledWith('dev.example.demo', 'enabled'),
    );
  });

  it('cancelling consent leaves the plugin disabled', async () => {
    const calls = stubBridge([pluginFixture()]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));
    fireEvent.click(screen.getByRole('button', { name: '启用' }));
    fireEvent.click(await screen.findByRole('button', { name: '取消' }));

    expect(calls.recordConsent).not.toHaveBeenCalled();
    expect(calls.setStatus).not.toHaveBeenCalled();
  });

  it('revokes a granted capability by unchecking it', async () => {
    const calls = stubBridge([
      pluginFixture({ consented: true, status: 'enabled', grants: ['panel.ui', 'plugin.storage'] }),
    ]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));
    fireEvent.click(screen.getByRole('checkbox', { name: 'plugin.storage' }));

    await waitFor(() =>
      expect(calls.setGrants).toHaveBeenCalledWith('dev.example.demo', ['panel.ui']),
    );
  });

  it('mounts the sandbox only while the panel is active', async () => {
    stubBridge([
      pluginFixture({
        consented: true,
        status: 'enabled',
        grants: ['panel.ui'],
        panelEntry: 'panel/index.html',
      }),
    ]);

    const { rerender } = render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <PluginsPanel active />
      </TCopyProvider>,
    );
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));
    expect(screen.getByTitle('演示插件')).toBeInTheDocument();

    rerender(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <PluginsPanel active={false} />
      </TCopyProvider>,
    );
    expect(screen.queryByTitle('演示插件')).not.toBeInTheDocument();
  });

  it('marks content-script injection unavailable when the bridge says browser mode', async () => {
    stubBridge(
      [
        pluginFixture({
          capabilities: ['panel.ui', 'browser.contentScript'],
          origins: ['https://example.com/*'],
        }),
      ],
      { 'browser.contentScript': 'NOT_SUPPORTED_IN_BROWSER' },
    );

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));

    const detail = await screen.findByRole('region', { name: '插件详情' });
    // 注入被标为不可用并给出原因；面板 UI 仍标为可用。
    expect(detail).toHaveTextContent('本环境不可用（浏览器模式不支持网页注入');
    const panelRow = screen.getByRole('checkbox', { name: 'panel.ui' }).closest('li');
    expect(panelRow).toHaveTextContent('本环境可用');
  });

  it('shows every capability as available when the bridge reports desktop support', async () => {
    stubBridge([pluginFixture({ capabilities: ['panel.ui', 'browser.contentScript'] })]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));

    const detail = await screen.findByRole('region', { name: '插件详情' });
    expect(detail).not.toHaveTextContent('本环境不可用');
    expect(detail).toHaveTextContent('本环境可用');
  });

  it('surfaces unavailability inside the consent dialog too', async () => {
    stubBridge(
      [
        pluginFixture({
          capabilities: ['panel.ui', 'browser.contentScript'],
          origins: ['https://example.com/*'],
        }),
      ],
      { 'browser.contentScript': 'NOT_SUPPORTED_IN_BROWSER' },
    );

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));
    fireEvent.click(screen.getByRole('button', { name: '启用' }));

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('browser.contentScript');
    expect(dialog).toHaveTextContent('本环境不可用（浏览器模式不支持网页注入');
  });
});
