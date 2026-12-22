import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import { useAppStore } from '@stores/slicedStore';
import { dropPendingEditorText, scopedFileKey, setPendingEditorText } from '@stores/cacheHelpers';
import { useChangesActions } from './useChangesActions';
import type { UseChangesActionsParams } from './useChangesActions';

function baseParams(visibleWorkspaces: unknown[]): UseChangesActionsParams {
  return {
    editorRef: { current: null },
    changesPreviewContainerRef: { current: null },
    changePreview: undefined,
    previewEnabled: false,
    directoryPaths: [],
    hasExpandedDirectories: false,
    hasExpandableOutlineItems: false,
    hasExpandedOutlineItems: false,
    defaultExpandedOutlineIds: new Set(),
    setExpandedOutlineIds: vi.fn(),
    collapsedPatchHunkIds: [],
    onSelectPatchFile: vi.fn(),
    recentWorkspaces: visibleWorkspaces as never,
    visibleWorkspaces: visibleWorkspaces as never,
    activeWorkspaceId: undefined,
    collapseAllChangesTreePaths: vi.fn(),
    setChangesTreePathExpanded: vi.fn(),
    toggleChangesTreePath: vi.fn(),
  };
}

describe('useChangesActions onRefreshAll (事项 3)', () => {
  const refreshGitSnapshot = vi.fn(async () => {});
  const setRefreshingAllChanges = vi.fn();

  beforeEach(() => {
    vi.clearAllMocks();
    vi.spyOn(useAppStore, 'getState').mockReturnValue({
      setRefreshingAllChanges,
      refreshGitSnapshot,
    } as never);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('覆盖全部可见工作区（不只展开项）', async () => {
    // collapsed 代表用户没有展开该工作区的变更树。
    const visible = [
      { id: 'ws-open', path: '/open', name: 'open', expanded: true },
      { id: 'ws-collapsed', path: '/collapsed', name: 'collapsed', expanded: false },
    ];
    const { result } = renderHook(() => useChangesActions(baseParams(visible)));

    await act(async () => {
      result.current.onRefreshAll();
    });

    expect(refreshGitSnapshot).toHaveBeenCalledTimes(2);
    expect(refreshGitSnapshot).toHaveBeenCalledWith('ws-open', '/open', expect.any(Object));
    expect(refreshGitSnapshot).toHaveBeenCalledWith(
      'ws-collapsed',
      '/collapsed',
      expect.any(Object),
    );
  });
});

describe('useChangesActions onSelectNavigatorNode 切换前落盘', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('切换变更预览目标前等待 saveDirtyEditors 完成，再打开新预览', async () => {
    let resolveFlush!: (value: { saved: number; failed: number }) => void;
    const saveDirtyEditors = vi.fn(
      () =>
        new Promise<{ saved: number; failed: number }>((resolve) => {
          resolveFlush = resolve;
        }),
    );
    const openChangePreviewForWorkspace = vi.fn();
    vi.spyOn(useAppStore, 'getState').mockReturnValue({
      saveDirtyEditors,
      activePatchSets: {},
      activePatchSet: undefined,
      openChangePreviewForWorkspace,
    } as never);
    const { result } = renderHook(() =>
      useChangesActions(baseParams([{ id: 'ws-1', path: '/repo', name: 'repo' }])),
    );

    act(() => {
      result.current.onSelectNavigatorNode('/repo', 'src/a.ts');
    });
    expect(saveDirtyEditors).toHaveBeenCalledTimes(1);
    expect(openChangePreviewForWorkspace).not.toHaveBeenCalled();

    await act(async () => {
      resolveFlush({ saved: 1, failed: 0 });
      await Promise.resolve();
    });
    expect(openChangePreviewForWorkspace).toHaveBeenCalledWith('/repo', 'src/a.ts');
  });

  it('当前预览草稿保存失败时留在当前预览；无 pending 时仍允许切换', async () => {
    const saveDirtyEditors = vi.fn(async () => ({ saved: 0, failed: 1 }));
    const openChangePreviewForWorkspace = vi.fn();
    vi.spyOn(useAppStore, 'getState').mockReturnValue({
      saveDirtyEditors,
      activePatchSets: {},
      activePatchSet: undefined,
      openChangePreviewForWorkspace,
      selectedChangePreviewWorkspaceId: 'ws-1',
      selectedChangePreviewPath: 'src/a.ts',
      changePreview: { path: 'src/a.ts' },
      appInfo: { currentWorkspace: { id: 'ws-1' } },
    } as never);
    const { result } = renderHook(() =>
      useChangesActions(baseParams([{ id: 'ws-1', path: '/repo', name: 'repo' }])),
    );
    setPendingEditorText(scopedFileKey('ws-1', 'src/a.ts'), 'draft');

    await act(async () => {
      result.current.onSelectNavigatorNode('/repo', 'src/a.ts');
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(openChangePreviewForWorkspace).not.toHaveBeenCalled();

    dropPendingEditorText('ws-1', 'src/a.ts');
    await act(async () => {
      result.current.onSelectNavigatorNode('/repo', 'src/a.ts');
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(openChangePreviewForWorkspace).toHaveBeenCalledWith('/repo', 'src/a.ts');
  });
});
