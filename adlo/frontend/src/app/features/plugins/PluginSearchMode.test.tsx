import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginSearchMode } from './PluginSearchMode';

function plugin(overrides: Partial<PluginSummary> = {}): PluginSummary {
  return {
    id: 'dev.example.demo',
    name: '演示插件',
    version: '1.0.0',
    status: 'disabled',
    consented: false,
    builtin: false,
    grants: [],
    capabilities: ['panel.ui'],
    origins: [],
    panelEntry: 'panel/index.html',
    icon: null,
    installDir: 'C:/plugins/dev.example.demo',
    installedAt: '2026-12-03T00:00:00Z',
    ...overrides,
  };
}

const categories: PluginCategory[] = [];

const sample = [
  plugin({ id: 'dev.example.a', name: '启用插件', status: 'enabled' }),
  plugin({ id: 'dev.example.b', name: '停止插件', status: 'stopped' }),
  plugin({ id: 'dev.example.c', name: '禁用插件', status: 'disabled' }),
];

function renderSearch({
  statusFilter = new Set<'enabled' | 'stopped' | 'disabled'>(),
  query = '',
  onToggleFilter = vi.fn(),
  onQueryChange = vi.fn(),
}: {
  statusFilter?: Set<'enabled' | 'stopped' | 'disabled'>;
  query?: string;
  onToggleFilter?: ReturnType<typeof vi.fn>;
  onQueryChange?: ReturnType<typeof vi.fn>;
} = {}) {
  render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <PluginSearchMode
        plugins={sample}
        categories={categories}
        categoryByPlugin={{}}
        selectedPluginId={null}
        statusFilter={statusFilter}
        query={query}
        onToggleFilter={onToggleFilter}
        onQueryChange={onQueryChange}
        onSelectPlugin={vi.fn()}
        onOpenPluginMenu={vi.fn()}
        labels={{
          defaultCategory: '默认分类',
          statusEnabled: '启用',
          statusStopped: '停止',
          statusDisabled: '禁用',
          statusRemoved: '已卸载（内置插件）',
          moreActions: '更多操作',
          listLabel: '搜索插件',
          consentGranted: '已授权',
          consentPending: '待确认',
        }}
      />
    </TCopyProvider>,
  );
}

describe('PluginSearchMode', () => {
  it('places the status filter group above the search box in the browser-style search container', () => {
    renderSearch();

    const root = document.querySelector('.adl-plugin-search') as HTMLElement;
    const group = root.querySelector('.adl-tool-navigator__summary-stats') as HTMLElement;
    const searchbox = screen.getByRole('searchbox', { name: '搜索插件' });
    // 筛选组 → 搜索框，二者同在浏览器面板同款搜索容器内（容器自带底部分隔线）。
    expect(
      searchbox.compareDocumentPosition(group) & Node.DOCUMENT_POSITION_PRECEDING,
    ).toBeTruthy();
    const searchArea = root.querySelector('.adl-tool-navigator__context--search') as HTMLElement;
    expect(searchArea).not.toBeNull();
    expect(searchArea.contains(group)).toBe(true);
    expect(searchArea.contains(searchbox)).toBe(true);
    // 搜索区是第一个子元素（结果列表在其下）。
    expect(root.firstElementChild).toBe(searchArea);
  });

  it('does not render a result-count hint line', () => {
    // 用户要求去掉「筛选结果 N 项 · 可多选…」提示行：空态由结果区自行提示。
    renderSearch({ statusFilter: new Set(['stopped']) });
    expect(document.querySelector('.adl-plugin-search__hint')).toBeNull();
    expect(screen.queryByText(/筛选结果/)).toBeNull();
  });

  it('shows per-status counts and toggles a filter on click', () => {
    const toggle = vi.fn();
    renderSearch({ onToggleFilter: toggle });

    // 每档计数：各 1 个。
    expect(screen.getByRole('button', { name: '启用 1' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '禁用 1' })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: '启用 1' }));
    expect(toggle).toHaveBeenCalledWith('enabled');
  });

  it('marks an active filter as pressed (multi-select can be cancelled)', () => {
    renderSearch({ statusFilter: new Set(['enabled']) });
    expect(screen.getByRole('button', { name: '启用 1' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: '停止 1' })).toHaveAttribute('aria-pressed', 'false');
  });

  it('filters results by status', () => {
    renderSearch({ query: '插件', statusFilter: new Set(['stopped']) });

    // 只有停止插件出现在结果里。
    expect(screen.getByRole('button', { name: /停止插件/ })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /启用插件/ })).toBeNull();
  });

  it('lists nothing before the user types a query', () => {
    // 回归（用户反馈）：进入搜索模式曾把全部插件当结果列出来，
    // 空查询必须只给引导，与浏览器面板搜索同一条规则。
    renderSearch();
    expect(screen.queryByRole('button', { name: /启用插件/ })).toBeNull();
    expect(screen.queryByRole('button', { name: /停止插件/ })).toBeNull();
    expect(screen.queryByRole('button', { name: /禁用插件/ })).toBeNull();
    expect(screen.getByText('输入关键词搜索插件')).toBeInTheDocument();
    expect(screen.queryByText('没有匹配的插件')).toBeNull();
  });

  it('still shows the status filters with their counts before any query', () => {
    renderSearch();
    expect(screen.getByRole('button', { name: '启用 1' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '停止 1' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '禁用 1' })).toBeInTheDocument();
  });

  it('shows an empty placeholder when the combined search yields nothing', () => {
    renderSearch({ query: '启用', statusFilter: new Set(['disabled']) });
    expect(screen.getByText('没有匹配的插件')).toBeInTheDocument();
  });

  it('applies the name/id query to the result list', () => {
    renderSearch({ query: '启用', statusFilter: new Set(['enabled']) });
    expect(screen.getByRole('button', { name: /启用插件/ })).toBeInTheDocument();
    // 查询不命中任何插件 → 空态（与「被状态筛掉」同一渲染分支，见上一条用例）。
    renderSearch({ query: '不存在的名字' });
    expect(screen.getByText('没有匹配的插件')).toBeInTheDocument();
  });

  it('forwards query edits to the store callback', () => {
    const onQuery = vi.fn();
    renderSearch({ onQueryChange: onQuery });
    fireEvent.change(screen.getByRole('searchbox', { name: '搜索插件' }), {
      target: { value: 'abc' },
    });
    expect(onQuery).toHaveBeenCalledWith('abc');
  });
});
