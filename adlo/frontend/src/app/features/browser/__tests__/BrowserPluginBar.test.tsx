import { act, fireEvent, render, screen } from '@testing-library/react';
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
      plugins: [
        plugin({ id: 'p.center', name: '中心插件' }),
        plugin({ id: 'p.panel', name: '面板插件' }),
      ],
      pluginToolbarVisible: {
        'p.center': { center: true, panel: false },
        'p.panel': { center: false, panel: true },
      },
    });

    renderBar('center');

    // 断言按名字落在「中栏可见」的插件上：若过滤把 panel 与 center 弄反，
    // 这里会出现「面板插件」而不是「中心插件」，用例即失败。
    expect(screen.getByRole('button', { name: /中心插件/ })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /面板插件/ })).not.toBeInTheDocument();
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
      plugins: [plugin({ id: 'p.a', name: '当前标签页插件' })],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      pluginTabActivation: { 'tab-1': ['p.a'], 'tab-2': [] },
    });

    renderBar('center');

    expect(screen.getByRole('button', { name: /当前标签页插件/ })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
  });

  it('labels the button and tooltip with only the plugin name (no active state hint)', async () => {
    vi.useFakeTimers();
    try {
      useAppStore.setState({
        plugins: [plugin({ id: 'p.a', name: '翻译' })],
        pluginToolbarVisible: { 'p.a': { center: true, panel: true } },
        pluginTabActivation: { 'tab-1': ['p.a'] },
      });

      const { rerender } = renderBar('center');
      let button = screen.getByRole('button', { name: '翻译' });
      expect(button).toHaveAttribute('aria-label', '翻译');
      fireEvent.mouseEnter(button);
      for (const ms of [300, 16, 16, 16]) {
        await act(async () => {
          vi.advanceTimersByTime(ms);
        });
      }
      expect(screen.getByRole('tooltip')).toHaveTextContent(/^翻译$/);

      rerender(
        <TCopyProvider t={zhCN} locale="zh-CN">
          <BrowserPluginBar surface="panel" activeTabId="tab-other" />
        </TCopyProvider>,
      );
      button = screen.getByRole('button', { name: '翻译' });
      expect(button).toHaveAttribute('aria-label', '翻译');
      expect(button).toHaveAttribute('aria-pressed', 'false');
      expect(screen.queryByText(/已激活|未激活/)).toBeNull();
    } finally {
      vi.useRealTimers();
    }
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

  it('does not report a second toast when the toggle bridge fails', async () => {
    // 失败由 store 的 captureError 统一展示；组件不得再弹一条 toast。
    const toggle = vi.fn(async () => ({
      ok: false as const,
      error: { code: 'NOT_SUPPORTED', message: 'nope' },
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

    await vi.waitFor(() => expect(toggle).toHaveBeenCalledWith('p.a', 'tab-1'));
    expect(toast).not.toHaveBeenCalled();
  });

  it('disables the button when the plugin lacks consent', () => {
    useAppStore.setState({
      plugins: [plugin({ consented: false })],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
    });

    renderBar('center');

    expect(screen.getByRole('button')).toBeDisabled();
  });

  it('disables the button when there is no active tab', () => {
    useAppStore.setState({
      plugins: [plugin()],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
    });

    render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <BrowserPluginBar surface="center" />
      </TCopyProvider>,
    );

    const button = screen.getByRole('button');
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute('aria-disabled', 'true');
  });

  it('keeps an already-active plugin clickable so it can be turned off', () => {
    useAppStore.setState({
      plugins: [plugin({ consented: false })],
      pluginToolbarVisible: { 'p.a': { center: true, panel: false } },
      pluginTabActivation: { 'tab-1': ['p.a'] },
    });

    renderBar('center');

    expect(screen.getByRole('button')).toBeEnabled();
  });
});
