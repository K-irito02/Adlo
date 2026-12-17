import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginList } from '../PluginList';

function plugin(id: string, name: string, status: PluginSummary['status'] = 'disabled') {
  return {
    id,
    name,
    version: '1.0.0',
    status,
    consented: false,
    builtin: false,
    grants: [],
    capabilities: [],
    origins: [],
    panelEntry: null,
    icon: null,
    installDir: `/plugins/${id}`,
    installedAt: '2026-12-03T00:00:00Z',
  } satisfies PluginSummary;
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
  removedBuiltins?: { id: string; name: string; version: string }[];
  onOpenPluginMenu?: ReturnType<typeof vi.fn>;
}) {
  return render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <PluginList
        plugins={props.plugins}
        categories={props.categories ?? []}
        categoryByPlugin={props.categoryByPlugin ?? {}}
        categoryOrder={props.categoryOrder}
        removedBuiltins={props.removedBuiltins}
        selectedPluginId={null}
        onSelectPlugin={vi.fn()}
        onOpenPluginMenu={props.onOpenPluginMenu ?? vi.fn()}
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

describe('PluginList', () => {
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

  it('renders shared status tones and tombstone rows without a lifecycle menu', () => {
    const onOpenPluginMenu = vi.fn();
    renderList({
      plugins: [
        plugin('a', '启用插件', 'enabled'),
        plugin('b', '停止插件', 'stopped'),
        plugin('c', '禁用插件', 'disabled'),
      ],
      removedBuiltins: [{ id: 'adlo.builtin.translate', name: '翻译', version: '0.1.0' }],
      onOpenPluginMenu,
    });

    expect(document.querySelector('.adl-plugin-list__status.is-ok')).not.toBeNull();
    expect(document.querySelector('.adl-plugin-list__status.is-warn')).not.toBeNull();
    expect(document.querySelector('.adl-plugin-list__status.is-off')).not.toBeNull();
    const tombstoneRow = screen.getByText('翻译').closest('.adl-plugin-flat__row') as HTMLElement;
    expect(tombstoneRow.querySelector('.adl-plugin-list__status.is-removed')).not.toBeNull();
    expect(within(tombstoneRow).queryByRole('button', { name: '更多操作' })).toBeNull();

    fireEvent.contextMenu(tombstoneRow, { clientX: 10, clientY: 20 });
    expect(onOpenPluginMenu).not.toHaveBeenCalled();

    const pluginRow = screen.getByText('启用插件').closest('.adl-plugin-flat__row') as HTMLElement;
    fireEvent.contextMenu(pluginRow, { clientX: 10, clientY: 20 });
    expect(onOpenPluginMenu).toHaveBeenCalledWith('a', { x: 10, y: 20 });
  });
});
