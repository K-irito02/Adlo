import { describe, it, expect, beforeEach } from 'vitest';
import { useAppStore } from '@stores/slicedStore';
import { flushCrossSliceWrites } from '@stores/storageHelpers';
import { defaultToolbarCollapsed } from '../uiSliceTypes';

// 右侧面板第一行工具栏折叠态按面板独立：从真实 store 的公共入口验证
// toggleRightPanelToolbar(tool) 只改传入的面板槽位，并走统一持久化通道。
describe('uiSlice right-panel toolbar collapsed (per tool)', () => {
  beforeEach(() => {
    localStorage.clear();
    useAppStore.setState({ toolbarCollapsedByTool: defaultToolbarCollapsed() });
  });

  it('toggles the files slot from false to true and back', () => {
    useAppStore.getState().toggleRightPanelToolbar('files');
    expect(useAppStore.getState().toolbarCollapsedByTool.files).toBe(true);
    useAppStore.getState().toggleRightPanelToolbar('files');
    expect(useAppStore.getState().toolbarCollapsedByTool.files).toBe(false);
  });

  it('toggles one panel without touching the others', () => {
    useAppStore.getState().toggleRightPanelToolbar('changes');
    const collapsed = useAppStore.getState().toolbarCollapsedByTool;
    expect(collapsed.changes).toBe(true);
    expect(collapsed.files ?? false).toBe(false);
    expect(collapsed.browser ?? false).toBe(false);
    useAppStore.getState().toggleRightPanelToolbar('changes');
    expect(useAppStore.getState().toolbarCollapsedByTool.changes).toBe(false);
  });

  it('writes through to the per-tool registry key', () => {
    useAppStore.getState().toggleRightPanelToolbar('browser');
    flushCrossSliceWrites();
    expect(localStorage.getItem('adl:ui.toolbarCollapsed')).toBe(
      JSON.stringify(useAppStore.getState().toolbarCollapsedByTool),
    );
  });
});
