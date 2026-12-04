import { describe, expect, it, beforeEach } from 'vitest';
import { createStore } from 'zustand';
import { createPluginActions } from '../pluginActions';
import type { PluginStatusFilter } from '../../slices/pluginCategorySlice';

interface TestStore {
  pluginStatusFilter: Set<PluginStatusFilter>;
  pluginSearchQuery: string;
  errorToasts: { code: string; detail: string; scope?: string }[];
  reportError: (code: string, detail: string, scope?: string) => string;
  clearErrorToasts: (scope?: string) => void;
  togglePluginStatusFilter: ReturnType<typeof createPluginActions>['togglePluginStatusFilter'];
  setPluginSearchQuery: ReturnType<typeof createPluginActions>['setPluginSearchQuery'];
}

function makeStore() {
  return createStore<TestStore>()((set, get) => {
    const actions = createPluginActions(set as never, get as never);
    return {
      pluginStatusFilter: new Set<PluginStatusFilter>(),
      pluginSearchQuery: '',
      errorToasts: [],
      reportError: () => 'id',
      clearErrorToasts: () => {},
      togglePluginStatusFilter: actions.togglePluginStatusFilter,
      setPluginSearchQuery: actions.setPluginSearchQuery,
    };
  });
}

describe('plugin search actions', () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it('adds a filter on first toggle and removes it on the second (multi-select cancels)', () => {
    const store = makeStore();

    store.getState().togglePluginStatusFilter('enabled');
    expect(store.getState().pluginStatusFilter).toEqual(new Set(['enabled']));

    store.getState().togglePluginStatusFilter('stopped');
    expect(store.getState().pluginStatusFilter).toEqual(new Set(['enabled', 'stopped']));

    // 再次点击已选项 → 取消。
    store.getState().togglePluginStatusFilter('enabled');
    expect(store.getState().pluginStatusFilter).toEqual(new Set(['stopped']));
  });

  it('stores the transient search query', () => {
    const store = makeStore();
    store.getState().setPluginSearchQuery('abc');
    expect(store.getState().pluginSearchQuery).toBe('abc');
  });
});
