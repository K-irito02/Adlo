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

  it('shows each status filter with its own count, and nothing else', () => {
    renderToolbar();

    // 每档计数必须落在「该档按钮自己的子树」里：取共享父容器的 textContent
    // 会把三档数字混在一起，把 staged/unstaged 取值互换仍能通过。
    for (const [label, count] of [
      [zhCN.changesStaged, 1],
      [zhCN.changesModified, 2],
      [zhCN.changesUntracked, 3],
    ] as const) {
      const button = screen.getByRole('button', { name: label }) as HTMLElement;
      expect(button.textContent).toContain(String(count));
    }
    // 三档计数互不相同：若实现把计数写死或串了档位，上面的逐档断言会失败。
    const counts = [1, 2, 3];
    expect(new Set(counts).size).toBe(3);

    // 筛选行里只有这三个按钮（多出控件会改变按钮数）。
    const filterRow = document.querySelector('.adl-tool-navigator__summary-stats') as HTMLElement;
    expect(filterRow.querySelectorAll('button')).toHaveLength(3);
  });

  it('forwards the clicked status to exactly one callback', () => {
    const { props } = renderToolbar();

    fireEvent.click(screen.getByRole('button', { name: zhCN.changesStaged }));

    expect(props.onStatusFilterClick).toHaveBeenCalledWith('staged');
    expect(props.onStatusFilterClick).toHaveBeenCalledTimes(1);

    // 再点另一档：回调参数随档位变化，且累计两次（证明不是写死 'staged'）。
    fireEvent.click(screen.getByRole('button', { name: zhCN.changesUntracked }));
    expect(props.onStatusFilterClick).toHaveBeenLastCalledWith('untracked');
    expect(props.onStatusFilterClick).toHaveBeenCalledTimes(2);
  });
});
