import { useCallback, useMemo } from 'react';
import type { RecentWorkspaceEntry, WorkspaceTreeNode } from '@shared/ipc';
import type { FileTreeContextMenuItem } from '@features/file-tree';
import { applyChildOrder } from '@features/file-tree/childOrder';
import { DndOverlay } from '@features/dnd/DndOverlay';
import { MultiWorkspaceTreeShell } from '../multi-workspace/MultiWorkspaceTreeShell';
import { WorkspaceFileTreeEntry } from './WorkspaceFileTreeEntry';
import { useWorkspaceTreeDnd } from './useWorkspaceTreeDnd';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import type { TreeExpansion } from '@stores/slices/uiSliceTypes';
import { AddWorkspaceHint } from '../multi-workspace/AddWorkspaceHint';
import { buildDirtyPathsByWorkspace } from '@utils/workspacePaths';

const EMPTY_DIRTY_PATHS = new Set<string>();

export interface MultiWorkspaceFileTreeProps {
  workspaces: RecentWorkspaceEntry[];
  activeWorkspaceId: string | undefined;
  treeData: Record<string, WorkspaceTreeNode[]>;
  loadingStates: Record<string, boolean>;
  refreshingStates?: Record<string, boolean>;
  errorStates: Record<string, string | undefined>;
  expandedStates: Record<string, boolean>;
  selectedFilePath: string | undefined;
  selectedFileWorkspaceId: string | undefined;
  clickedPath: string | undefined;
  clickedWorkspaceId: string | undefined;
  expandedPaths: Record<string, TreeExpansion>;
  dirtyEditorPaths: string[];
  externalChangePath: string | undefined;
  onToggleExpand: (workspaceId: string) => void;
  onRefreshOne: (workspaceId: string) => void;
  onSelectWorkspace: (workspaceId: string) => void;
  onHideFromRightPanels: (workspaceId: string) => void;
  onToggleFileTreePath: (workspaceId: string, path: string) => void;
  onOpenFileForWorkspace: (
    workspaceId: string,
    workspacePath: string,
    relativePath: string,
  ) => void;
  onNodeClicked: (workspaceId: string, path: string, kind: 'directory' | 'file') => void;
  getContextMenuItems: (node: WorkspaceTreeNode) => FileTreeContextMenuItem<WorkspaceTreeNode>[];
  contextMenuPersistRef: React.MutableRefObject<boolean>;
  setRenamingWorkspacePath?: (path: string | undefined) => void;
  setDeleteWorkspacePath?: (path: string | undefined) => void;
  clearMenuHighlightRef: React.MutableRefObject<(() => void) | undefined>;
}

export function MultiWorkspaceFileTree({
  workspaces,
  activeWorkspaceId,
  treeData,
  loadingStates,
  refreshingStates,
  errorStates,
  expandedStates,
  selectedFilePath,
  selectedFileWorkspaceId,
  clickedPath,
  clickedWorkspaceId,
  expandedPaths,
  dirtyEditorPaths,
  externalChangePath,
  onToggleExpand,
  onRefreshOne,
  onSelectWorkspace,
  onHideFromRightPanels,
  onToggleFileTreePath,
  onOpenFileForWorkspace,
  onNodeClicked,
  getContextMenuItems,
  contextMenuPersistRef,
  setRenamingWorkspacePath,
  setDeleteWorkspacePath,
  clearMenuHighlightRef,
}: MultiWorkspaceFileTreeProps) {
  const { t } = useTCopy();
  const fileChildOrder = useAppStore((state) => state.fileChildOrder);
  const dirLoadingByWorkspace = useAppStore((state) => state.workspaceTreeDirLoading);
  const dirErrorsByWorkspace = useAppStore((state) => state.workspaceTreeDirErrors);

  // 目录自定义顺序（手动排过序的目录允许目录/文件混排；未列出项保持默认顺序）。
  const orderedTreeData = useMemo(() => {
    const next: Record<string, WorkspaceTreeNode[]> = {};
    for (const workspace of workspaces) {
      next[workspace.id] = applyChildOrder(
        treeData[workspace.id] ?? [],
        workspace.path,
        '',
        fileChildOrder,
      );
    }
    return next;
  }, [workspaces, treeData, fileChildOrder]);

  const dirtyPathsByWorkspace = useMemo(
    () => buildDirtyPathsByWorkspace(dirtyEditorPaths, workspaces),
    [dirtyEditorPaths, workspaces],
  );

  const { indicator, handlers } = useWorkspaceTreeDnd(workspaces, orderedTreeData);

  const onClearSelection = useCallback(() => {
    useAppStore.getState().clearFileTreeClickedNode();
  }, []);

  const renderContent = useCallback(
    (workspace: RecentWorkspaceEntry, isExpanded: boolean) => {
      const handleOpenFile = (relativePath: string) => {
        onOpenFileForWorkspace(workspace.id, workspace.path, relativePath);
      };

      const handleNodeClicked = (path: string, kind: 'directory' | 'file') => {
        onNodeClicked(workspace.id, path, kind);
      };

      const loadingMap = dirLoadingByWorkspace[workspace.id] ?? {};
      const loadingPaths = new Set(
        Object.entries(loadingMap)
          .filter(([path, loading]) => path !== '' && loading)
          .map(([path]) => path),
      );
      const errorMap = dirErrorsByWorkspace[workspace.id] ?? {};
      const errorPaths: Record<string, string | undefined> = {};
      for (const [path, message] of Object.entries(errorMap)) {
        if (path !== '' && message) {
          errorPaths[path] = message;
        }
      }

      return (
        <div key={workspace.id} className="adl-multitree-entry" data-workspace-id={workspace.id}>
          <WorkspaceFileTreeEntry
            workspace={workspace}
            isCurrent={workspace.id === activeWorkspaceId}
            isExpanded={isExpanded}
            treeNodes={orderedTreeData[workspace.id]}
            isLoading={loadingStates[workspace.id] ?? false}
            isRefreshing={refreshingStates?.[workspace.id] ?? false}
            dirLoadingPaths={loadingPaths}
            dirErrorPaths={errorPaths}
            error={errorStates[workspace.id]}
            selectedFilePath={selectedFilePath}
            selectedFileWorkspaceId={selectedFileWorkspaceId}
            clickedPath={clickedWorkspaceId === workspace.id ? clickedPath : undefined}
            expandedPaths={expandedPaths[workspace.id]?.expanded ?? {}}
            dirtyPaths={dirtyPathsByWorkspace.get(workspace.id) ?? EMPTY_DIRTY_PATHS}
            externalChangePath={externalChangePath}
            onToggleExpand={() => onToggleExpand(workspace.id)}
            onSelectWorkspace={() => onSelectWorkspace(workspace.id)}
            onHideFromRightPanels={onHideFromRightPanels}
            onRefreshTree={() => onRefreshOne(workspace.id)}
            onToggleFileTreePath={(path) => onToggleFileTreePath(workspace.id, path)}
            onOpenFile={handleOpenFile}
            onNodeClicked={handleNodeClicked}
            getContextMenuItems={getContextMenuItems}
            contextMenuPersistRef={contextMenuPersistRef}
            setRenamingWorkspacePath={setRenamingWorkspacePath}
            setDeleteWorkspacePath={setDeleteWorkspacePath}
            clearMenuHighlightRef={clearMenuHighlightRef}
            expandLabel={t.expandDetails as string}
            collapseLabel={t.collapseDetails as string}
            t={t}
          />
        </div>
      );
    },
    [
      activeWorkspaceId,
      orderedTreeData,
      loadingStates,
      refreshingStates,
      errorStates,
      selectedFilePath,
      selectedFileWorkspaceId,
      clickedPath,
      clickedWorkspaceId,
      expandedPaths,
      dirtyPathsByWorkspace,
      dirLoadingByWorkspace,
      dirErrorsByWorkspace,
      externalChangePath,
      onToggleExpand,
      onRefreshOne,
      onSelectWorkspace,
      onHideFromRightPanels,
      onToggleFileTreePath,
      onOpenFileForWorkspace,
      onNodeClicked,
      getContextMenuItems,
      contextMenuPersistRef,
      clearMenuHighlightRef,
      setRenamingWorkspacePath,
      setDeleteWorkspacePath,
      t,
    ],
  );

  return (
    <>
      <MultiWorkspaceTreeShell
        visibleWorkspaces={workspaces}
        expandedState={expandedStates}
        emptyText={
          <AddWorkspaceHint
            prefix={t.workspaceEmptyAddWorkspacePrefix as string}
            suffix={t.workspaceEmptyAddWorkspaceSuffix as string}
          />
        }
        onClearSelection={onClearSelection}
        renderContent={renderContent}
        stickyHeaders
        dndHandlers={handlers}
      />
      <DndOverlay indicator={indicator} />
    </>
  );
}
