import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { ChangesNavigatorToolbar } from '../ChangesNavigatorToolbar';

function renderToolbar() {
  const props = {
    allChangesExpanded: false,
    onExpandAll: vi.fn(),
    onCollapseAll: vi.fn(),
    changesNavigatorTitle: '变更',
    totalChangeCount: 3,
    hasVisibleWorkspaces: true,
    onRefreshAll: vi.fn(),
    isRefreshingAll: false,
    changesNavigatorMode: 'tree' as const,
    onSetNavigatorMode: vi.fn(),
    changesStatusFilter: new Set<'staged' | 'modified' | 'untracked'>(),
    onStatusFilterClick: vi.fn(),
    hasChangeEntries: true,
    totalChangesStats: { staged: 1, unstaged: 2, untracked: 3 },
    canToggleNavigatorStructure: true,
    structureToggleExpanded: false,
    onToggleStructure: vi.fn(),
    showGitVisualization: false,
    onToggleGitVisualization: vi.fn(),
  };
  const { container } = render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <ChangesNavigatorToolbar {...props} />
    </TCopyProvider>,
  );
  return { container, props };
}

/**
 * 变更面板「状态筛选区」不得出现搜索框（用户决策 Q3）。
 *
 * 回归：这条约束先后两次只做源码字符串扫描（先读错样式表、后切片边界不对），
 * 而共享组件（如封装好的 `<SearchInput/>`）不带 `adl-tool-search` 字面量，
 * 字符串守卫挡不住它。本用例改为渲染后查 DOM，按 `input[type=search]` /
 * `role=searchbox` 断言（已用不带类名的 `<input type="search">` 实测变红）。
 */
describe('ChangesNavigatorToolbar status filter area', () => {
  it('renders no search box anywhere in the toolbar', () => {
    const { container } = renderToolbar();

    expect(screen.queryByRole('searchbox')).toBeNull();
    expect(container.querySelector('input[type="search"]')).toBeNull();
    expect(container.querySelector('input')).toBeNull();
  });

  it('shows one filter per status with its own count, and nothing else', () => {
    renderToolbar();

    // 三档筛选按钮存在，各自显示本档计数（总数 1 / 2 / 3）。
    for (const [label, count] of [
      [zhCN.changesStaged, 1],
      [zhCN.changesModified, 2],
      [zhCN.changesUntracked, 3],
    ] as const) {
      const button = screen.getByRole('button', { name: label });
      const group = button.closest('.adl-tool-navigator__summary-stats') as HTMLElement;
      expect(group).not.toBeNull();
      expect(group.textContent).toContain(String(count));
    }
    // 筛选区里只有这三个按钮；本用例用「多出的控件会改变按钮计数」来覆盖。
    const filterRow = document.querySelector('.adl-tool-navigator__summary-stats') as HTMLElement;
    expect(filterRow.querySelectorAll('button')).toHaveLength(3);
  });

  it('forwards the clicked status and does not fire other filter callbacks', () => {
    const { props } = renderToolbar();

    fireEvent.click(screen.getByRole('button', { name: zhCN.changesStaged }));

    expect(props.onStatusFilterClick).toHaveBeenCalledWith('staged');
    expect(props.onStatusFilterClick).toHaveBeenCalledTimes(1);
    // 点筛选不应顺带触发导航模式/展开折叠等无关回调。
    expect(props.onSetNavigatorMode).not.toHaveBeenCalled();
    expect(props.onToggleStructure).not.toHaveBeenCalled();
  });
});
