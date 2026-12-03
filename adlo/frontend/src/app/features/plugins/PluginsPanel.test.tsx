import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginsPanel } from './PluginsPanel';

const plugin: PluginSummary = {
  id: 'dev.example.demo',
  name: '演示插件',
  version: '1.0.0',
  domain: 'browser',
  status: 'disabled',
  consented: false,
  grants: [],
  capabilities: ['panel.ui'],
  installedAt: '2026-12-03T00:00:00Z',
};

function stubBridge(plugins: PluginSummary[]) {
  (window as unknown as { digitalLife: unknown }).digitalLife = {
    plugin: {
      list: vi.fn(async () => ({ ok: true, data: plugins })),
      importFolder: vi.fn(),
    },
    workspace: { pickDirectory: vi.fn(async () => ({ ok: true, data: undefined })) },
  };
}

afterEach(() => {
  useAppStore.setState({ plugins: [], pluginsLoading: false, isTauri: true });
});

describe('PluginsPanel', () => {
  it('renders a registered plugin with version and consent state', async () => {
    stubBridge([plugin]);

    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <PluginsPanel />
      </TCopyProvider>,
    );

    expect(await screen.findByText('演示插件')).toBeInTheDocument();
    expect(screen.getByText('v1.0.0')).toBeInTheDocument();
    expect(screen.getByText('待确认')).toBeInTheDocument();
  });

  it('shows the empty hint after loading with no plugins', async () => {
    stubBridge([]);

    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <PluginsPanel />
      </TCopyProvider>,
    );

    expect(await screen.findByText(/还没有插件/)).toBeInTheDocument();
  });

  it('disables the import entry in browser mode and explains why', async () => {
    stubBridge([]);
    useAppStore.setState({ isTauri: false });

    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <PluginsPanel />
      </TCopyProvider>,
    );

    const importButton = screen.getByRole('button', { name: '导入插件' });
    expect(importButton).toBeDisabled();
    expect(importButton).toHaveAttribute('title', expect.stringContaining('桌面端'));
  });
});
