import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginTree } from './PluginTree';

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

const categories: PluginCategory[] = [
  { id: 'browser-tools', name: '浏览器工具', parent: null },
  { id: 'api-sub', name: '本地 API', parent: 'browser-tools' },
];

function renderTree({
  plugins,
  categoryByPlugin = {},
  expanded = {},
  categoryOrder = {},
  selectedPluginId = null,
  selectedCategoryId = null,
  handlers = {},
}: {
  plugins: PluginSummary[];
  categoryByPlugin?: Record<string, string>;
  expanded?: Record<string, boolean>;
  categoryOrder?: Record<string, string[]>;
  selectedPluginId?: string | null;
  selectedCategoryId?: string | null;
  handlers?: Partial<React.ComponentProps<typeof PluginTree>>;
}) {
  const props: React.ComponentProps<typeof PluginTree> = {
    plugins,
    categories,
    categoryByPlugin,
    categoryOrder,
    expanded,
    selectedPluginId,
    selectedCategoryId,
    onSelectPlugin: vi.fn(),
    onSelectCategory: vi.fn(),
    onToggleCategory: vi.fn(),
    onOpenCategoryMenu: vi.fn(),
    onOpenPluginMenu: vi.fn(),
    removedBuiltins: [],
    labels: {
      categoryMenu: '分类操作',
      pluginMenu: '插件操作',
      defaultCategory: '默认分类',
      treeLabel: '插件目录',
      statusEnabled: '启用',
      statusStopped: '停止',
      statusDisabled: '禁用',
      statusRemoved: '已卸载（内置插件）',
      expand: '展开',
      collapse: '折叠',
    },
    ...handlers,
  };
  return render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <PluginTree {...props} />
    </TCopyProvider>,
  );
}

/** 顶层分类是段头（`.adl-multitree-entry__header`），不是树行。 */
function sectionHeader(label: string): HTMLElement {
  const node = screen.getByText(label);
  const header = node.closest('.adl-multitree-entry__header');
  if (!header) {
    throw new Error(`no section header for ${label}`);
  }
  return header as HTMLElement;
}

/** 树行（嵌套分类 / 插件）用 `adl-filetree__row`。 */
function treeRow(label: string): HTMLElement {
  const row = screen.getByText(label).closest('.adl-filetree__row');
  if (!row) {
    throw new Error(`no tree row for ${label}`);
  }
  return row as HTMLElement;
}

describe('PluginTree', () => {
  it('renders top-level categories as section headers, matching the workspace folder header', () => {
    renderTree({ plugins: [plugin({ id: 'p1', name: '插件一' })] });

    const header = sectionHeader('默认分类');
    expect(header.className).toContain('adl-multitree-entry__header');
    // 展开按钮是文件夹图标（与工作区头同款），不是 chevron。
    const expandBtn = header.querySelector('.adl-multitree-entry__expand-btn') as HTMLElement;
    expect(expandBtn).not.toBeNull();
    expect(expandBtn).toHaveAttribute('aria-expanded', 'true');
  });

  it('renders the plugin as a file row with the plugin logo as its icon', () => {
    renderTree({ plugins: [plugin({ id: 'p1', name: '插件一' })] });
    const row = treeRow('插件一');
    const li = row.closest('li') as HTMLElement;
    expect(li.className).toContain('adl-filetree__node--file');
    expect(li.querySelector('.adl-plugin-tree__logo')).not.toBeNull();
  });

  it('renders a nested category as a directory row inside its parent section', () => {
    renderTree({
      plugins: [plugin({ id: 'p1', name: '嵌套插件' })],
      categoryByPlugin: { p1: 'api-sub' },
    });
    const nested = screen.getByText('本地 API');
    expect(nested.closest('.adl-multitree-entry__header')).toBeNull();
    const li = nested.closest('li') as HTMLElement;
    expect(li.className).toContain('adl-filetree__node--directory');
    // 段头吃掉了顶层分类这一层，所以段内树的第一层深度为 1。
    expect(li).toHaveAttribute('data-depth', '1');
  });

  it('offers only the category menu on a nested category row (no add-plugin button)', () => {
    // 回归：分类行的悬停动作只有「分类操作」一项；添加插件已收进该菜单，
    // 不再有独立按钮。（对应 styles 侧「无 add-plugin 残留类」的那条断言。）
    renderTree({
      plugins: [plugin({ id: 'p1', name: '嵌套插件' })],
      categoryByPlugin: { p1: 'api-sub' },
    });
    const row = treeRow('本地 API');
    const actions = row.querySelector('.adl-plugin-tree__category-actions');
    expect(actions).not.toBeNull();
    const buttons = within(actions as HTMLElement).getAllByRole('button');
    expect(buttons).toHaveLength(1);
    expect(buttons[0]).toHaveAccessibleName('分类操作');
  });

  it('falls an unknown category assignment back to the default section', () => {
    renderTree({
      plugins: [plugin({ id: 'dev.example.lost', name: '失联插件' })],
      categoryByPlugin: { 'dev.example.lost': 'ghost-missing' },
    });
    // 插件仍可见，且位于默认分类段内（DOM 顺序在默认分类头之后）。
    const header = sectionHeader('默认分类');
    const row = treeRow('失联插件');
    expect(header.compareDocumentPosition(row) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('places a nested-category plugin under that nested category', () => {
    renderTree({
      plugins: [plugin({ id: 'dev.example.nested', name: '嵌套插件' })],
      categoryByPlugin: { 'dev.example.nested': 'api-sub' },
    });
    const apiRow = screen.getByText('本地 API').closest('li') as HTMLElement;
    expect(apiRow).toHaveAttribute('data-depth', '1');
    const pluginRow = screen.getByText('嵌套插件').closest('li') as HTMLElement;
    expect(pluginRow).toHaveAttribute('data-depth', '2');
  });

  it('shows the direct plugin count on the section header', () => {
    renderTree({
      plugins: [plugin({ id: 'nested' }), plugin({ id: 'top' })],
      categoryByPlugin: { nested: 'api-sub' },
    });
    const header = sectionHeader('默认分类');
    expect(within(header).getByText('1')).toBeInTheDocument();
    // 父分类自身无直接插件：计数 0，但仍因有子分类而渲染。
    expect(within(sectionHeader('浏览器工具')).getByText('0')).toBeInTheDocument();
  });

  it('collapses a section when expanded is false', () => {
    renderTree({
      plugins: [plugin({ id: 'p1', name: '插件一' })],
      expanded: { default: false },
    });
    expect(screen.queryByText('插件一')).toBeNull();
    expect(sectionHeader('默认分类').querySelector('[aria-expanded]')).toHaveAttribute(
      'aria-expanded',
      'false',
    );
  });

  it('keeps an empty category visible instead of hiding it', () => {
    // 回归（用户反馈）：空目录「建好又消失」。分类是用户自建结构，宿主不代为隐藏。
    renderTree({ plugins: [plugin()] });
    expect(screen.getByText('浏览器工具')).toBeInTheDocument();
    expect(screen.getByText('默认分类')).toBeInTheDocument();
  });

  it('selects and toggles the category when its name is clicked (workspace-folder semantics)', () => {
    const onSelectCategory = vi.fn();
    const onToggleCategory = vi.fn();
    renderTree({
      plugins: [plugin()],
      handlers: { onSelectCategory, onToggleCategory },
    });

    fireEvent.click(screen.getByRole('button', { name: '默认分类' }));
    expect(onSelectCategory).toHaveBeenCalledWith('default');
    expect(onToggleCategory).toHaveBeenCalledWith('default');

    // 展开按钮只负责展开/折叠，不改变选中。
    onSelectCategory.mockClear();
    onToggleCategory.mockClear();
    const expandBtn = sectionHeader('默认分类').querySelector(
      '.adl-multitree-entry__expand-btn',
    ) as HTMLElement;
    fireEvent.click(expandBtn);
    expect(onToggleCategory).toHaveBeenCalledWith('default');
    expect(onSelectCategory).not.toHaveBeenCalled();
  });

  it('stamps drag-and-drop anchors on both the section header and the rows', () => {
    renderTree({
      plugins: [plugin({ id: 'p1', name: '插件一' })],
      categoryByPlugin: { p1: 'api-sub' },
    });
    // 断言属性挂在段头**自身**：若挂回段包装，`closest` 也会向上找到包装并通过，
    // 于是实际把 `data-plugin-dnd` 挂回包装的回归不会被这条用例发现。
    const header = sectionHeader('默认分类');
    expect(header).toHaveAttribute('data-plugin-dnd', 'category:default');
    expect(header.closest('[data-plugin-dnd]')).toBe(header);
    expect(treeRow('插件一').closest('li')).toHaveAttribute('data-plugin-dnd', 'plugin:p1');
    expect(treeRow('本地 API').closest('li')).toHaveAttribute(
      'data-plugin-dnd',
      'category:api-sub',
    );
  });

  it('clears the category selection when the empty area of the tree is clicked', () => {
    // 回归（用户反馈）：选中顶层文件夹后无处取消，导致「新建分类」总被当成建子目录。
    const onSelectCategory = vi.fn();
    renderTree({
      plugins: [plugin()],
      selectedCategoryId: 'default',
      handlers: { onSelectCategory },
    });

    fireEvent.click(document.querySelector('.adl-plugin-tree') as HTMLElement);
    expect(onSelectCategory).toHaveBeenCalledWith(null);
  });

  it('does not clear the selection when a real row is clicked', () => {
    const onSelectCategory = vi.fn();
    renderTree({
      plugins: [plugin({ id: 'p1', name: '插件一' })],
      selectedCategoryId: 'default',
      handlers: { onSelectCategory },
    });

    fireEvent.click(screen.getByRole('button', { name: '插件一' }));
    expect(onSelectCategory).not.toHaveBeenCalledWith(null);

    fireEvent.click(screen.getByRole('button', { name: '默认分类' }));
    expect(onSelectCategory).toHaveBeenCalledWith('default');
  });

  it('ignores empty-area clicks when nothing is selected', () => {
    const onSelectCategory = vi.fn();
    renderTree({ plugins: [plugin()], handlers: { onSelectCategory } });

    fireEvent.click(document.querySelector('.adl-plugin-tree') as HTMLElement);
    expect(onSelectCategory).not.toHaveBeenCalled();
  });

  it('selects a plugin when its row is clicked', () => {
    const onSelectPlugin = vi.fn();
    renderTree({ plugins: [plugin({ id: 'p1', name: '插件一' })], handlers: { onSelectPlugin } });
    fireEvent.click(screen.getByRole('button', { name: '插件一' }));
    expect(onSelectPlugin).toHaveBeenCalledWith('p1');
  });

  it('opens the panel-level plugin menu on row context menu', () => {
    const onOpenPluginMenu = vi.fn();
    renderTree({ plugins: [plugin({ id: 'p1', name: '插件一' })], handlers: { onOpenPluginMenu } });
    fireEvent.contextMenu(treeRow('插件一'), { clientX: 30, clientY: 40 });
    expect(onOpenPluginMenu).toHaveBeenCalledWith('p1', { x: 30, y: 40 });
  });

  it('renders the status dot with the matching tone class', () => {
    renderTree({ plugins: [plugin({ id: 'p1', name: '插件一', status: 'enabled' })] });
    const li = treeRow('插件一').closest('li') as HTMLElement;
    expect(li.querySelector('.adl-plugin-tree__status.is-ok')).not.toBeNull();
  });

  it('renders a removed builtin with a neutral dot and no dnd anchor', () => {
    renderTree({
      plugins: [plugin({ id: 'p1', name: '插件一' })],
      handlers: {
        removedBuiltins: [{ id: 'adlo.builtin.translate', name: '翻译', version: '0.1.0' }],
      },
    });

    const li = treeRow('翻译').closest('li') as HTMLElement;
    expect(li.querySelector('.adl-plugin-tree__status.is-removed')).not.toBeNull();
    // 墓碑不参与拖拽：行上不应有 `data-plugin-dnd` 锚点。
    expect(treeRow('翻译').getAttribute('data-plugin-dnd')).toBeNull();
    // 也不提供「更多操作」（生命周期菜单对已卸载插件没有意义）。
    expect(within(li).queryByRole('button', { name: '插件操作' })).toBeNull();
  });

  it('shows the empty hint inside an expanded empty category, not above the tree', () => {
    renderTree({ plugins: [], handlers: { emptyHint: '暂无插件' } });

    const hint = screen.getByText('暂无插件');
    // 提示必须在段包装内部（与段头同级），而不是树容器最前面。
    const entry = hint.closest('.adl-multitree-entry');
    expect(entry).not.toBeNull();
    expect(entry?.querySelector('.adl-multitree-entry__header')).not.toBeNull();
    expect(document.querySelector('.adl-plugin-tree > .adl-plugin-tree__empty-hint')).toBeNull();
  });

  it('hides the empty hint when the empty category is collapsed', () => {
    renderTree({ plugins: [], expanded: { default: false }, handlers: { emptyHint: '暂无插件' } });

    expect(screen.queryByText('暂无插件')).toBeNull();
  });
});
