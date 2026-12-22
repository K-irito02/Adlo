import { useCallback, useEffect, useRef, type MutableRefObject } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { peekPendingEditorText } from '@stores/actions/editorActions';
import type { RecentWorkspaceEntry, WorkspaceChangePreview } from '@adlo/kernel';
import type { EditorRef, DiffEditorRef } from '@stores/types';
import {
  revealOutlineLine,
  selectNavigatorNode,
  toggleAllDirectories,
  toggleAllOutlineItems,
  toggleWorkspaceExpand,
  refreshOneWorkspace,
  refreshAllChanges,
} from './useChangesPanelStateUtils';

export interface UseChangesActionsParams {
  editorRef: MutableRefObject<DiffEditorRef | EditorRef | null>;
  changesPreviewContainerRef: MutableRefObject<HTMLDivElement | null>;
  changePreview: WorkspaceChangePreview | undefined;
  previewEnabled: boolean;
  directoryPaths: string[];
  hasExpandedDirectories: boolean;
  hasExpandableOutlineItems: boolean;
  hasExpandedOutlineItems: boolean;
  defaultExpandedOutlineIds: Set<string>;
  setExpandedOutlineIds: (ids: Set<string>) => void;
  collapsedPatchHunkIds: string[];
  onSelectPatchFile: (
    relativePath: string,
    options?: { activateTool?: boolean; line?: number; hunkId?: string },
  ) => void;
  recentWorkspaces: RecentWorkspaceEntry[];
  visibleWorkspaces: RecentWorkspaceEntry[];
  activeWorkspaceId: string | undefined;
  collapseAllChangesTreePaths: (workspaceId: string) => void;
  setChangesTreePathExpanded: (workspaceId: string, path: string, expanded: boolean) => void;
  toggleChangesTreePath: (workspaceId: string, path: string) => void;
}

export function useChangesActions(params: UseChangesActionsParams) {
  const {
    editorRef,
    changesPreviewContainerRef,
    changePreview,
    previewEnabled,
    directoryPaths,
    hasExpandedDirectories,
    hasExpandableOutlineItems,
    hasExpandedOutlineItems,
    defaultExpandedOutlineIds,
    setExpandedOutlineIds,
    collapsedPatchHunkIds,
    onSelectPatchFile,
    recentWorkspaces,
    visibleWorkspaces,
    activeWorkspaceId,
    collapseAllChangesTreePaths,
    setChangesTreePathExpanded,
    toggleChangesTreePath,
  } = params;

  const copyToClipboard = useCallback(async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      console.warn('Failed to copy to clipboard');
    }
  }, []);

  const handleDiffMount = useCallback(
    (editor: DiffEditorRef | EditorRef) => {
      editorRef.current = editor;
    },
    [editorRef],
  );

  const getModifiedEditor = useCallback((): EditorRef | null => {
    const ref = editorRef.current;
    if (!ref) {
      return null;
    }
    if ('getModifiedEditor' in ref) {
      return (ref as DiffEditorRef).getModifiedEditor();
    }
    return ref as EditorRef;
  }, [editorRef]);

  const handleRevealOutlineLine = useCallback(
    (line: number) => {
      revealOutlineLine(
        line,
        changePreview,
        previewEnabled,
        editorRef,
        changesPreviewContainerRef,
        getModifiedEditor,
      );
    },
    [getModifiedEditor, changePreview, previewEnabled, editorRef, changesPreviewContainerRef],
  );

  const handleToggleAllDirectories = useCallback(() => {
    toggleAllDirectories(
      activeWorkspaceId,
      directoryPaths,
      hasExpandedDirectories,
      collapseAllChangesTreePaths,
      setChangesTreePathExpanded,
    );
  }, [
    activeWorkspaceId,
    directoryPaths,
    hasExpandedDirectories,
    collapseAllChangesTreePaths,
    setChangesTreePathExpanded,
  ]);

  const handleToggleAllOutlineItems = useCallback(() => {
    toggleAllOutlineItems(
      hasExpandableOutlineItems,
      hasExpandedOutlineItems,
      defaultExpandedOutlineIds,
      setExpandedOutlineIds,
    );
  }, [
    hasExpandableOutlineItems,
    hasExpandedOutlineItems,
    defaultExpandedOutlineIds,
    setExpandedOutlineIds,
  ]);

  const onSelectNavigatorNode = useCallback(
    (workspacePath: string, relativePath: string) => {
      void (async () => {
        // 切换变更预览目标前先落盘在途草稿（与文件面板 openFile 同口径），
        // 避免 1s 自动保存前的编辑被切走丢弃。
        const before = useAppStore.getState();
        const flush = await before.saveDirtyEditors();
        if (flush.failed > 0) {
          const after = useAppStore.getState();
          const scopeId =
            after.selectedChangePreviewWorkspaceId ?? after.appInfo?.currentWorkspace?.id;
          const editingPath = after.changePreview?.path ?? after.selectedChangePreviewPath;
          // 当前预览草稿保存失败（冲突卡片已提示）：留在当前预览，避免切走丢编辑视图。
          if (editingPath && peekPendingEditorText(editingPath, scopeId) !== undefined) {
            return;
          }
        }
        const s = useAppStore.getState();
        selectNavigatorNode(
          workspacePath,
          relativePath,
          collapsedPatchHunkIds,
          onSelectPatchFile,
          s.activePatchSets,
          s.activePatchSet,
          s.openChangePreviewForWorkspace,
        );
      })();
    },
    [collapsedPatchHunkIds, onSelectPatchFile],
  );

  // hover 意图预取（事项4）：悬停 250ms 未移走才预取变更预览进缓存，
  // 点击时命中缓存即同步渲染；只写缓存，不碰选择态/加载态。
  // 预取只缓存轻量预览且同一时刻只允许一个在途请求（见 prefetchChangePreviewForWorkspace），
  // 快速划过变更树时避免叠加多个大 diff IPC。
  // 说明（P4-R1-F03）：鼠标直接离树不取消已武装的 timer，一次多余预取无害
  //（纯写缓存、重型不入，点击链不受影响），故不另铺 onHoverEnd 通道。
  const hoverPrefetchTimer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(hoverPrefetchTimer.current), []);
  const onHoverChangePreview = useCallback((workspacePath: string, relativePath: string) => {
    window.clearTimeout(hoverPrefetchTimer.current);
    hoverPrefetchTimer.current = window.setTimeout(() => {
      void useAppStore.getState().prefetchChangePreviewForWorkspace(workspacePath, relativePath);
    }, 250);
  }, []);

  const onToggleExpand = useCallback(
    (workspaceId: string) => {
      toggleWorkspaceExpand(workspaceId, recentWorkspaces, (id, p) =>
        useAppStore.getState().expandWorkspaceChangesInFileNav(id, p),
      );
    },
    [recentWorkspaces],
  );

  const onRefreshOne = useCallback(
    (workspaceId: string) => {
      refreshOneWorkspace(workspaceId, recentWorkspaces, (id, p) =>
        useAppStore.getState().refreshGitSnapshot(id, p),
      );
    },
    [recentWorkspaces],
  );

  const handleToggleFileTreePath = useCallback(
    (wsId: string, path: string) => {
      toggleChangesTreePath(wsId, path);
    },
    [toggleChangesTreePath],
  );

  const onRefreshAll = useCallback(() => {
    const s = useAppStore.getState();
    void refreshAllChanges(
      visibleWorkspaces,
      // 手动「刷新全部」覆盖全部可见工作区（与自动刷新同范围，不再只看展开项）。
      new Set(visibleWorkspaces.map((ws) => ws.id)),
      s.setRefreshingAllChanges,
      (id, p, opts) => s.refreshGitSnapshot(id, p, opts),
    );
  }, [visibleWorkspaces]);

  return {
    copyToClipboard,
    handleDiffMount,
    getModifiedEditor,
    handleRevealOutlineLine,
    handleToggleAllDirectories,
    handleToggleAllOutlineItems,
    onSelectNavigatorNode,
    onHoverChangePreview,
    onToggleExpand,
    onRefreshOne,
    handleToggleFileTreePath,
    onRefreshAll,
  };
}
