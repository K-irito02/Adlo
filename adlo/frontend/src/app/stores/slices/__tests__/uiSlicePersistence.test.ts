import { describe, it, expect, beforeEach } from 'vitest';
import { persistField } from '@stores/persisted/apply';
import { persist } from '@stores/persisted/persist';
import { hydrateAll, resetHydrationForTest } from '@stores/persisted/hydrate';
import { flushCrossSliceWrites } from '@stores/storageHelpers';

describe('uiSlice persistence', () => {
  beforeEach(() => {
    localStorage.clear();
    resetHydrationForTest();
  });

  it('restores filesNavigatorMode after a simulated restart', () => {
    const patch = persistField('adl:files.navigatorMode', 'search');
    flushCrossSliceWrites();
    resetHydrationForTest();
    expect(patch).toEqual({ filesNavigatorMode: 'search' });
    expect(hydrateAll().patch.filesNavigatorMode).toBe('search');
  });

  it('restores pluginsNavigatorMode after a simulated restart', () => {
    const patch = persistField('adl:plugins.navigatorMode', 'list');
    flushCrossSliceWrites();
    resetHydrationForTest();
    expect(patch).toEqual({ pluginsNavigatorMode: 'list' });
    expect(hydrateAll().patch.pluginsNavigatorMode).toBe('list');
  });

  it('falls back to tree for an unknown persisted plugins mode', () => {
    localStorage.setItem('adl:plugins.navigatorMode', 'bogus');
    expect(hydrateAll().patch.pluginsNavigatorMode).toBe('tree');
  });

  it('restores plugin categories, plugin→category assignment and expanded state', () => {
    persistField('adl:plugins.categories', [
      { id: 'browser-tools', name: '浏览器工具', parent: null },
      { id: 'api-sub', name: '本地 API', parent: 'browser-tools' },
    ]);
    persistField('adl:plugins.categoryByPlugin', { 'dev.example.demo': 'api-sub' });
    persistField('adl:plugins.categoryExpanded', { 'browser-tools': false });
    persistField('adl:plugins.categoryOrder', { 'api-sub': ['dev.example.demo'] });
    flushCrossSliceWrites();
    resetHydrationForTest();

    const patch = hydrateAll().patch;
    expect(patch.pluginCategories).toEqual([
      { id: 'browser-tools', name: '浏览器工具', parent: null },
      { id: 'api-sub', name: '本地 API', parent: 'browser-tools' },
    ]);
    expect(patch.pluginCategoryByPlugin).toEqual({ 'dev.example.demo': 'api-sub' });
    expect(patch.pluginCategoryExpanded).toEqual({ 'browser-tools': false });
    expect(patch.pluginCategoryOrder).toEqual({ 'api-sub': ['dev.example.demo'] });
  });

  it('restores the plugin status filter and rejects unknown members', () => {
    persist('adl:plugins.statusFilter', ['enabled', 'stopped'] as never);
    flushCrossSliceWrites();
    resetHydrationForTest();
    expect(hydrateAll().patch.pluginStatusFilter).toEqual(new Set(['enabled', 'stopped']));

    // 非法成员被逐个过滤。
    resetHydrationForTest();
    localStorage.setItem('adl:plugins.statusFilter', JSON.stringify(['enabled', 'bogus']));
    expect(hydrateAll().patch.pluginStatusFilter).toEqual(new Set(['enabled']));
  });

  it('restores leftPanelWidth after a simulated restart', () => {
    persistField('adl:ui.leftPanelWidth', 220);
    flushCrossSliceWrites();
    resetHydrationForTest();
    expect(hydrateAll().patch.leftbarWidth).toBe(220);
  });

  it('clamps an out-of-range persisted width on hydration', () => {
    localStorage.setItem('adl:ui.leftPanelWidth', '9999');
    expect(hydrateAll().patch.leftbarWidth).toBe(260);
  });

  it('restores navigatorCollapsedByTool', () => {
    persistField('adl:ui.navigatorCollapsed', { files: true, changes: false } as never);
    flushCrossSliceWrites();
    resetHydrationForTest();
    expect(hydrateAll().patch.navigatorCollapsedByTool).toEqual({ files: true, changes: false });
  });

  it('restores toolbarCollapsedByTool', () => {
    persistField('adl:ui.toolbarCollapsed', { files: true, changes: false } as never);
    flushCrossSliceWrites();
    resetHydrationForTest();
    expect(hydrateAll().patch.toolbarCollapsedByTool).toEqual({ files: true, changes: false });
  });
});
