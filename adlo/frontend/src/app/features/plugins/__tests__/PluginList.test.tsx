import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginList } from '../PluginList';

function plugin(id: string, name: string): PluginSummary {
  return {
    id,
    name,
    version: '1.0.0',
    status: 'disabled',
    consented: false,
    builtin: false,
    grants: [],
    capabilities: [],
    origins: [],
    panelEntry: null,
    icon: null,
    installDir: `/plugins/${id}`,
    installedAt: '2026-12-03T00:00:00Z',
  };
}

const labels = {
  defaultCategory: '默认分类',
  statusEnabled: '启用',
  statusStopped: '停止',
  statusDisabled: '禁用',
  statusRemoved: '已卸载（内置插件）',
  moreActions: '更多操作',
  listLabel: '插件列表',
  consentGranted: '已授权',
  consentPending: '待授权',
};

function renderList(props: {
  plugins: PluginSummary[];
  categories?: PluginCategory[];
  categoryByPlugin?: Record<string, string>;
  categoryOrder?: Record<string, string[]>;
}) {
  return render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <PluginList
        plugins={props.plugins}
        categories={props.categories ?? []}
        categoryByPlugin={props.categoryByPlugin ?? {}}
        categoryOrder={props.categoryOrder}
        selectedPluginId={null}
        onSelectPlugin={vi.fn()}
        onOpenPluginMenu={vi.fn()}
        groupByCategory
        labels={labels}
      />
    </TCopyProvider>,
  );
}

/** 分隔行的文本序列（分组顺序）。 */
function separatorOrder(): string[] {
  return Array.from(document.querySelectorAll('.adl-plugin-flat-separator')).map(
    (node) => node.textContent?.trim() ?? '',
  );
}

describe('PluginList grouping', () => {
  it('orders groups by the category tree, not by the plugin registry order', () => {
    // 回归：组序此前按「插件登记表首次出现」推导，登记表里 B 的插件排在 A 之前时，
    // 列表分组变成 [B, A]，与目录模式（默认分类 → A → B）不一致，切模式会跳位。
    const categories: PluginCategory[] = [
      { id: 'a', name: 'A 分类', parent: null },
      { id: 'b', name: 'B 分类', parent: null },
    ];
    renderList({
      // 登记表故意把 B 的插件排在前面。
      plugins: [plugin('pb', 'B 插件'), plugin('pa', 'A 插件')],
      categories,
      categoryByPlugin: { pb: 'b', pa: 'a' },
    });

    expect(separatorOrder()).toEqual(['A 分类', 'B 分类']);
  });

  it('puts nested categories after their parent, following the sibling sequence', () => {
    const categories: PluginCategory[] = [
      { id: 'a', name: 'A 分类', parent: null },
      { id: 'a1', name: 'A 子目录', parent: 'a' },
    ];
    renderList({
      plugins: [plugin('pa1', '子插件'), plugin('pa', '父插件')],
      categories,
      categoryByPlugin: { pa: 'a', pa1: 'a1' },
    });

    // 父组先于子组（目录模式的深度优先次序）。
    expect(separatorOrder()).toEqual(['A 分类', 'A 分类 / A 子目录']);
  });

  it('falls an unknown category assignment back to the default group', () => {
    // 与目录模式同源：归属悬空的插件归并进默认分类，而不是渲染成一个不存在的组。
    renderList({
      plugins: [plugin('lost', '失联插件')],
      categories: [{ id: 'a', name: 'A 分类', parent: null }],
      categoryByPlugin: { lost: 'ghost-missing' },
    });

    expect(separatorOrder()).toEqual(['默认分类']);
  });

  it('keeps sibling categories with identical names apart via their ids', () => {
    // 回归：分隔行 key 曾用展示路径，同层两个同名分类会撞 key（React 报
    // "Encountered two children with the same key"，后续增删/换序时 reconcile 错配）。
    // 注意：重复 key 首渲染并不会丢行，所以「两行都在」不足以锁住本修复——
    // 必须直接断言没有重复 key 警告。
    const errorSpy = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const categories: PluginCategory[] = [
      { id: 'a', name: '同名', parent: null },
      { id: 'b', name: '同名', parent: null },
    ];
    try {
      renderList({
        plugins: [plugin('pa', 'A 插件'), plugin('pb', 'B 插件')],
        categories,
        categoryByPlugin: { pa: 'a', pb: 'b' },
      });

      expect(separatorOrder()).toEqual(['同名', '同名']);
      expect(screen.getByText('A 插件')).toBeInTheDocument();
      expect(screen.getByText('B 插件')).toBeInTheDocument();
      // 这条才是真正的回归保护：key 用展示路径时 React 会在这里报警。
      const duplicateKeyWarnings = errorSpy.mock.calls
        .map((args) => args.map((arg) => String(arg)).join(' '))
        .filter((message) => message.includes('same key'));
      expect(duplicateKeyWarnings).toEqual([]);
    } finally {
      errorSpy.mockRestore();
    }
  });
});
