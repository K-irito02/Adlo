import { describe, expect, it } from 'vitest';
import type { PluginSummary } from '@shared/ipc/plugin';
import { buildPluginTree, collectCategoryPaths } from './pluginTreeModel';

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

function build(overrides: Partial<Parameters<typeof buildPluginTree>[0]> = {}) {
  return buildPluginTree({
    categories: [],
    plugins: [],
    categoryByPlugin: {},
    categoryOrder: {},
    defaultCategoryName: '默认分类',
    selectedCategoryId: null,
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

  it('hides categories with no plugins and no children', () => {
    const tree = build({
      categories: [{ id: 'empty', name: '空分类', parent: null }],
      plugins: [plugin()],
    });
    expect(tree.map((node) => node.name)).toEqual(['默认分类']);
  });

  it('keeps a selected empty category visible', () => {
    const tree = build({
      categories: [{ id: 'empty', name: '空分类', parent: null }],
      plugins: [plugin()],
      selectedCategoryId: 'empty',
    });
    expect(tree.map((node) => node.name)).toEqual(['默认分类', '空分类']);
  });

  it('orders plugins inside a category by the explicit order list', () => {
    const tree = build({
      plugins: [plugin({ id: 'a', name: 'A' }), plugin({ id: 'b', name: 'B' })],
      categoryOrder: { default: ['b', 'a'] },
    });
    expect(tree[0].children.map((node) => node.name)).toEqual(['B', 'A']);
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
});

describe('collectCategoryPaths', () => {
  it('returns every directory path in document order', () => {
    const tree = build({
      categories: [{ id: 'parent', name: '父', parent: null }],
      plugins: [plugin({ id: 'p1' })],
      categoryByPlugin: { p1: 'parent' },
    });
    expect(collectCategoryPaths(tree)).toEqual(['category:default', 'category:parent']);
  });
});
