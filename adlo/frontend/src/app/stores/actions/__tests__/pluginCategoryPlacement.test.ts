import { describe, expect, it, beforeEach } from 'vitest';
import { createStore } from 'zustand';
import { createPluginActions } from '../pluginActions';
import type { PluginCategory } from '../../slices/pluginCategorySlice';

interface TestStore {
  pluginCategories: PluginCategory[];
  pluginCategoryByPlugin: Record<string, string>;
  pluginCategoryExpanded: Record<string, boolean>;
  selectedPluginCategoryId: string | null;
  pluginStatusFilter: Set<'enabled' | 'stopped' | 'disabled'>;
  pluginSearchQuery: string;
  errorToasts: { code: string; detail: string; scope?: string }[];
  reportError: (code: string, detail: string, scope?: string) => string;
  clearErrorToasts: (scope?: string) => void;
  selectPluginCategory: ReturnType<typeof createPluginActions>['selectPluginCategory'];
  addPluginCategory: ReturnType<typeof createPluginActions>['addPluginCategory'];
  assignPluginToCategory: ReturnType<typeof createPluginActions>['assignPluginToCategory'];
}

function makeStore(categories: PluginCategory[] = []) {
  return createStore<TestStore>()((set, get) => {
    const actions = createPluginActions(set as never, get as never);
    return {
      pluginCategories: categories,
      pluginCategoryByPlugin: {},
      pluginCategoryExpanded: {},
      selectedPluginCategoryId: null,
      pluginStatusFilter: new Set(),
      pluginSearchQuery: '',
      errorToasts: [],
      reportError: () => 'id',
      clearErrorToasts: () => {},
      selectPluginCategory: actions.selectPluginCategory,
      addPluginCategory: actions.addPluginCategory,
      assignPluginToCategory: actions.assignPluginToCategory,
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

  it('treats the default category selection as top-level', () => {
    const store = makeStore();
    store.getState().selectPluginCategory('default');
    const category = store.getState().addPluginCategory('新层');
    expect(category.parent).toBeNull();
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
