import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import { useAppStore } from '@stores/slicedStore';
import { TCopyProvider } from '@i18n/TCopyContext';
import { zhCN } from '@i18n/zh-CN';
import { PluginsPanel } from './PluginsPanel';

function pluginFixture(overrides: Partial<PluginSummary> = {}): PluginSummary {
  return {
    id: 'dev.example.demo',
    name: '演示插件',
    version: '1.0.0',
    status: 'disabled',
    consented: false,
    builtin: false,
    grants: [],
    capabilities: ['panel.ui', 'plugin.storage'],
    origins: ['http://localhost:5173/*'],
    panelEntry: 'panel/index.html',
    icon: null,
    installDir: 'C:/plugins/dev.example.demo',
    installedAt: '2026-12-03T00:00:00Z',
    ...overrides,
  };
}

interface BridgeCalls {
  list: ReturnType<typeof vi.fn>;
  setStatus: ReturnType<typeof vi.fn>;
  recordConsent: ReturnType<typeof vi.fn>;
  setGrants: ReturnType<typeof vi.fn>;
  reconsent: ReturnType<typeof vi.fn>;
  clearStorage: ReturnType<typeof vi.fn>;
  uninstall: ReturnType<typeof vi.fn>;
  revealInFileManager: ReturnType<typeof vi.fn>;
  openExternal: ReturnType<typeof vi.fn>;
  localSpecDoc: ReturnType<typeof vi.fn>;
  listBuiltin: ReturnType<typeof vi.fn>;
  restore: ReturnType<typeof vi.fn>;
}

/**
 * `unsupported` 模拟桥接层的环境能力判定：桌面传空（全可用），
 * 浏览器传 `browser.contentScript` 不可用——与 httpBridge 同源。
 */
function stubBridge(
  plugins: PluginSummary[],
  unsupported: Record<string, 'NOT_SUPPORTED_IN_BROWSER'> = {},
  importedPath: string | undefined = undefined,
): BridgeCalls {
  const calls: BridgeCalls = {
    list: vi.fn(async () => ({ ok: true, data: plugins })),
    setStatus: vi.fn(async () => ({ ok: true, data: plugins[0] })),
    recordConsent: vi.fn(async () => ({ ok: true, data: plugins[0] })),
    setGrants: vi.fn(async () => ({ ok: true, data: plugins[0] })),
    reconsent: vi.fn(async () => ({ ok: true, data: plugins[0] })),
    clearStorage: vi.fn(async () => ({ ok: true, data: 3 })),
    uninstall: vi.fn(async () => ({ ok: true, data: undefined })),
    revealInFileManager: vi.fn(async () => ({ ok: true, data: true })),
    openExternal: vi.fn(async () => undefined),
    localSpecDoc: vi.fn(async () => ({
      ok: true as const,
      data: 'C:/data/docs/plugin-spec/SPEC.md',
    })),
    listBuiltin: vi.fn(async () => ({ ok: true, data: [] })),
    restore: vi.fn(async () => ({ ok: true, data: plugins[0] })),
  };
  (window as unknown as { digitalLife: unknown }).digitalLife = {
    plugin: {
      list: calls.list,
      importFolder: vi.fn(async () => ({
        ok: true,
        data: pluginFixture({ id: 'dev.example.new' }),
      })),
      setStatus: calls.setStatus,
      recordConsent: calls.recordConsent,
      setGrants: calls.setGrants,
      reconsent: calls.reconsent,
      clearStorage: calls.clearStorage,
      uninstall: calls.uninstall,
      capabilityUnsupportedReason: vi.fn((id: string) => unsupported[id] ?? null),
      panelUrl: vi.fn((id: string, entry: string) => `plugin://${id}/${entry}`),
      localSpecDoc: calls.localSpecDoc,
      listBuiltin: calls.listBuiltin,
      restore: calls.restore,
    },
    workspace: {
      pickDirectory: vi.fn(async () => ({ ok: true, data: importedPath })),
      revealInFileManager: calls.revealInFileManager,
    },
    window: { openExternal: calls.openExternal },
  };
  return calls;
}

function renderPanel(mode: 'tree' | 'list' | 'search' = 'list') {
  useAppStore.setState({ pluginsNavigatorMode: mode });
  render(
    <TCopyProvider t={zhCN} locale="zh-CN">
      <PluginsPanel />
    </TCopyProvider>,
  );
}

afterEach(() => {
  useAppStore.setState({
    plugins: [],
    pluginsLoading: false,
    pluginToolbarVisible: {},
    pluginBuiltins: [],
    isTauri: true,
    pluginsNavigatorMode: 'tree',
    pluginCategories: [],
    pluginCategoryByPlugin: {},
    pluginCategoryExpanded: {},
    pluginCategoryOrder: {},
    pluginStatusFilter: new Set(),
    pluginSearchQuery: '',
    selectedPluginCategoryId: null,
    navigatorCollapsedByTool: {
      files: false,
      changes: false,
      browser: false,
      terminal: false,
      plugins: false,
      settings: false,
    },
    // 每次用例重置导航上下文：部分用例会前置改写这两项以摆脱默认值，
    // 不复位会让断言依赖执行顺序。
    activeRightTool: 'files',
    rightCollapsed: false,
  });
});

describe('PluginsPanel', () => {
  it('renders a registered plugin with its category path in list mode', async () => {
    stubBridge([pluginFixture()]);

    renderPanel();

    expect(await screen.findByText('演示插件')).toBeInTheDocument();
    // 列表模式展示插件名称 + 所属分类路径（未归属 → 默认分类）。
    expect(screen.getByText('默认分类')).toBeInTheDocument();
  });

  it('shows the empty hint after loading with no plugins', async () => {
    stubBridge([]);

    renderPanel();

    expect(await screen.findByText(/还没有插件/)).toBeInTheDocument();
  });

  it('disables the import entry in browser mode and explains why', async () => {
    stubBridge([]);
    useAppStore.setState({ isTauri: false });

    renderPanel('tree');

    const importButton = screen.getByRole('button', { name: '导入插件' });
    expect(importButton).toBeDisabled();
    expect(importButton).toHaveAttribute('title', expect.stringContaining('桌面端'));
  });

  it('asks for consent before enabling and records the accepted capabilities', async () => {
    const calls = stubBridge([pluginFixture()]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
    fireEvent.click(screen.getByRole('button', { name: '启用' }));

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('启用前确认授权');
    expect(dialog).toHaveTextContent('http://localhost:5173/*');

    fireEvent.click(screen.getByRole('button', { name: '确认授权' }));

    await waitFor(() => expect(calls.recordConsent).toHaveBeenCalledTimes(1));
    expect(calls.recordConsent).toHaveBeenCalledWith('dev.example.demo', [
      'panel.ui',
      'plugin.storage',
    ]);
    await waitFor(() =>
      expect(calls.setStatus).toHaveBeenCalledWith('dev.example.demo', 'enabled'),
    );
  });

  it('cancelling consent leaves the plugin disabled', async () => {
    const calls = stubBridge([pluginFixture()]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
    fireEvent.click(screen.getByRole('button', { name: '启用' }));
    fireEvent.click(await screen.findByRole('button', { name: '取消' }));

    expect(calls.recordConsent).not.toHaveBeenCalled();
    expect(calls.setStatus).not.toHaveBeenCalled();
  });

  it('revokes a granted capability by unchecking it', async () => {
    const calls = stubBridge([
      pluginFixture({ consented: true, status: 'enabled', grants: ['panel.ui', 'plugin.storage'] }),
    ]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
    fireEvent.click(await screen.findByRole('switch', { name: 'plugin.storage' }));

    await waitFor(() =>
      expect(calls.setGrants).toHaveBeenCalledWith('dev.example.demo', ['panel.ui']),
    );
  });

  it('mounts the sandbox only while the panel is active', async () => {
    stubBridge([
      pluginFixture({
        consented: true,
        status: 'enabled',
        grants: ['panel.ui'],
        panelEntry: 'panel/index.html',
      }),
    ]);

    const { rerender } = render(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <PluginsPanel active />
      </TCopyProvider>,
    );
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));
    expect(document.querySelector('iframe[title="演示插件"]')).not.toBeNull();

    rerender(
      <TCopyProvider t={zhCN} locale="zh-CN">
        <PluginsPanel active={false} />
      </TCopyProvider>,
    );
    expect(document.querySelector('iframe[title="演示插件"]')).toBeNull();
  });

  it('marks content-script injection unavailable when the bridge says browser mode', async () => {
    stubBridge(
      [
        pluginFixture({
          capabilities: ['panel.ui', 'browser.contentScript'],
          origins: ['https://example.com/*'],
        }),
      ],
      { 'browser.contentScript': 'NOT_SUPPORTED_IN_BROWSER' },
    );

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));

    const detail = await screen.findByRole('region', { name: '插件详情' });
    // 注入被标为不可用并给出原因；面板 UI 仍标为可用。
    expect(detail).toHaveTextContent('本环境不可用（浏览器模式不支持网页注入');
    const panelRow = screen.getByRole('switch', { name: 'panel.ui' }).closest('div');
    expect(panelRow).toHaveTextContent('本环境可用');
  });

  it('shows every capability as available when the bridge reports desktop support', async () => {
    stubBridge([pluginFixture({ capabilities: ['panel.ui', 'browser.contentScript'] })]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));

    const detail = await screen.findByRole('region', { name: '插件详情' });
    expect(detail).not.toHaveTextContent('本环境不可用');
    expect(detail).toHaveTextContent('本环境可用');
  });

  it('surfaces unavailability inside the consent dialog too', async () => {
    stubBridge(
      [
        pluginFixture({
          capabilities: ['panel.ui', 'browser.contentScript'],
          origins: ['https://example.com/*'],
        }),
      ],
      { 'browser.contentScript': 'NOT_SUPPORTED_IN_BROWSER' },
    );

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
    fireEvent.click(screen.getByRole('button', { name: '启用' }));

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('browser.contentScript');
    expect(dialog).toHaveTextContent('本环境不可用（浏览器模式不支持网页注入');
  });

  it('toolbar first row keeps only navigator toggle and more-actions', async () => {
    stubBridge([pluginFixture()]);

    renderPanel();
    await screen.findByText('演示插件');

    const toolbar = document.querySelector('.adl-tool-context--plugins') as HTMLElement;
    const buttons = toolbar.querySelectorAll('button');
    // 第一行仅两个按钮：导航折叠 + 更多操作。
    expect(buttons).toHaveLength(2);
    expect(toolbar.querySelector('[aria-label="更多操作"]')).not.toBeNull();
    // 导入/刷新/搜索不在第一行。
    expect(toolbar.querySelector('[aria-label="导入插件"]')).toBeNull();
    expect(toolbar.querySelector('[aria-label="刷新插件列表"]')).toBeNull();
  });

  it('keeps the shared hairline right of the navigator toggle like every other panel', async () => {
    // 回归：文件/变更/浏览器/终端第一行都有 `.adl-tool-context__separator`，
    // 插件面板曾经漏掉。即便右侧暂时没有按钮，分隔语义也要保持一致。
    stubBridge([pluginFixture()]);

    renderPanel();
    await screen.findByText('演示插件');

    const toolbar = document.querySelector('.adl-tool-context--plugins') as HTMLElement;
    const toggle = toolbar.querySelector('[aria-label="右侧面板-切换左侧边栏"]');
    expect(toggle).not.toBeNull();
    // TooltipSimple 会把按钮包一层 `.tooltip-trigger`，分隔线紧跟在该包裹之后。
    const trigger = toggle?.closest('.tooltip-trigger');
    expect(trigger?.nextElementSibling).toHaveClass('adl-tool-context__separator');
  });

  it('shows three mode buttons with an explicit current state', async () => {
    stubBridge([pluginFixture()]);

    renderPanel('tree');
    await screen.findByText('演示插件');

    const tree = screen.getByRole('button', { name: '插件目录' });
    const list = screen.getByRole('button', { name: '插件列表' });
    const search = screen.getByRole('button', { name: '搜索插件' });
    expect(tree).toHaveAttribute('aria-pressed', 'true');
    expect(list).toHaveAttribute('aria-pressed', 'false');
    expect(search).toHaveAttribute('aria-pressed', 'false');
  });

  it('reveals conditional right-side buttons per mode', async () => {
    stubBridge([pluginFixture()]);

    renderPanel('tree');
    await screen.findByText('演示插件');

    // 目录模式：添加插件 + 新建分类。
    expect(screen.getByRole('button', { name: '导入插件' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '新建分类' })).toBeInTheDocument();

    // 列表模式：只显示新建分类。
    fireEvent.click(screen.getByRole('button', { name: '插件列表' }));
    expect(screen.queryByRole('button', { name: '导入插件' })).toBeNull();
    expect(screen.getByRole('button', { name: '新建分类' })).toBeInTheDocument();

    // 搜索模式：不显示任何右侧条件按钮。
    fireEvent.click(screen.getByRole('button', { name: '搜索插件' }));
    expect(screen.queryByRole('button', { name: '导入插件' })).toBeNull();
    expect(screen.queryByRole('button', { name: '新建分类' })).toBeNull();
  });

  it('keeps the search filters and search box visible when the registry is empty', async () => {
    // 回归：空登记表曾把整个搜索模式短路成空态文案，筛选三档与搜索框一起消失。
    // 浏览器面板在零结果时仍渲染筛选区 + 搜索框，这里必须同构。
    stubBridge([]);

    renderPanel('search');

    // 空查询只给引导（不再默认列出全部插件）；空登记表同样走这条引导。
    expect(await screen.findByText('输入关键词搜索插件')).toBeInTheDocument();
    // 三档筛选（多选）常驻，各档计数为 0。
    for (const label of ['启用 0', '停止 0', '禁用 0']) {
      expect(screen.getByRole('button', { name: label })).toBeInTheDocument();
    }
    // 搜索框常驻且可输入。
    const searchbox = screen.getByRole('searchbox', { name: '搜索插件' });
    expect(searchbox).toBeInTheDocument();
    fireEvent.change(searchbox, { target: { value: 'abc' } });
    expect(useAppStore.getState().pluginSearchQuery).toBe('abc');
  });

  it('mounts the resize handle inside the navigator so dragging can find its container', async () => {
    // 回归：useNavigatorResize 用 `event.currentTarget.closest('.adl-tool-navigator')`
    // 定位被拖拽的容器。把手柄挂到 aside 外层时 closest 返回 null（提前 return），
    // 拖动完全无响应且没有任何报错——只有断言 DOM 归属才能锁住。
    stubBridge([pluginFixture()]);

    renderPanel();
    await screen.findByText('演示插件');

    const navigator = document.querySelector('.adl-tool-navigator') as HTMLElement;
    const handle = document.querySelector('.adl-tool-navigator__resize-handle') as HTMLElement;
    expect(handle).not.toBeNull();
    expect(navigator.contains(handle)).toBe(true);
    // 手柄所在节点必须能 closest 回导航列自身。
    expect(handle.closest('.adl-tool-navigator')).toBe(navigator);
  });

  it('unmounts the resize handle together with a collapsed navigator', async () => {
    stubBridge([pluginFixture()]);

    renderPanel();
    await screen.findByText('演示插件');
    expect(document.querySelector('.adl-tool-navigator__resize-handle')).not.toBeNull();

    fireEvent.click(screen.getByRole('button', { name: '右侧面板-切换左侧边栏' }));
    // 导航列整体卸载，手柄不得悬空留在折叠态。
    expect(document.querySelector('.adl-tool-navigator__resize-handle')).toBeNull();
  });

  it('switches the lower area per mode without losing the selected plugin', async () => {
    stubBridge([pluginFixture({ consented: true, status: 'enabled', grants: ['panel.ui'] })]);

    renderPanel('tree');
    fireEvent.click(await screen.findByRole('button', { name: '演示插件' }));
    expect(await screen.findByRole('region', { name: '插件详情' })).toBeInTheDocument();

    // 目录模式：列表内容区带 mode=tree。
    const content = () => document.querySelector('.adl-tool-navigator__content');
    expect(content()).toHaveAttribute('data-mode', 'tree');

    fireEvent.click(screen.getByRole('button', { name: '插件列表' }));
    expect(content()).toHaveAttribute('data-mode', 'list');
    expect(screen.getByRole('region', { name: '插件详情' })).toBeInTheDocument();

    // 搜索模式：下方替换为筛选区 + 搜索输入框 + 结果（无筛选时显示全部）；详情仍在。
    fireEvent.click(screen.getByRole('button', { name: '搜索插件' }));
    expect(content()).toHaveAttribute('data-mode', 'search');
    expect(screen.getByRole('searchbox', { name: '搜索插件' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: '启用 1' })).toBeInTheDocument();
    // 结果本身就是反馈：不再渲染「筛选结果 N 项」提示行。
    expect(screen.queryByText(/筛选结果/)).toBeNull();
    expect(screen.getByRole('region', { name: '插件详情' })).toBeInTheDocument();
  });

  it('collapsing the navigator hides only the sidebar and keeps detail/sandbox', async () => {
    stubBridge([pluginFixture({ consented: true, status: 'enabled', grants: ['panel.ui'] })]);

    renderPanel();
    fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
    expect(await screen.findByRole('region', { name: '插件详情' })).toBeInTheDocument();
    expect(document.querySelector('.adl-tool-navigator')).not.toBeNull();

    fireEvent.click(screen.getByRole('button', { name: '右侧面板-切换左侧边栏' }));

    // 导航侧栏收起，但工具栏、详情与沙箱仍在；面板不是空白。
    expect(document.querySelector('.adl-tool-navigator')).toBeNull();
    expect(document.querySelector('.adl-tool-context--plugins')).not.toBeNull();
    expect(screen.getByRole('region', { name: '插件详情' })).toBeInTheDocument();
    expect(document.querySelector('iframe[title="演示插件"]')).not.toBeNull();
  });

  describe('directory mode tree', () => {
    const nested = () => {
      useAppStore.setState({
        pluginCategories: [
          { id: 'browser-tools', name: '浏览器工具', parent: null },
          { id: 'api-sub', name: '本地 API', parent: 'browser-tools' },
        ],
        pluginCategoryByPlugin: {
          'dev.example.orphan': 'api-sub',
        },
        pluginCategoryExpanded: {},
      });
    };

    it('groups plugins under default and nested categories with the workspace-header markup', async () => {
      stubBridge([
        pluginFixture({ id: 'dev.example.orphan', name: '无归属插件' }),
        pluginFixture({ id: 'dev.example.nested', name: '嵌套插件' }),
      ]);
      useAppStore.setState({
        pluginCategories: [
          { id: 'browser-tools', name: '浏览器工具', parent: null },
          { id: 'api-sub', name: '本地 API', parent: 'browser-tools' },
        ],
        pluginCategoryByPlugin: { 'dev.example.nested': 'api-sub' },
        pluginCategoryExpanded: {},
      });

      renderPanel('tree');

      // 默认分类承接未归属插件；嵌套分类承接已归属插件。
      expect(await screen.findByText('默认分类')).toBeInTheDocument();
      expect(screen.getByText('浏览器工具')).toBeInTheDocument();
      expect(screen.getByText('本地 API')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: '无归属插件' })).toBeInTheDocument();
      expect(screen.getByRole('button', { name: '嵌套插件' })).toBeInTheDocument();

      // 顶层分类 = 段头，与文件面板工作区头同一套 DOM/样式（不再自建吸顶分类头）。
      const topHeader = screen
        .getByText('浏览器工具')
        .closest('.adl-multitree-entry__header') as HTMLElement;
      expect(topHeader).not.toBeNull();
      expect(topHeader.querySelector('.adl-multitree-entry__expand-btn')).not.toBeNull();
      // 嵌套子分类是段内目录行（文件树原语），不是第二套吸顶头。
      const nestedRow = screen.getByText('本地 API').closest('li') as HTMLElement;
      expect(nestedRow.className).toContain('adl-filetree__node--directory');
    });

    it('renders only the category-menu entry on the section header', async () => {
      stubBridge([pluginFixture({ id: 'dev.example.orphan', name: '无归属插件' })]);
      nested();

      renderPanel('tree');
      const defaultHeader = (await screen.findByText('默认分类')).closest(
        '.adl-multitree-entry__header',
      ) as HTMLElement;

      // 悬停只显示「分类操作」；「添加插件到此分类」不再是独立按钮（在菜单里）。
      expect(within(defaultHeader).getByRole('button', { name: '分类操作' })).toBeInTheDocument();
      expect(within(defaultHeader).queryByRole('button', { name: '添加插件到此分类' })).toBeNull();
    });

    it('expands and collapses every category (including nested) via the header toggle', async () => {
      stubBridge([pluginFixture({ id: 'dev.example.orphan', name: '无归属插件' })]);
      nested();

      renderPanel('tree');
      await screen.findByText('默认分类');

      // 全部折叠：段头与段内目录行 aria-expanded 全为 false，插件行不渲染。
      fireEvent.click(screen.getByRole('button', { name: '全部折叠' }));
      for (const header of document.querySelectorAll('.adl-plugin-tree [aria-expanded]')) {
        expect(header).toHaveAttribute('aria-expanded', 'false');
      }
      expect(screen.queryByRole('button', { name: '无归属插件' })).toBeNull();

      // 全部展开：恢复。
      fireEvent.click(screen.getByRole('button', { name: '全部展开' }));
      expect(screen.getByRole('button', { name: '无归属插件' })).toBeInTheDocument();
    });
  });

  describe('category placement (ticket 14)', () => {
    it('creates a top-level category from the dialog when nothing is selected', async () => {
      stubBridge([pluginFixture()]);
      renderPanel('tree');
      await screen.findByText('演示插件');

      fireEvent.click(screen.getByRole('button', { name: '新建分类' }));
      const dialog = await screen.findByRole('dialog', { name: '新建分类' });
      fireEvent.change(within(dialog).getByRole('textbox'), { target: { value: '我的顶层' } });
      fireEvent.click(within(dialog).getByRole('button', { name: '确认' }));

      // 新分类出现且为顶层（无父），并自动选中。
      expect(await screen.findByText('我的顶层')).toBeInTheDocument();
      const created = useAppStore.getState().pluginCategories.find((c) => c.name === '我的顶层');
      expect(created?.parent).toBeNull();
      expect(useAppStore.getState().selectedPluginCategoryId).toBe(created?.id);
    });

    it('creates a nested category under the selected category', async () => {
      stubBridge([pluginFixture({ id: 'dev.example.orphan', name: '无归属插件' })]);
      useAppStore.setState({
        pluginCategories: [{ id: 'tools', name: '工具', parent: null }],
        pluginCategoryByPlugin: {},
        pluginCategoryExpanded: {},
        selectedPluginCategoryId: 'tools',
      });
      renderPanel('tree');
      await screen.findByRole('button', { name: '工具' });

      fireEvent.click(screen.getByRole('button', { name: '新建分类' }));
      const dialog = await screen.findByRole('dialog', { name: '新建分类' });
      fireEvent.change(within(dialog).getByRole('textbox'), { target: { value: '子目录' } });
      fireEvent.click(within(dialog).getByRole('button', { name: '确认' }));

      await screen.findByText('子目录');
      const created = useAppStore.getState().pluginCategories.find((c) => c.name === '子目录');
      expect(created?.parent).toBe('tools');
    });

    it('creates a nested category under the default category', async () => {
      // 回归（用户反馈）：在「默认分类」下新建子分类曾被静默提升成顶层。
      stubBridge([pluginFixture()]);
      useAppStore.setState({ pluginCategories: [], selectedPluginCategoryId: 'default' });
      renderPanel('tree');
      await screen.findByText('演示插件');

      fireEvent.click(screen.getByRole('button', { name: '新建分类' }));
      const dialog = await screen.findByRole('dialog', { name: '新建分类' });
      fireEvent.change(within(dialog).getByRole('textbox'), { target: { value: '默认下' } });
      fireEvent.click(within(dialog).getByRole('button', { name: '确认' }));

      const created = useAppStore.getState().pluginCategories.find((c) => c.name === '默认下');
      expect(created?.parent).toBe('default');
    });

    it('clears the selection when the empty area of the tree is clicked, so the next category is top-level', async () => {
      // 回归（用户反馈）：选中顶层文件夹后无处取消，导致「新建分类」总被当成建子目录。
      stubBridge([pluginFixture()]);
      renderPanel('tree');
      await screen.findByText('演示插件');

      fireEvent.click(screen.getByRole('button', { name: '默认分类' }));
      expect(useAppStore.getState().selectedPluginCategoryId).toBe('default');

      const tree = document.querySelector('.adl-plugin-tree') as HTMLElement;
      fireEvent.click(tree);
      expect(useAppStore.getState().selectedPluginCategoryId).toBeNull();

      fireEvent.click(screen.getByRole('button', { name: '新建分类' }));
      const dialog = await screen.findByRole('dialog', { name: '新建分类' });
      fireEvent.change(within(dialog).getByRole('textbox'), { target: { value: '取消后顶层' } });
      fireEvent.click(within(dialog).getByRole('button', { name: '确认' }));

      const created = useAppStore.getState().pluginCategories.find((c) => c.name === '取消后顶层');
      expect(created?.parent).toBeNull();
    });

    it('always creates a top-level category from list mode without touching the tree selection', async () => {
      // 列表模式看不到分类树：新建落顶层，且不清掉目录模式的选中指示。
      stubBridge([pluginFixture()]);
      useAppStore.setState({
        pluginCategories: [{ id: 'tools', name: '工具', parent: null }],
        pluginCategoryByPlugin: {},
        pluginCategoryExpanded: {},
        selectedPluginCategoryId: 'tools',
      });
      renderPanel('list');
      await screen.findByText('演示插件');

      fireEvent.click(screen.getByRole('button', { name: '新建分类' }));
      const dialog = await screen.findByRole('dialog', { name: '新建分类' });
      fireEvent.change(within(dialog).getByRole('textbox'), { target: { value: '列表顶层' } });
      fireEvent.click(within(dialog).getByRole('button', { name: '确认' }));

      const created = useAppStore.getState().pluginCategories.find((c) => c.name === '列表顶层');
      expect(created?.parent).toBeNull();
    });

    it('imports into the default category when nothing is selected', async () => {
      stubBridge([pluginFixture()], {}, '/picked/plugin');
      renderPanel('tree');
      await screen.findByText('演示插件');

      fireEvent.click(screen.getByRole('button', { name: '导入插件' }));

      // 未选中分类 → 不写归属（缺省即默认分类，避免多写一条记录）。
      await waitFor(() =>
        expect(window.digitalLife.plugin.importFolder).toHaveBeenCalledWith('/picked/plugin'),
      );
      expect(useAppStore.getState().pluginCategoryByPlugin['dev.example.new']).toBeUndefined();
    });

    it('imports into the selected category', async () => {
      stubBridge(
        [pluginFixture({ id: 'dev.example.orphan', name: '无归属插件' })],
        {},
        '/picked/p',
      );
      useAppStore.setState({
        pluginCategories: [{ id: 'tools', name: '工具', parent: null }],
        pluginCategoryByPlugin: {},
        pluginCategoryExpanded: {},
        selectedPluginCategoryId: 'tools',
      });
      renderPanel('tree');
      await screen.findByRole('button', { name: '工具' });

      fireEvent.click(screen.getByRole('button', { name: '导入插件' }));

      await waitFor(() =>
        expect(useAppStore.getState().pluginCategoryByPlugin['dev.example.new']).toBe('tools'),
      );
    });

    it('the per-category "add plugin" entry attributes to that category even with a different selection', async () => {
      // 回归：悬停入口必须用点击的分类归属，而不是读到旧选中值（闭包陷阱）。
      stubBridge(
        [pluginFixture({ id: 'dev.example.orphan', name: '无归属插件' })],
        {},
        '/picked/h',
      );
      useAppStore.setState({
        pluginCategories: [
          { id: 'tools', name: '工具', parent: null },
          { id: 'others', name: '其它', parent: null },
        ],
        // 当前选中「其它」，但点击「工具」的添加按钮。
        pluginCategoryByPlugin: { 'dev.example.orphan': 'tools' },
        pluginCategoryExpanded: { tools: true, others: true },
        selectedPluginCategoryId: 'others',
      });
      renderPanel('tree');
      // 悬停动作只保留「分类操作」；「在此添加插件」在它的菜单里（与悬停入口同源）。
      const header = await screen.findByRole('button', { name: '工具' });
      fireEvent.click(within(header).getByRole('button', { name: '分类操作' }));
      fireEvent.click(await screen.findByRole('menuitem', { name: '在此添加插件' }));

      await waitFor(() =>
        expect(useAppStore.getState().pluginCategoryByPlugin['dev.example.new']).toBe('tools'),
      );
    });

    it('selects a category with keyboard Enter', async () => {
      stubBridge([pluginFixture()]);
      renderPanel('tree');
      const header = await screen.findByRole('button', { name: '默认分类' });
      fireEvent.keyDown(header, { key: 'Enter' });
      expect(useAppStore.getState().selectedPluginCategoryId).toBe('default');
    });
  });

  describe('three-state lifecycle (ticket 15)', () => {
    it('shows the four lifecycle actions in the main content with the current state highlighted', async () => {
      stubBridge([pluginFixture({ consented: true, status: 'stopped', grants: ['panel.ui'] })]);

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));

      const detail = await screen.findByRole('region', { name: '插件详情' });
      // 三态切换在顶部状态行，卸载在档案底部的危险操作条；档案式下两者都常驻。
      for (const label of ['启用', '停止', '禁用', '卸载']) {
        expect(within(detail).getByRole('button', { name: label })).toBeInTheDocument();
      }
      // 当前状态（停止）对应的按钮高亮，其余不高亮。
      expect(within(detail).getByRole('button', { name: '停止' })).toHaveAttribute(
        'aria-pressed',
        'true',
      );
      expect(within(detail).getByRole('button', { name: '启用' })).toHaveAttribute(
        'aria-pressed',
        'false',
      );
      // 运行状态在状态条上表达（点 + 文案），不再另设「当前状态」行。
      expect(detail).toHaveTextContent('停止');
    });

    it('switches between enabled / stopped / disabled from the main content', async () => {
      const calls = stubBridge([
        pluginFixture({ consented: true, status: 'enabled', grants: ['panel.ui'] }),
      ]);

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
      const detail = await screen.findByRole('region', { name: '插件详情' });

      fireEvent.click(within(detail).getByRole('button', { name: '停止' }));
      await waitFor(() =>
        expect(calls.setStatus).toHaveBeenCalledWith('dev.example.demo', 'stopped'),
      );

      fireEvent.click(within(detail).getByRole('button', { name: '禁用' }));
      await waitFor(() =>
        expect(calls.setStatus).toHaveBeenCalledWith('dev.example.demo', 'disabled'),
      );
    });

    it('opens the same lifecycle menu from a plugin row context menu', async () => {
      const calls = stubBridge([pluginFixture({ consented: true, status: 'stopped' })]);

      renderPanel();
      const row = (await screen.findByRole('button', { name: /演示插件/ })).closest(
        '.adl-plugin-flat__row',
      ) as HTMLElement;
      fireEvent.contextMenu(row);

      const menu = await screen.findByRole('menu');
      expect(within(menu).getByRole('menuitem', { name: '启用' })).toBeInTheDocument();
      expect(within(menu).getByRole('menuitem', { name: '卸载' })).toBeInTheDocument();

      fireEvent.click(within(menu).getByRole('menuitem', { name: '禁用' }));
      await waitFor(() =>
        expect(calls.setStatus).toHaveBeenCalledWith('dev.example.demo', 'disabled'),
      );
    });

    describe('plugin surface placeholder', () => {
      it('explains the missing panel instead of blaming the disabled state', async () => {
        // 回归：插件同时「已禁用」且「没有声明 panelEntry」时，旧判定先看 disabled，
        // 于是承诺「启用后显示它自己的界面」——但这类插件并没有界面可显示。
        stubBridge([pluginFixture({ status: 'disabled', panelEntry: null })]);

        renderPanel();
        fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
        const detail = await screen.findByRole('region', { name: '插件详情' });
        const surface = within(detail).getByRole('region', { name: '插件界面' });

        expect(
          within(surface).getByText('这个插件没有提供面板界面，信息见下方详情。'),
        ).toBeInTheDocument();
        expect(within(surface).queryByText('插件已禁用，启用后显示它自己的界面。')).toBeNull();
      });

      it('blames the disabled state when the plugin does declare a panel', async () => {
        stubBridge([pluginFixture({ status: 'disabled', panelEntry: 'panel/index.html' })]);

        renderPanel();
        fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
        const detail = await screen.findByRole('region', { name: '插件详情' });
        const surface = within(detail).getByRole('region', { name: '插件界面' });

        expect(
          within(surface).getByText('插件已禁用，启用后显示它自己的界面。'),
        ).toBeInTheDocument();
      });
    });

    it('opens the lifecycle menu from a tree plugin row too', async () => {
      const calls = stubBridge([pluginFixture({ consented: true, status: 'enabled' })]);
      renderPanel('tree');

      const row = await screen.findByRole('button', { name: '演示插件' });
      fireEvent.contextMenu(row);

      const menu = await screen.findByRole('menu');
      fireEvent.click(within(menu).getByRole('menuitem', { name: '停止' }));
      await waitFor(() =>
        expect(calls.setStatus).toHaveBeenCalledWith('dev.example.demo', 'stopped'),
      );
    });

    it('asks for confirmation before uninstalling and clears the selection afterwards', async () => {
      const calls = stubBridge([pluginFixture({ consented: true, status: 'enabled' })]);

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
      const detail = await screen.findByRole('region', { name: '插件详情' });
      fireEvent.click(within(detail).getByRole('button', { name: '卸载' }));

      const dialog = await screen.findByRole('dialog', { name: '确认卸载' });
      expect(dialog).toHaveTextContent('不可撤销');
      expect(calls.uninstall).not.toHaveBeenCalled();

      fireEvent.click(within(dialog).getByRole('button', { name: '卸载' }));
      await waitFor(() => expect(calls.uninstall).toHaveBeenCalledWith('dev.example.demo'));
    });

    it('re-consent clears grants and disables the plugin after confirmation', async () => {
      const calls = stubBridge([
        pluginFixture({ consented: true, status: 'enabled', grants: ['panel.ui'] }),
      ]);

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
      const detail = await screen.findByRole('region', { name: '插件详情' });
      fireEvent.click(within(detail).getByRole('button', { name: '重新确认权限' }));

      const dialog = await screen.findByRole('dialog', { name: '重新确认权限' });
      expect(dialog).toHaveTextContent('清空该插件的授权记录');
      fireEvent.click(within(dialog).getByRole('button', { name: '重新确认权限' }));

      await waitFor(() => expect(calls.reconsent).toHaveBeenCalledWith('dev.example.demo'));
    });

    it('enabling an unconsented plugin still asks for consent first', async () => {
      const calls = stubBridge([pluginFixture({ consented: false })]);

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
      // 生命周期按钮在常驻状态条上（不需要展开抽屉）。
      fireEvent.click(await screen.findByRole('button', { name: '启用' }));

      const dialog = await screen.findByRole('dialog', { name: '启用前确认授权' });
      fireEvent.click(within(dialog).getByRole('button', { name: '确认授权' }));

      await waitFor(() =>
        expect(calls.setStatus).toHaveBeenCalledWith('dev.example.demo', 'enabled'),
      );
    });
  });

  describe('browser toolbar section', () => {
    it('toggles one host without touching the other', async () => {
      const calls = stubBridge([pluginFixture({ status: 'enabled', consented: true })]);
      renderPanel();

      await waitFor(() => expect(calls.list).toHaveBeenCalled());
      // 列表行的可访问名含分类 / 状态 / 授权后缀，复用既有用例的正则写法。
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));

      // 先开 panel：若 panel 开关误写 center，此时 center 仍为 false，断言立即暴露。
      fireEvent.click(screen.getByRole('switch', { name: /右侧浏览器面板/ }));

      const afterPanelOnly = useAppStore.getState().pluginToolbarVisible[pluginFixture().id];
      expect(afterPanelOnly.center).toBe(false);
      expect(afterPanelOnly.panel).toBe(true);

      fireEvent.click(screen.getByRole('switch', { name: /中间区/ })); // glossary-allow: 用户指定文案

      const afterBoth = useAppStore.getState().pluginToolbarVisible[pluginFixture().id];
      expect(afterBoth.center).toBe(true);
      expect(afterBoth.panel).toBe(true);

      // 再把 center 关回去：若某个开关写错宿主，最终态会偏离 { center: false, panel: true }。
      fireEvent.click(screen.getByRole('switch', { name: /中间区/ })); // glossary-allow: 用户指定文案

      const afterCenterOff = useAppStore.getState().pluginToolbarVisible[pluginFixture().id];
      expect(afterCenterOff.center).toBe(false);
      expect(afterCenterOff.panel).toBe(true);
    });

    it('does not show any activation control inside the panel', async () => {
      stubBridge([pluginFixture({ status: 'enabled', consented: true })]);
      renderPanel();
      await waitFor(() => expect(screen.getByText('演示插件')).toBeInTheDocument());

      // 必须先选中插件：PluginDetail 只在选中后挂载，否则断言扫的是空区域。
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));
      const detail = await screen.findByRole('region', { name: '插件详情' });

      expect(within(detail).queryByText(/已激活/)).toBeNull();
      expect(within(detail).queryByText(/未激活/)).toBeNull();
      // 文案 grep 抓不到 aria-label：按可访问名再查一遍按钮与开关。
      expect(within(detail).queryByRole('button', { name: /激活|activate/i })).toBeNull();
      expect(within(detail).queryByRole('switch', { name: /激活|activate/i })).toBeNull();
    });

    it('offers restore for a dismissed builtin plugin', async () => {
      const calls = stubBridge([]);
      calls.listBuiltin.mockResolvedValue({
        ok: true,
        data: [
          {
            id: 'adlo.builtin.translate',
            name: '翻译',
            version: '0.1.0',
            installed: false,
            dismissed: true,
          },
        ],
      });
      renderPanel();

      const restoreButton = await screen.findByRole('button', { name: /恢复/ });
      expect(restoreButton).toBeInTheDocument();

      // 二次确认后才真正调用桥接，且确认后清空待办。
      fireEvent.click(restoreButton);
      const dialog = await screen.findByRole('dialog', { name: '恢复内置插件' });
      fireEvent.click(within(dialog).getByRole('button', { name: '恢复' }));

      await waitFor(() => expect(calls.restore).toHaveBeenCalledWith('adlo.builtin.translate'));
    });
  });

  describe('category menu and cascade delete (ticket 16)', () => {
    const nested = () => {
      useAppStore.setState({
        pluginCategories: [
          { id: 'tools', name: '工具', parent: null },
          { id: 'api', name: '接口', parent: 'tools' },
        ],
        pluginCategoryByPlugin: { 'dev.example.orphan': 'api' },
        pluginCategoryExpanded: {},
        pluginCategoryOrder: { api: ['dev.example.orphan'] },
      });
    };

    it('offers a delete entry with an explanation hint on the category menu', async () => {
      stubBridge([pluginFixture({ id: 'dev.example.orphan', name: '嵌套插件' })]);
      nested();
      renderPanel('tree');

      const header = await screen.findByRole('button', { name: '工具' });
      fireEvent.contextMenu(header);

      const menu = await screen.findByRole('menu');
      const deleteItem = within(menu).getByRole('menuitem', { name: /删除分类/ });
      expect(deleteItem).toBeInTheDocument();
      // `!` 说明卡入口：悬停展示删除范围（嵌套子目录一并删除、插件移入默认分类、不可撤销）。
      expect(deleteItem.querySelector('.adl-menu-item__hint')).not.toBeNull();
    });

    it('does not delete anything when the confirmation is cancelled', async () => {
      stubBridge([pluginFixture({ id: 'dev.example.orphan', name: '嵌套插件' })]);
      nested();
      renderPanel('tree');

      fireEvent.contextMenu(await screen.findByRole('button', { name: '工具' }));
      fireEvent.click(await screen.findByRole('menuitem', { name: /删除分类/ }));

      const dialog = await screen.findByRole('dialog', { name: '确认删除分类' });
      expect(dialog).toHaveTextContent('嵌套子目录');
      fireEvent.click(within(dialog).getByRole('button', { name: '取消' }));

      expect(useAppStore.getState().pluginCategories).toHaveLength(2);
    });

    it('deletes nested categories and moves their plugins to the default category', async () => {
      stubBridge([pluginFixture({ id: 'dev.example.orphan', name: '嵌套插件' })]);
      nested();
      renderPanel('tree');

      fireEvent.contextMenu(await screen.findByRole('button', { name: '工具' }));
      fireEvent.click(await screen.findByRole('menuitem', { name: /删除分类/ }));
      const dialog = await screen.findByRole('dialog', { name: '确认删除分类' });
      fireEvent.click(within(dialog).getByRole('button', { name: '删除分类' }));

      // 两个分类一起消失。
      await waitFor(() => expect(useAppStore.getState().pluginCategories).toEqual([]));
      expect(screen.queryByRole('button', { name: '工具' })).toBeNull();
      expect(screen.queryByText('接口')).toBeNull();

      // 插件仍在登记表里，黄归属清空后回落默认分类。
      expect(useAppStore.getState().pluginCategoryByPlugin).toEqual({});
      const defaultSection = screen
        .getByText('默认分类')
        .closest('.adl-multitree-entry') as HTMLElement;
      expect(within(defaultSection).getByRole('button', { name: '嵌套插件' })).toBeInTheDocument();
    });

    it('disables rename and delete for the default category', async () => {
      stubBridge([pluginFixture()]);
      renderPanel('tree');

      fireEvent.contextMenu(await screen.findByRole('button', { name: '默认分类' }));
      const menu = await screen.findByRole('menu');
      expect(within(menu).getByRole('menuitem', { name: '重命名' })).toBeDisabled();
      expect(within(menu).getByRole('menuitem', { name: /删除分类/ })).toBeDisabled();
    });

    it('renames a category through the shared naming dialog', async () => {
      stubBridge([pluginFixture({ id: 'dev.example.orphan', name: '嵌套插件' })]);
      nested();
      renderPanel('tree');

      // 嵌套子分类是段内目录行（文件树原语），右键打开的是同一份分类菜单。
      const apiRow = await screen.findByText('接口');
      fireEvent.contextMenu(apiRow.closest('.adl-filetree__row') as HTMLElement);
      fireEvent.click(await screen.findByRole('menuitem', { name: '重命名' }));

      const dialog = await screen.findByRole('dialog', { name: '重命名' });
      const input = within(dialog).getByRole('textbox');
      expect(input).toHaveValue('接口');
      fireEvent.change(input, { target: { value: '本地接口' } });
      fireEvent.click(within(dialog).getByRole('button', { name: '确认' }));

      expect(await screen.findByText('本地接口')).toBeInTheDocument();
    });
  });

  describe('leftover entries (icon / clear data / more actions / subcategory)', () => {
    it('shows the plugin icon when declared and falls back to the domain icon on load failure', async () => {
      stubBridge([
        pluginFixture({ icon: 'assets/icon.png', installDir: 'C:/plugins/dev.example.demo' }),
      ]);
      renderPanel();

      const row = (await screen.findByRole('button', { name: /演示插件/ })).closest(
        '.adl-filetree__row',
      ) as HTMLElement;
      // Logo 是行内与标签并列的元素（与书签 favicon 同位置），不在标签按钮内部。
      const logo = row.querySelector('.adl-plugin-list__logo img') as HTMLImageElement | null;
      expect(logo).not.toBeNull();
      expect(logo?.getAttribute('src')).toBe('plugin://dev.example.demo/assets/icon.png');

      // 加载失败 → 组件回落域图标（img 消失）。
      fireEvent.error(logo as HTMLImageElement);
      const fallback = screen
        .getByRole('button', { name: /演示插件/ })
        .closest('.adl-filetree__row')!
        .querySelector('.adl-plugin-list__logo');
      expect(fallback?.querySelector('img')).toBeNull();
      expect(fallback?.querySelector('svg')).not.toBeNull();
    });

    it('clears plugin data only after confirmation and keeps the plugin listed', async () => {
      const calls = stubBridge([pluginFixture({ consented: true, status: 'enabled' })]);

      renderPanel();
      const row = (await screen.findByRole('button', { name: /演示插件/ })).closest(
        '.adl-plugin-flat__row',
      ) as HTMLElement;
      fireEvent.contextMenu(row);
      fireEvent.click(await screen.findByRole('menuitem', { name: /清空本插件数据/ }));

      const dialog = await screen.findByRole('dialog', { name: '确认清空插件数据' });
      expect(dialog).toHaveTextContent('不可撤销');
      expect(calls.clearStorage).not.toHaveBeenCalled();

      fireEvent.click(within(dialog).getByRole('button', { name: '清空本插件数据' }));
      await waitFor(() => expect(calls.clearStorage).toHaveBeenCalledWith('dev.example.demo'));
      // 清空数据不是卸载：插件仍在列表里。
      expect(screen.getByRole('button', { name: /演示插件/ })).toBeInTheDocument();
    });

    it('opens the selected plugin folder from the toolbar more-actions', async () => {
      const calls = stubBridge([
        pluginFixture({ installDir: 'C:/plugins/dev.example.demo' }),
        pluginFixture({
          id: 'dev.example.other',
          name: '其它插件',
          installDir: 'C:/plugins/other',
        }),
      ]);

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /其它插件/ }));
      fireEvent.click(screen.getAllByRole('button', { name: '更多操作' })[0]);

      const menu = await screen.findByRole('menu');
      fireEvent.click(within(menu).getByRole('menuitem', { name: '打开选中插件目录' }));

      // 打开的是当前选中插件的副本目录。
      await waitFor(() =>
        expect(calls.revealInFileManager).toHaveBeenCalledWith('C:/plugins/other'),
      );
    });

    it('disables opening a plugin folder while nothing is selected', async () => {
      // 回归：曾用 `selected ?? plugins[0]`，未选中时会静默打开列表第一个插件的目录，
      // 而按钮上没有任何目标提示。现在无选中即禁用，不猜目标。
      stubBridge([pluginFixture({ installDir: 'C:/plugins/dev.example.demo' })]);

      renderPanel();
      await screen.findByText('演示插件');
      fireEvent.click(screen.getAllByRole('button', { name: '更多操作' })[0]);

      const menu = await screen.findByRole('menu');
      expect(within(menu).getByRole('menuitem', { name: '打开选中插件目录' })).toBeDisabled();
    });

    it('opens the local plugin spec in the right file panel instead of an external link', async () => {
      const calls = stubBridge([pluginFixture()]);
      calls.localSpecDoc.mockResolvedValue({
        ok: true,
        data: 'C:/data/docs/plugin-spec/SPEC.md',
      });
      const openFileOutsideWorkspaces = vi.fn(async () => true);
      // 前置：停在插件面板，且右侧面板处于折叠态。两者初值都不是这样，
      // 不先置位的话「切到 files」「展开面板」两条断言都恒真（空转）。
      useAppStore.setState({
        openFileOutsideWorkspaces,
        activeRightTool: 'plugins',
        rightCollapsed: true,
      });

      renderPanel();
      await screen.findByText('演示插件');
      fireEvent.click(screen.getAllByRole('button', { name: '更多操作' })[0]);
      fireEvent.click(
        within(await screen.findByRole('menu')).getByRole('menuitem', { name: '打开插件开发文档' }),
      );

      // 不再外链仓库；改为在右侧文件面板打开宿主本地副本。
      await waitFor(() => expect(calls.localSpecDoc).toHaveBeenCalledTimes(1));
      await waitFor(() =>
        expect(openFileOutsideWorkspaces).toHaveBeenCalledWith('C:/data/docs/plugin-spec/SPEC.md'),
      );
      expect(calls.openExternal).not.toHaveBeenCalled();
      // 必须在右侧「文件」面板可见：只发起打开而不切面板会让用户觉得「点了没反应」。
      await waitFor(() => expect(useAppStore.getState().activeRightTool).toBe('files'));
      // navigateRightTool 同时展开右侧面板，折叠态下切换才不会「切了但看不见」。
      expect(useAppStore.getState().rightCollapsed).toBe(false);
    });

    it('explains that the plugin spec needs the desktop app in browser mode', async () => {
      const calls = stubBridge([pluginFixture()]);
      calls.localSpecDoc.mockResolvedValue({
        ok: false,
        error: {
          code: 'NOT_SUPPORTED',
          message: '[httpBridge] browser mode has no local plugin spec file',
        },
      });
      const openFileOutsideWorkspaces = vi.fn(async () => true);
      useAppStore.setState({ openFileOutsideWorkspaces });

      renderPanel();
      await screen.findByText('演示插件');
      fireEvent.click(screen.getAllByRole('button', { name: '更多操作' })[0]);
      fireEvent.click(
        within(await screen.findByRole('menu')).getByRole('menuitem', { name: '打开插件开发文档' }),
      );

      await waitFor(() => expect(calls.localSpecDoc).toHaveBeenCalledTimes(1));
      // 不伪造成功：给出明确的桌面端提示，且不尝试打开任何文件。
      expect(await screen.findByText(/请用桌面端打开插件开发文档/)).toBeInTheDocument();
      expect(openFileOutsideWorkspaces).not.toHaveBeenCalled();
    });

    it('creates a subcategory under the category whose menu was opened', async () => {
      stubBridge([pluginFixture({ id: 'dev.example.orphan', name: '无归属插件' })]);
      useAppStore.setState({
        pluginCategories: [
          { id: 'tools', name: '工具', parent: null },
          { id: 'other', name: '其它', parent: null },
        ],
        pluginCategoryByPlugin: { 'dev.example.orphan': 'tools' },
        pluginCategoryExpanded: {},
        selectedPluginCategoryId: 'other',
      });
      renderPanel('tree');

      fireEvent.contextMenu(await screen.findByRole('button', { name: '工具' }));
      fireEvent.click(await screen.findByRole('menuitem', { name: '新建子分类' }));

      const dialog = await screen.findByRole('dialog', { name: '新建分类' });
      fireEvent.change(within(dialog).getByRole('textbox'), { target: { value: '工具子层' } });
      fireEvent.click(within(dialog).getByRole('button', { name: '确认' }));

      await waitFor(() => {
        const created = useAppStore
          .getState()
          .pluginCategories.find((category) => category.name === '工具子层');
        // 归属以被点开菜单的分类为准，而不是旧的选中值。
        expect(created?.parent).toBe('tools');
      });
    });
  });

  describe('main-content summary (ticket 17)', () => {
    it('folds category, security note, version and origins into the details section', async () => {
      stubBridge([
        pluginFixture({
          consented: true,
          status: 'enabled',
          grants: ['panel.ui'],
          origins: ['https://example.com/*'],
        }),
      ]);
      useAppStore.setState({
        pluginCategories: [{ id: 'tools', name: '工具', parent: null }],
        pluginCategoryByPlugin: { 'dev.example.demo': 'tools' },
      });

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));

      // 档案式：所有分组常驻，无需展开。
      const summary = await screen.findByRole('region', { name: '摘要' });
      expect(summary).toHaveTextContent('所属分类');
      expect(summary).toHaveTextContent('工具');
      expect(summary).toHaveTextContent('安全说明');
      expect(summary).toHaveTextContent('不受信任，按插件隔离');
      expect(summary).toHaveTextContent('版本');
      expect(summary).toHaveTextContent('v1.0.0');
      expect(summary).toHaveTextContent('https://example.com/*');
      // 插件不分区：摘要里不再出现「浏览器域 / 终端域 / 应用域」或出厂标识。
      expect(summary).not.toHaveTextContent('浏览器域');
      expect(summary).not.toHaveTextContent('出厂授权');
      // 运行状态只在顶部状态行表达一次，摘要里不再重复。
      expect(within(summary).queryByText('运行状态')).toBeNull();
    });

    it('declares no origins when the plugin has none', async () => {
      stubBridge([pluginFixture({ consented: false, grants: [], origins: [] })]);

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /演示插件/ }));

      const summary = await screen.findByRole('region', { name: '摘要' });
      expect(summary).toHaveTextContent('未声明网页注入范围');
    });

    it('refreshes the archive when another plugin is selected', async () => {
      stubBridge([
        pluginFixture({ id: 'dev.example.a', name: '第一个插件', status: 'enabled' }),
        pluginFixture({ id: 'dev.example.b', name: '第二个插件', status: 'disabled' }),
      ]);

      renderPanel();
      fireEvent.click(await screen.findByRole('button', { name: /第一个插件/ }));
      expect(screen.getByRole('region', { name: '插件详情' })).toHaveTextContent('第一个插件');

      fireEvent.click(screen.getByRole('button', { name: /第二个插件/ }));
      const detail = await screen.findByRole('region', { name: '插件详情' });
      expect(detail).toHaveTextContent('第二个插件');
      expect(screen.getByRole('region', { name: '摘要' })).toHaveTextContent('默认分类');
    });
  });
});
