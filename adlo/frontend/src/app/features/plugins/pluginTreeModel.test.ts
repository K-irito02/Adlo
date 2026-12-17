import { describe, expect, it } from 'vitest';
import type { BuiltinPluginEntry, PluginSummary } from '@shared/ipc/plugin';
import { categoryNodeKey, pluginNodeKey } from '@stores/slices/pluginCategoryOrder';
import {
  buildPluginListGroups,
  buildPluginSections,
  buildPluginTree,
  filterPluginSearchResults,
  pluginCategoryPath,
  pluginStatusCounts,
  pluginStatusPresentation,
  removedBuiltinDisplay,
  restorableRemovedBuiltins,
  type PluginStatusLabels,
} from './pluginTreeModel';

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

function build(overrides: Partial<Parameters<typeof buildPluginTree>[0]> = {}) {
  return buildPluginTree({
    categories: [],
    plugins: [],
    categoryByPlugin: {},
    categoryOrder: {},
    defaultCategoryName: '默认分类',
    ...overrides,
  });
}

describe('buildPluginTree', () => {
  it('puts the default category first and keeps it even when empty', () => {
    const tree = build({
      categories: [{ id: 'c1', name: '本地 API', parent: null }],
      plugins: [plugin({ id: 'p1' }), plugin({ id: 'p2' })],
      categoryByPlugin: { p2: 'c1' },
    });
    expect(tree.map((node) => node.name)).toEqual(['默认分类', '本地 API']);
    expect(tree[0].children.map((node) => node.path)).toEqual(['plugin:p1']);
    expect(tree[0].pluginCount).toBe(1);
    expect(tree[1].pluginCount).toBe(1);
  });

  it('nests child categories under their parent', () => {
    const tree = build({
      categories: [
        { id: 'parent', name: '浏览器工具', parent: null },
        { id: 'child', name: '本地 API', parent: 'parent' },
      ],
      plugins: [plugin({ id: 'p1' })],
      categoryByPlugin: { p1: 'child' },
    });
    const parent = tree.find((node) => node.categoryId === 'parent')!;
    const childDir = parent.children.find((node) => node.nodeType === 'category')!;
    expect(childDir.name).toBe('本地 API');
    expect(childDir.children.map((node) => node.path)).toEqual(['plugin:p1']);
    // 父分类自身无直接插件，计数为 0（与既有树一致）。
    expect(parent.pluginCount).toBe(0);
  });

  it('falls an unknown or dangling assignment back to the default category', () => {
    const tree = build({
      plugins: [plugin({ id: 'lost', name: '失联插件' })],
      categoryByPlugin: { lost: 'ghost-missing' },
    });
    expect(tree[0].children.map((node) => node.name)).toEqual(['失联插件']);
  });

  it('hoists an orphan category whose parent no longer exists', () => {
    const tree = build({
      categories: [{ id: 'orphan', name: '孤儿', parent: 'gone' }],
      plugins: [plugin({ id: 'p1' })],
      categoryByPlugin: { p1: 'orphan' },
    });
    expect(tree.map((node) => node.name)).toContain('孤儿');
  });

  it('does not loop on a self-parented category', () => {
    const tree = build({
      categories: [{ id: 'self', name: '自环', parent: 'self' }],
      plugins: [plugin({ id: 'p1' })],
      categoryByPlugin: { p1: 'self' },
    });
    expect(JSON.stringify(tree)).not.toContain('自环自环');
    expect(tree.length).toBeLessThan(4);
  });

  it('keeps a category that has neither plugins nor children', () => {
    // 回归（用户反馈）：新建的空目录在选中别的分类后「自动消失」。
    // 分类是用户自建的组织结构，是否为空由用户决定，宿主不得代为隐藏。
    const tree = build({
      categories: [{ id: 'empty', name: '空分类', parent: null }],
      plugins: [plugin()],
    });
    expect(tree.map((node) => node.name)).toEqual(['默认分类', '空分类']);
  });

  it('keeps an empty nested category under its parent', () => {
    const tree = build({
      categories: [{ id: 'child', name: '空子目录', parent: 'default' }],
      plugins: [plugin()],
    });
    const defaultNode = tree.find((node) => node.categoryId === 'default')!;
    expect(defaultNode.children.map((node) => node.name)).toContain('空子目录');
  });

  it('renders subdirectories above plugins at the same level', () => {
    // 与文件面板（后端 kind.cmp 目录优先）、浏览器书签树一致：同级子目录在插件之上。
    const tree = build({
      categories: [{ id: 'child', name: '子目录', parent: 'default' }],
      plugins: [plugin({ id: 'p1', name: '插件一' })],
    });
    const defaultNode = tree.find((node) => node.categoryId === 'default')!;
    expect(defaultNode.children.map((node) => node.nodeType)).toEqual(['category', 'plugin']);
  });

  it('orders plugins inside a category by the explicit order list', () => {
    const tree = build({
      plugins: [plugin({ id: 'a', name: 'A' }), plugin({ id: 'b', name: 'B' })],
      // 同级序列用带前缀的节点键（与拖拽写入的顺序表同一形态）。
      categoryOrder: { default: [pluginNodeKey('b'), pluginNodeKey('a')] },
    });
    expect(tree[0].children.map((node) => node.name)).toEqual(['B', 'A']);
  });

  it('honours a stored order that puts a plugin above a sibling subfolder', () => {
    // 默认是子目录在前，但一次拖拽插入可以把这个顺序反过来（与文件面板一致）。
    const tree = build({
      categories: [{ id: 'child', name: '子目录', parent: 'default' }],
      plugins: [plugin({ id: 'p1', name: '插件一' })],
      categoryOrder: {
        default: [pluginNodeKey('p1'), categoryNodeKey('child')],
      },
    });
    const defaultNode = tree.find((node) => node.categoryId === 'default')!;
    expect(defaultNode.children.map((node) => node.nodeType)).toEqual(['plugin', 'category']);
  });

  it('carries plugin status and version for the row badge', () => {
    const tree = build({
      plugins: [plugin({ id: 'p1', status: 'enabled', version: '2.3.4' })],
    });
    expect(tree[0].children[0]).toMatchObject({
      nodeType: 'plugin',
      status: 'enabled',
      version: '2.3.4',
    });
  });

  it('pins uninstalled builtins to the default category as removed rows', () => {
    const tree = build({
      // 用户自建分类即使存在，墓碑也只回默认分类（用户要求「回到默认分类」）。
      categories: [{ id: 'tools', name: '工具', parent: null }],
      plugins: [plugin({ id: 'p1' })],
      categoryByPlugin: { p1: 'tools' },
      removedBuiltins: [{ id: 'adlo.builtin.translate', name: '翻译', version: '0.1.0' }],
    });

    const defaultCategory = tree[0];
    expect(defaultCategory.categoryId).toBe('default');
    const removed = defaultCategory.children.find(
      (node) => node.pluginId === 'adlo.builtin.translate',
    );
    expect(removed).toMatchObject({ removed: true, nodeType: 'plugin', name: '翻译' });
    // 计数把墓碑算进默认分类，段头右侧数字与实际可见行一致。
    expect(defaultCategory.pluginCount).toBe(1);
    // 其它分类不会重复出现墓碑。
    const tools = tree.find((node) => node.categoryId === 'tools');
    expect(tools?.children.some((node) => node.removed)).toBe(false);
  });
});

function navigationInput(overrides: Partial<Parameters<typeof buildPluginTree>[0]> = {}) {
  return {
    categories: [],
    plugins: [],
    categoryByPlugin: {},
    categoryOrder: {},
    defaultCategoryName: '默认分类',
    ...overrides,
  };
}

const statusLabels: PluginStatusLabels = {
  statusEnabled: '启用',
  statusStopped: '停止',
  statusDisabled: '禁用',
  statusRemoved: '已卸载（内置插件）',
};

describe('plugin navigation view model', () => {
  it('builds tree sections and flat list groups from the same DFS category order', () => {
    const categories = [
      { id: 'b', name: 'B 分类', parent: null },
      { id: 'a', name: 'A 分类', parent: null },
      { id: 'a1', name: 'A 子目录', parent: 'a' },
    ];
    const plugins = [
      plugin({ id: 'pb', name: 'B 插件' }),
      plugin({ id: 'pa1', name: 'A1 插件' }),
      plugin({ id: 'pa', name: 'A 插件' }),
    ];
    const input = navigationInput({
      categories,
      plugins,
      categoryByPlugin: { pb: 'b', pa1: 'a1', pa: 'a' },
    });

    // 树保留空的默认分类；列表跳过空组（默认分类没有成员也不是墓碑）。
    expect(buildPluginSections(input).map((section) => section.name)).toEqual([
      '默认分类',
      'B 分类',
      'A 分类',
    ]);
    expect(buildPluginListGroups(input).map((group) => group.path)).toEqual([
      'B 分类',
      'A 分类',
      'A 分类 / A 子目录',
    ]);
    expect(
      buildPluginListGroups(input).map((group) => group.plugins.map((item) => item.id)),
    ).toEqual([['pb'], ['pa'], ['pa1']]);
  });

  it('orders mixed sibling categories and plugins from categoryOrder in tree and list', () => {
    const categories = [
      { id: 'child', name: '子目录', parent: 'default' },
      { id: 'tools', name: '工具', parent: null },
    ];
    const plugins = [
      plugin({ id: 'p1', name: '插件一' }),
      plugin({ id: 'p2', name: '插件二' }),
      plugin({ id: 'pchild', name: '子插件' }),
    ];
    const input = navigationInput({
      categories,
      plugins,
      categoryByPlugin: { pchild: 'child' },
      categoryOrder: {
        default: [pluginNodeKey('p2'), categoryNodeKey('child'), pluginNodeKey('p1')],
      },
    });

    const defaultSection = buildPluginSections(input).find((section) => section.id === 'default')!;
    expect(defaultSection.nodes.map((node) => node.path)).toEqual([
      'plugin:p2',
      'category:child',
      'plugin:p1',
    ]);
    const groups = buildPluginListGroups(input);
    expect(groups.map((group) => group.categoryId)).toEqual(['default', 'child']);
    expect(groups[0].plugins.map((item) => item.id)).toEqual(['p2', 'p1']);
    expect(groups[1].plugins.map((item) => item.id)).toEqual(['pchild']);
  });

  it('follows stored sibling category order for DFS groups and nested tree rows', () => {
    const categories = [
      { id: 'a', name: 'A', parent: null },
      { id: 'a1', name: 'A1', parent: 'a' },
      { id: 'a2', name: 'A2', parent: 'a' },
    ];
    const plugins = [plugin({ id: 'p1' }), plugin({ id: 'p2' })];
    const input = navigationInput({
      categories,
      plugins,
      categoryByPlugin: { p1: 'a1', p2: 'a2' },
      categoryOrder: { a: [categoryNodeKey('a2'), categoryNodeKey('a1')] },
    });

    const aSection = buildPluginSections(input).find((section) => section.id === 'a')!;
    expect(aSection.nodes.map((node) => node.categoryId)).toEqual(['a2', 'a1']);
    // 列表跳过没有直接插件/墓碑的空分类组（A 只有子分类，因此不单独成组）。
    expect(buildPluginListGroups(input).map((group) => group.categoryId)).toEqual(['a2', 'a1']);
    expect(buildPluginListGroups(input).map((group) => group.path)).toEqual(['A / A2', 'A / A1']);
  });

  it('falls unknown category assignments back to default in tree, groups and paths', () => {
    const categories = [{ id: 'a', name: 'A', parent: null }];
    const plugins = [plugin({ id: 'lost' }), plugin({ id: 'known' })];
    const categoryByPlugin = { lost: 'ghost-missing', known: 'a' };
    const input = navigationInput({ categories, plugins, categoryByPlugin });

    const tree = buildPluginTree(input);
    expect(tree[0].categoryId).toBe('default');
    expect(tree[0].children.map((node) => node.pluginId)).toEqual(['lost']);
    expect(
      tree.find((node) => node.categoryId === 'a')?.children.map((node) => node.pluginId),
    ).toEqual(['known']);
    const groups = buildPluginListGroups(input);
    expect(groups.map((group) => group.categoryId)).toEqual(['default', 'a']);
    expect(groups[0].plugins.map((item) => item.id)).toEqual(['lost']);
    expect(pluginCategoryPath(categories, categoryByPlugin, 'lost', '默认分类')).toBe('默认分类');
    expect(pluginCategoryPath(categories, categoryByPlugin, 'known', '默认分类')).toBe('A');
    expect(pluginCategoryPath(categories, categoryByPlugin, 'unassigned', '默认分类')).toBe(
      '默认分类',
    );
  });

  it('keeps tombstones only in the default category and counts them in tree and list', () => {
    const removedBuiltins = [{ id: 'adlo.builtin.translate', name: '翻译', version: '0.1.0' }];
    const input = navigationInput({
      categories: [{ id: 'tools', name: '工具', parent: null }],
      plugins: [plugin({ id: 'p1' })],
      categoryByPlugin: { p1: 'tools' },
      removedBuiltins,
    });

    const tree = buildPluginTree(input);
    expect(tree[0].pluginCount).toBe(1);
    expect(tree[0].children.find((node) => node.removed)?.pluginId).toBe('adlo.builtin.translate');
    expect(tree.find((node) => node.categoryId === 'tools')?.pluginCount).toBe(1);
    expect(
      tree.find((node) => node.categoryId === 'tools')?.children.some((node) => node.removed),
    ).toBe(false);

    const groups = buildPluginListGroups(input);
    expect(groups.map((group) => group.categoryId)).toEqual(['default', 'tools']);
    // 默认分类没有普通插件；本用例覆盖墓碑让默认分组保留。
    expect(groups[0].plugins).toEqual([]);
    expect(groups[0].removedBuiltins).toEqual(removedBuiltins);
    expect(groups[1].removedBuiltins).toEqual([]);
  });

  it('derives restorable tombstones from the builtin catalog without stale duplicates', () => {
    const builtins: BuiltinPluginEntry[] = [
      { id: 't1', name: '翻译', version: '0.1.0', installed: false, dismissed: true },
      { id: 'installed', name: '仍安装', version: '0.1.0', installed: true, dismissed: true },
      { id: 'current', name: '未卸载', version: '0.1.0', installed: false, dismissed: false },
      { id: 'stale', name: '陈旧墓碑', version: '0.1.0', installed: false, dismissed: true },
    ];

    expect(
      restorableRemovedBuiltins(builtins, [plugin({ id: 'installed' }), plugin({ id: 'stale' })]),
    ).toEqual([{ id: 't1', name: '翻译', version: '0.1.0' }]);
  });

  it('keeps empty categories in tree sections but skips empty list groups unless requested', () => {
    const input = navigationInput({
      categories: [
        { id: 'empty', name: '空分类', parent: null },
        { id: 'empty-nested', name: '空子目录', parent: 'empty' },
      ],
    });

    const sections = buildPluginSections(input);
    expect(sections.map((section) => section.name)).toEqual(['默认分类', '空分类']);
    expect(sections[1].nodes.map((node) => node.categoryId)).toEqual(['empty-nested']);
    expect(sections.map((section) => section.pluginCount)).toEqual([0, 0]);

    expect(buildPluginListGroups(input)).toEqual([]);
    const groups = buildPluginListGroups({ ...input, includeEmptyGroups: true });
    expect(groups.map((group) => group.categoryId)).toEqual(['default', 'empty', 'empty-nested']);
    expect(groups.map((group) => group.path)).toEqual(['默认分类', '空分类', '空分类 / 空子目录']);
    expect(groups.every((group) => group.plugins.length === 0)).toBe(true);
  });
});

describe('plugin presentation', () => {
  it('maps statuses to the shared tone classes and labels', () => {
    expect(pluginStatusPresentation('enabled', statusLabels)).toEqual({
      tone: 'is-ok',
      label: '启用',
    });
    expect(pluginStatusPresentation('stopped', statusLabels)).toEqual({
      tone: 'is-warn',
      label: '停止',
    });
    expect(pluginStatusPresentation('disabled', statusLabels)).toEqual({
      tone: 'is-off',
      label: '禁用',
    });
    expect(pluginStatusPresentation('removed', statusLabels)).toEqual({
      tone: 'is-removed',
      label: '已卸载（内置插件）',
    });
  });

  it('builds a removed builtin display with a minimal logo source instead of a PluginSummary', () => {
    expect(
      removedBuiltinDisplay({ id: 'adlo.builtin.translate', name: '翻译', version: '0.1.0' }),
    ).toEqual({
      id: 'adlo.builtin.translate',
      name: '翻译',
      version: '0.1.0',
      removed: true,
      logo: { id: 'adlo.builtin.translate', icon: null },
    });
  });
});

describe('plugin search view model', () => {
  const sample = [
    plugin({ id: 'dev.example.a', name: '启用插件', status: 'enabled' }),
    plugin({ id: 'dev.example.b', name: '停止插件', status: 'stopped' }),
    plugin({ id: 'dev.example.c', name: '禁用插件', status: 'disabled' }),
  ];

  it('counts plugins per status and initializes missing statuses to zero', () => {
    expect(pluginStatusCounts(sample)).toEqual({ enabled: 1, stopped: 1, disabled: 1 });
    expect(pluginStatusCounts([plugin({ status: 'enabled' })])).toEqual({
      enabled: 1,
      stopped: 0,
      disabled: 0,
    });
    expect(pluginStatusCounts([])).toEqual({ enabled: 0, stopped: 0, disabled: 0 });
  });

  it('returns no results for a blank query and filters by name/id plus status', () => {
    expect(filterPluginSearchResults(sample, '   ', new Set())).toEqual([]);
    expect(filterPluginSearchResults(sample, '插件', new Set()).map((item) => item.id)).toEqual([
      'dev.example.a',
      'dev.example.b',
      'dev.example.c',
    ]);
    expect(
      filterPluginSearchResults(sample, '插件', new Set(['stopped'])).map((item) => item.id),
    ).toEqual(['dev.example.b']);
    expect(
      filterPluginSearchResults(sample, 'DEV.EXAMPLE.C', new Set()).map((item) => item.id),
    ).toEqual(['dev.example.c']);
    expect(filterPluginSearchResults(sample, '不存在', new Set()).map((item) => item.id)).toEqual(
      [],
    );
  });
});
