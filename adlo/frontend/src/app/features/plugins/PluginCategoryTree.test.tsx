import { render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginCategoryTree } from './PluginCategoryTree';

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
  { id: 'browser-tools', name: '浏览器工具', parent: null },
  { id: 'api-sub', name: '本地 API', parent: 'browser-tools' },
];

function renderTree({
  plugins,
  categoryByPlugin = {},
  expanded = {},
  categoryOrder = {},
}: {
  plugins: PluginSummary[];
  categoryByPlugin?: Record<string, string>;
  expanded?: Record<string, boolean>;
  categoryOrder?: Record<string, string[]>;
}) {
  render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <PluginCategoryTree
        plugins={plugins}
        categories={categories}
        categoryByPlugin={categoryByPlugin}
        categoryOrder={categoryOrder}
        expanded={expanded}
        selectedPluginId={null}
        selectedCategoryId={null}
        onSelectPlugin={vi.fn()}
        onSelectCategory={vi.fn()}
        onToggleCategory={vi.fn()}
        onAddPluginToCategory={vi.fn()}
        onOpenCategoryMenu={vi.fn()}
        onOpenPluginMenu={vi.fn()}
      />
    </TCopyProvider>,
  );
}

describe('PluginCategoryTree', () => {
  it('falls an unknown category assignment back to the default category (never hides the plugin)', () => {
    renderTree({
      plugins: [plugin({ id: 'dev.example.lost', name: '失联插件' })],
      categoryByPlugin: { 'dev.example.lost': 'ghost-missing' },
    });

    const lost = screen.getByRole('button', { name: '失联插件' });
    const defaultGroup = screen
      .getByText('默认分类')
      .closest('.adl-plugin-tree__group') as HTMLElement;
    expect(defaultGroup.contains(lost)).toBe(true);
  });

  it('places a nested-category plugin under that nested category', () => {
    renderTree({
      plugins: [plugin({ id: 'dev.example.nested', name: '嵌套插件' })],
      categoryByPlugin: { 'dev.example.nested': 'api-sub' },
    });

    const nested = screen.getByRole('button', { name: '嵌套插件' });
    const apiHead = screen.getByText('本地 API').closest('.adl-plugin-tree__group') as HTMLElement;
    expect(apiHead.contains(nested)).toBe(true);
  });

  it('shows a zero count when a category has no direct plugins but renders its children', () => {
    renderTree({
      plugins: [plugin({ id: 'dev.example.nested', name: '嵌套插件' })],
      categoryByPlugin: { 'dev.example.nested': 'api-sub' },
    });

    const browserHead = screen
      .getByText('浏览器工具')
      .closest('.adl-plugin-tree__head') as HTMLElement;
    expect(within(browserHead).getByText('0')).toBeInTheDocument();
  });

  it('collapses a category (hiding its plugin rows) when expanded is false', () => {
    renderTree({
      plugins: [plugin({ id: 'dev.example.lost', name: '失联插件' })],
      expanded: { default: false },
    });

    expect(screen.queryByRole('button', { name: '失联插件' })).toBeNull();
    const defaultHead = screen
      .getByText('默认分类')
      .closest('.adl-plugin-tree__head') as HTMLElement;
    expect(defaultHead).toHaveAttribute('aria-expanded', 'false');
  });

  it('does not render a non-default category that has no plugins and no children', () => {
    renderTree({ plugins: [plugin()] });

    expect(screen.queryByText('浏览器工具')).toBeNull();
    expect(screen.getByText('默认分类')).toBeInTheDocument();
  });
});
