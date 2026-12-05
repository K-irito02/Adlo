import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginFlatList } from './PluginFlatList';
import { categoryPath } from './pluginCategoryPath';

function plugin(overrides: Partial<PluginSummary> = {}): PluginSummary {
  return {
    id: 'dev.example.demo',
    name: '演示插件',
    version: '1.0.0',
    domain: 'browser',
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

const categories: PluginCategory[] = [
  { id: 'tools', name: '工具', parent: null },
  { id: 'sub', name: '子目录', parent: 'tools' },
];

function renderList(
  plugins: PluginSummary[],
  categoryByPlugin: Record<string, string> = {},
  onOpenPluginMenu = vi.fn(),
) {
  render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <PluginFlatList
        plugins={plugins}
        categories={categories}
        categoryByPlugin={categoryByPlugin}
        selectedPluginId={null}
        onSelectPlugin={vi.fn()}
        onOpenPluginMenu={onOpenPluginMenu}
      />
    </TCopyProvider>,
  );
}

describe('categoryPath', () => {
  it('joins the ancestor chain and falls back to the default name', () => {
    expect(
      categoryPath(categories, { 'dev.example.demo': 'sub' }, 'dev.example.demo', '默认分类'),
    ).toBe('工具 / 子目录');
    expect(categoryPath(categories, {}, 'dev.example.demo', '默认分类')).toBe('默认分类');
    // 悬空归属回落默认分类名。
    expect(
      categoryPath(categories, { 'dev.example.demo': 'missing' }, 'dev.example.demo', '默认分类'),
    ).toBe('默认分类');
  });
});

describe('PluginFlatList', () => {
  it('renders a row with name and category path, but no domain label', () => {
    renderList([plugin({ domain: 'browser' })], { 'dev.example.demo': 'tools' });

    const row = screen.getByRole('button', { name: /演示插件/ });
    expect(row).toHaveTextContent('演示插件');
    expect(row).toHaveTextContent('工具');
    // 非悬停状态不显示浏览器/终端/应用域标注。
    expect(row).not.toHaveTextContent('browser');
    expect(row).not.toHaveTextContent('宿主域');
  });

  it('marks consent state in the accessible name', () => {
    renderList([plugin({ consented: false })]);
    expect(screen.getByRole('button', { name: /待确认/ })).toBeInTheDocument();
  });

  it('places the status dot at the end and exposes a hover "more" entry', () => {
    const onMenu = vi.fn();
    renderList([plugin({ status: 'enabled' })], {}, onMenu);

    const row = screen
      .getByRole('button', { name: /演示插件/ })
      .closest('.adl-plugin-list__row') as HTMLElement;
    const status = row.querySelector('.adl-plugin-list__status');
    const hover = row.querySelector('.adl-plugin-list__hover');
    expect(status).toHaveClass('is-ok');
    expect(status).toHaveAttribute('aria-label', '启用');
    expect(hover).not.toBeNull();

    fireEvent.click(row.querySelector('.adl-plugin-list__mini') as HTMLElement);
    expect(onMenu).toHaveBeenCalledWith('dev.example.demo', expect.objectContaining({ x: 0 }));
  });

  it('renders nothing when there are no plugins', () => {
    renderList([]);
    expect(screen.queryByRole('list')).toBeNull();
  });
});
