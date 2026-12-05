import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { BrowserPluginBar } from '../BrowserPluginBar';

function plugin(overrides: Partial<PluginSummary> = {}): PluginSummary {
  return {
    id: 'p.a',
    name: '演示插件',
    version: '1.0.0',
    domain: 'browser',
    status: 'enabled',
    consented: true,
    grants: ['browser.contentScript'],
    capabilities: ['browser.contentScript'],
    origins: ['*://*/*'],
    panelEntry: null,
    icon: null,
    installDir: 'C:/p',
    installedAt: '2026-12-05T00:00:00Z',
    builtin: false,
    ...overrides,
  };
}

function renderBar(surface: 'center' | 'panel') {
  return render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <BrowserPluginBar surface={surface} activeTabId="tab-1" />
    </TCopyProvider>,
  );
}

describe('BrowserPluginBar', () => {
  beforeEach(() => {
    useAppStore.setState({
      plugins: [],
      pluginToolbarVisible: {},
      pluginTabActivation: {},
    });
  });

  it('renders nothing when no plugin is marked visible for this host', () => {
    useAppStore.setState({ plugins: [plugin()] });

    const { container } = renderBar('center');

    expect(container).toBeEmptyDOMElement();
  });

  it('renders only plugins visible on this host', () => {
    useAppStore.setState({
      plugins: [plugin({ id: 'p.center' }), plugin({ id: 'p.panel' })],
      pluginToolbarVisible: {
        'p.center': { center: true, panel: false },
        'p.panel': { center: false, panel: true },
      },
    });

    renderBar('center');

    expect(screen.getByRole('button', { name: /演示插件/ })).toBeInTheDocument();
    expect(screen.getAllByRole('button')).toHaveLength(1);
  });

  it('hides plugins whose lifecycle is not enabled', () => {
    useAppStore.setState({
      plugins: [
        plugin({ id: 'p.a', status: 'stopped' }),
        plugin({ id: 'p.b', status: 'disabled' }),
      ],
      pluginToolbarVisible: {
        'p.a': { center: true, panel: true },
        'p.b': { center: true, panel: true },
      },
    });

    const { container } = renderBar('center');

    expect(container).toBeEmptyDOMElement();
  });

  it('marks the button active only for the current tab', () => {
    useAppStore.setState({
      plugins: [plugin()],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      pluginTabActivation: { 'tab-1': ['p.a'], 'tab-2': [] },
    });

    renderBar('center');

    expect(screen.getByRole('button')).toHaveAttribute('aria-pressed', 'true');
  });

  it('is not pressed when only another tab is activated', () => {
    useAppStore.setState({
      plugins: [plugin()],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      pluginTabActivation: { 'tab-2': ['p.a'] },
    });

    renderBar('center');

    expect(screen.getByRole('button')).toHaveAttribute('aria-pressed', 'false');
  });

  it('toggles activation for the given tab on click', () => {
    const toggle = vi.fn(async () => ({
      ok: true as const,
      data: { tabId: 'tab-1', pluginId: 'p.a', active: true, plugins: ['p.a'] },
    }));
    useAppStore.setState({
      plugins: [plugin()],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      togglePluginTabActivation: toggle as never,
    });

    renderBar('center');
    fireEvent.click(screen.getByRole('button'));

    expect(toggle).toHaveBeenCalledWith('p.a', 'tab-1');
  });

  it('shows the failure toast when the toggle bridge rejects', async () => {
    const toggle = vi.fn(async () => ({
      ok: false as const,
      error: { code: 'NOT_SUPPORTED_IN_BROWSER', message: 'nope' },
    }));
    const toast = vi.fn();
    useAppStore.setState({
      plugins: [plugin()],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      togglePluginTabActivation: toggle as never,
      showToast: toast,
    });

    renderBar('center');
    fireEvent.click(screen.getByRole('button'));

    await waitFor(() =>
      expect(toast).toHaveBeenCalledWith(zhCN.pluginToolbarToggleFailed, 'error'),
    );
  });
});
