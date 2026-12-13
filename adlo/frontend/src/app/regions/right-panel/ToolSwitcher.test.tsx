import React from 'react';
import { describe, it, expect, vi, afterEach } from 'vitest';
import { render, screen, cleanup, fireEvent } from '@testing-library/react';
import { TCopyProvider } from '../../i18n/TCopyContext';
import type { CopyDict } from '../../i18n';
import type { ToolId } from '../../stores/types';
import { useAppStore } from '../../stores/slicedStore';
import { defaultToolbarCollapsed } from '../../stores/slices/uiSliceTypes';
import { ToolSwitcher } from './ToolSwitcher';

const mockT = new Proxy({} as Record<string, string>, {
  get: (_, key) => (typeof key === 'string' ? key : ''),
}) as unknown as CopyDict;

function TestProvider({ children }: { children: React.ReactNode }) {
  return (
    <TCopyProvider t={mockT} locale="en-US">
      {children}
    </TCopyProvider>
  );
}

const badges: Record<ToolId, number> = {
  files: 0,
  changes: 0,
  browser: 0,
  terminal: 0,
  plugins: 0,
  settings: 0,
};

afterEach(() => {
  cleanup();
  useAppStore.setState({ toolbarCollapsedByTool: defaultToolbarCollapsed() });
});

function renderSwitcher(activeTool: ToolId = 'files') {
  return render(
    <TestProvider>
      <ToolSwitcher
        activeTool={activeTool}
        badges={badges}
        idBase="test"
        onSelect={vi.fn()}
        rightPanelExpanded={false}
        onToggleRightPanelExpanded={vi.fn()}
      />
    </TestProvider>,
  );
}

describe('ToolSwitcher', () => {
  it('does not render a legacy models tab', () => {
    renderSwitcher();
    expect(screen.queryByRole('tab', { name: 'toolModels' })).not.toBeInTheDocument();
  });

  it('renders all six tool tabs including plugins and settings', () => {
    renderSwitcher();
    const labels = [
      'toolFiles',
      'toolChanges',
      'toolBrowser',
      'toolTerminal',
      'toolPlugins',
      'toolSettings',
    ];
    for (const label of labels) {
      expect(screen.getByRole('tab', { name: label })).toBeInTheDocument();
    }
    expect(screen.getAllByRole('tab')).toHaveLength(6);
  });

  it('renders the plugins tab and no removed communicate tab', () => {
    renderSwitcher();
    expect(screen.queryByRole('tab', { name: 'toolCommunicate' })).not.toBeInTheDocument();
  });

  it('renders the toolbar toggle left of the expand button, separated by a hairline', () => {
    const { container } = renderSwitcher();
    const toggle = screen.getByRole('button', { name: 'rightPanelToolbarCollapse' });
    // 名称随状态变化（折叠/展开），因此不再叠加 aria-pressed —— 否则 AT 会播报
    // 「展开工具栏 · 已按下」这种自相矛盾的状态。
    expect(toggle).not.toHaveAttribute('aria-pressed');

    const actions = container.querySelector('.adl-toolswitcher__actions');
    const separator = actions?.querySelector('.adl-toolswitcher__actions-separator');
    expect(separator).not.toBeNull();
    // 分隔线必须位于「折叠/展开工具栏」与「扩大/还原右侧面板」两个按钮之间。
    const toggleTrigger = toggle.closest('.tooltip-trigger');
    const expand = screen.getByRole('button', { name: 'rightPanelExpand' });
    const expandTrigger = expand.closest('.tooltip-trigger');
    expect(separator?.previousElementSibling).toBe(toggleTrigger);
    expect(separator?.nextElementSibling).toBe(expandTrigger);
  });

  it('toggles the toolbar state for the active tool only', () => {
    renderSwitcher();
    fireEvent.click(screen.getByRole('button', { name: 'rightPanelToolbarCollapse' }));
    const collapsed = useAppStore.getState().toolbarCollapsedByTool;
    expect(collapsed.files).toBe(true);
    expect(collapsed.changes).toBe(false);
  });

  it('toggles a different tool without touching the files panel', () => {
    renderSwitcher('changes');
    fireEvent.click(screen.getByRole('button', { name: 'rightPanelToolbarCollapse' }));
    const collapsed = useAppStore.getState().toolbarCollapsedByTool;
    expect(collapsed.changes).toBe(true);
    expect(collapsed.files).toBe(false);
  });

  it('shows the expand label when the active tool toolbar is collapsed', () => {
    useAppStore.setState({
      toolbarCollapsedByTool: { ...defaultToolbarCollapsed(), files: true },
    });
    renderSwitcher();
    const toggle = screen.getByRole('button', { name: 'rightPanelToolbarExpand' });
    expect(toggle).not.toHaveAttribute('aria-pressed');
  });

  it('derives tab shortcut hints from user keybinds', async () => {
    const prevAppInfo = useAppStore.getState().appInfo;
    useAppStore.setState({
      appInfo: {
        ...(prevAppInfo as object),
        config: {
          ...((prevAppInfo as { config?: object } | null)?.config as object),
          keybinds: { 'view.terminal': 'mod+t' },
        },
      } as never,
    });
    try {
      render(
        <TestProvider>
          <ToolSwitcher
            activeTool="files"
            badges={badges}
            idBase="test-ts"
            onSelect={vi.fn()}
            rightPanelExpanded={false}
            onToggleRightPanelExpanded={vi.fn()}
          />
        </TestProvider>,
      );
      // TooltipSimple renders its content only on hover (with showDelay), so a
      // plain render never contains the hint — open the terminal tab tooltip first.
      fireEvent.mouseEnter(screen.getByRole('tab', { name: 'toolTerminal' }));
      // Only the hovered tab's tooltip is mounted, so the negative assertion on
      // its content is deterministic.
      await vi.waitFor(
        () => {
          const tooltip = document.body.querySelector('[data-testid="tooltip-content"]');
          expect(tooltip?.textContent ?? '').toContain('Ctrl+T');
          expect(tooltip?.textContent ?? '').not.toContain('Ctrl+Shift+`');
        },
        { timeout: 2000 },
      );
    } finally {
      useAppStore.setState({ appInfo: prevAppInfo });
    }
  });
});
