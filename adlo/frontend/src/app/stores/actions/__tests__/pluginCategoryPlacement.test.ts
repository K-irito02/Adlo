import { describe, expect, it, beforeEach } from 'vitest';
import { createStore } from 'zustand';
import { createPluginActions } from '../pluginActions';
import type { PluginCategory } from '../../slices/pluginCategorySlice';

interface TestStore {
  pluginCategories: PluginCategory[];
  pluginCategoryByPlugin: Record<string, string>;
  pluginCategoryExpanded: Record<string, boolean>;
  pluginCategoryOrder: Record<string, string[]>;
  selectedPluginCategoryId: string | null;
  pluginStatusFilter: Set<'enabled' | 'stopped' | 'disabled'>;
  pluginSearchQuery: string;
  errorToasts: { code: string; detail: string; scope?: string }[];
  reportError: (code: string, detail: string, scope?: string) => string;
  clearErrorToasts: (scope?: string) => void;
  selectPluginCategory: ReturnType<typeof createPluginActions>['selectPluginCategory'];
  addPluginCategory: ReturnType<typeof createPluginActions>['addPluginCategory'];
  assignPluginToCategory: ReturnType<typeof createPluginActions>['assignPluginToCategory'];
  renamePluginCategory: ReturnType<typeof createPluginActions>['renamePluginCategory'];
  deletePluginCategoryNode: ReturnType<typeof createPluginActions>['deletePluginCategoryNode'];
}

function makeStore(categories: PluginCategory[] = []) {
  return createStore<TestStore>()((set, get) => {
    const actions = createPluginActions(set as never, get as never);
    return {
      pluginCategories: categories,
      pluginCategoryByPlugin: {},
      pluginCategoryExpanded: {},
      pluginCategoryOrder: {},
      selectedPluginCategoryId: null,
      pluginStatusFilter: new Set(),
      pluginSearchQuery: '',
      errorToasts: [],
      reportError: () => 'id',
      clearErrorToasts: () => {},
      selectPluginCategory: actions.selectPluginCategory,
      addPluginCategory: actions.addPluginCategory,
      assignPluginToCategory: actions.assignPluginToCategory,
      renamePluginCategory: actions.renamePluginCategory,
      deletePluginCategoryNode: actions.deletePluginCategoryNode,
    };
  });
}

describe('plugin category placement (ticket 14)', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('creates a top-level category when nothing is selected', () => {
    const store = makeStore();
    const category = store.getState().addPluginCategory('顶层');

    expect(category.parent).toBeNull();
    expect(store.getState().pluginCategories).toContainEqual(category);
    // 新增后自动选中并展开。
    expect(store.getState().selectedPluginCategoryId).toBe(category.id);
    expect(store.getState().pluginCategoryExpanded[category.id]).toBe(true);
  });

  it('creates a nested category under the selected category', () => {
    const parent: PluginCategory = { id: 'tools', name: '工具', parent: null };
    const store = makeStore([parent]);
    store.getState().selectPluginCategory('tools');

    const child = store.getState().addPluginCategory('子目录');
    expect(child.parent).toBe('tools');
    // 父分类也被展开，保证新子目录可见。
    expect(store.getState().pluginCategoryExpanded.tools).toBe(true);
  });

  it('honours an explicit parent regardless of the live selection', () => {
    // 右键「新建子分类」时用户已明确指向该分类，不应再依赖树上的选中态。
    const store = makeStore([{ id: 'tools', name: '工具', parent: null }]);
    store.getState().selectPluginCategory(null);

    const child = store.getState().addPluginCategory('子目录', 'tools');
    expect(child.parent).toBe('tools');
    // 建完自动选中新分类（既有行为：新目录要可见可继续操作）。
    expect(store.getState().selectedPluginCategoryId).toBe(child.id);
  });

  it('forces a top-level category when the explicit parent is null', () => {
    // 列表模式看不到分类树：本用例覆盖「显式 null → 顶层」。
    // 建完会主动选中新分类（既有行为），因此这里不声称「不改写选中」。
    const store = makeStore([{ id: 'tools', name: '工具', parent: null }]);
    store.getState().selectPluginCategory('tools');

    const category = store.getState().addPluginCategory('顶层', null);
    expect(category.parent).toBeNull();
    expect(store.getState().selectedPluginCategoryId).toBe(category.id);
  });

  it('falls back to top level when the explicit parent no longer exists', () => {
    // 悬空父级不能让新分类凭空消失。
    const store = makeStore();
    const category = store.getState().addPluginCategory('孤儿', 'ghost');
    expect(category.parent).toBeNull();
    expect(store.getState().pluginCategories).toContainEqual(category);
  });

  it('creates a nested category under the selected default category', () => {
    // 默认分类也是用户可见的顶层文件夹，必须能在它下面建子目录。
    // 回归：此前把默认分类特判为顶层，点默认分类再新建会被静默提升成顶层。
    const store = makeStore();
    store.getState().selectPluginCategory('default');
    const category = store.getState().addPluginCategory('新层');
    expect(category.parent).toBe('default');
    expect(store.getState().pluginCategoryExpanded.default).toBe(true);
  });

  it('assigns an imported plugin to a category by id', () => {
    const store = makeStore([{ id: 'tools', name: '工具', parent: null }]);
    store.getState().assignPluginToCategory('dev.example.demo', 'tools');
    expect(store.getState().pluginCategoryByPlugin['dev.example.demo']).toBe('tools');
  });

  it('ignores unknown categories and the default category (no dangling mapping)', () => {
    const store = makeStore([{ id: 'tools', name: '工具', parent: null }]);
    store.getState().assignPluginToCategory('dev.example.demo', 'ghost');
    store.getState().assignPluginToCategory('dev.example.demo', 'default');
    expect(store.getState().pluginCategoryByPlugin['dev.example.demo']).toBeUndefined();
  });

  it('stores the trimmed name verbatim (blank handled by the caller)', () => {
    const store = makeStore();
    const category = store.getState().addPluginCategory('  子层  ');
    // store 只 trim、不兜底文案；空名兜底由面板用 i18n 默认名完成。
    expect(category.name).toBe('子层');
  });
});

describe('plugin category rename and cascade delete (ticket 16)', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  const nested = (): PluginCategory[] => [
    { id: 'tools', name: '工具', parent: null },
    { id: 'api', name: 'API', parent: 'tools' },
    { id: 'other', name: '其它', parent: null },
  ];

  it('renames a category in place and leaves the rest untouched', () => {
    const store = makeStore(nested());
    expect(store.getState().renamePluginCategory('api', '  接口  ')).toBe(true);

    const renamed = store.getState().pluginCategories.find((category) => category.id === 'api');
    expect(renamed?.name).toBe('接口');
    expect(store.getState().pluginCategories).toHaveLength(3);
  });

  it('rejects renaming the default category or an unknown one', () => {
    const store = makeStore(nested());
    expect(store.getState().renamePluginCategory('default', '改名')).toBe(false);
    expect(store.getState().renamePluginCategory('ghost', '改名')).toBe(false);
    expect(store.getState().renamePluginCategory('api', '   ')).toBe(false);
  });

  it('deletes the category with all nested subcategories and moves plugins to default', () => {
    const store = makeStore(nested());
    store.setState({
      pluginCategoryByPlugin: { 'dev.example.tool': 'tools', 'dev.example.api': 'api' },
      pluginCategoryOrder: { tools: ['dev.example.tool'], api: ['dev.example.api'] },
      selectedPluginCategoryId: 'api',
    });

    expect(store.getState().deletePluginCategoryNode('tools')).toBeNull();

    expect(store.getState().pluginCategories.map((category) => category.id)).toEqual(['other']);
    // 插件未删除：归属清空后按缺省落到默认分类。
    expect(store.getState().pluginCategoryByPlugin).toEqual({});
    expect(store.getState().pluginCategoryOrder).toEqual({});
    // 选中的子分类被删掉后，选中态一并清空。
    expect(store.getState().selectedPluginCategoryId).toBeNull();
  });

  it('keeps the selection when a different category is deleted', () => {
    const store = makeStore(nested());
    store.setState({ selectedPluginCategoryId: 'other' });

    expect(store.getState().deletePluginCategoryNode('api')).toBeNull();
    expect(store.getState().selectedPluginCategoryId).toBe('other');
    expect(store.getState().pluginCategories.map((category) => category.id)).toEqual([
      'tools',
      'other',
    ]);
  });

  it('surfaces a stable error for the default category and unknown ids', () => {
    const store = makeStore(nested());
    expect(store.getState().deletePluginCategoryNode('default')).toBe('default-category');
    expect(store.getState().deletePluginCategoryNode('ghost')).toBe('category-not-found');
    expect(store.getState().pluginCategories).toHaveLength(3);
  });
});
