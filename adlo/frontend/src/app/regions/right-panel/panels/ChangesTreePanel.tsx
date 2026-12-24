import React from 'react';
import { useAppStore } from '@stores/slicedStore';
import { MultiWorkspaceChangesTree } from '@features/workspace-changes-tree';
import { NavigatorModePane } from '../NavigatorModePane';
import { CustomScrollArea } from '@features/file-tree/CustomScrollArea';
import { OutlineTree } from '@features/outline';
import { useNavigatorResize } from '@hooks/useNavigatorResize';
import { NavigatorResizeHandle } from '@components/NavigatorResizeHandle';
import { ChangesToolbar } from './ChangesToolbar';
import type {
  WorkspaceTreeNode,
  GitSnapshot,
  RecentWorkspaceEntry,
  FileOutlineItem,
} from '@adlo/kernel';
import type { ChangeTreeNode, ChangeEntry } from '../changesTree';
import type { TreeExpansion } from '@stores/slices/uiSliceTypes';
import { useTCopy } from '@i18n/useTCopy';
import type { FileTreeContextMenuItem } from '@features/file-tree';
import { resolveNavigatorHighlightWorkspaceId } from '../navigatorHighlight';

type ChangeFileState = 'staged' | 'modified' | 'untracked' | 'conflicted';

interface TreeDataProps {
  visibleWorkspaces: RecentWorkspaceEntry[];
  activeWorkspaceId: string | undefined;
  workspaceChangesExpanded: Record<string, boolean>;
  changeCounts: Record<string, number>;
  changesTreeData: Record<string, ChangeTreeNode[]>;
  workspaceChangesTreeLoading: Record<string, boolean>;
  workspaceChangesTreeErrors: Record<string, string | undefined>;
  changesTreeRefreshing: Record<string, boolean>;
  refreshingAll: boolean;
  changesTreeClickedPath: string | undefined;
  changesTreeClickedWorkspaceId: string | undefined;
  navigatorSelectedPath: string | undefined;
  selectedChangePreviewWorkspaceId: string | undefined;
  expandedChangesTreePaths: Record<string, TreeExpansion>;
  dirtyEditorPaths: string[];
  externalChangePath: string | undefined;
}

interface TreeCallbacks {
  onToggleExpand: (workspaceId: string) => void;
  onRefreshOne: (workspaceId: string) => void;
  onHideFromRightPanels: (workspaceId: string) => void;
  onToggleFileTreePath: (workspaceId: string, path: string) => void;
  onOpenChangePreview: (workspacePath: string, relativePath: string) => void;
  onHoverChangePreview?: (workspacePath: string, relativePath: string) => void;
  onNodeClicked: (workspaceId: string, path: string, kind: 'directory' | 'file') => void;
  onWorkspaceRootClick: (workspaceId: string) => void;
  onClearSelection: () => void;
  getContextMenuItems: (node: ChangeTreeNode) => FileTreeContextMenuItem<ChangeTreeNode>[];
  contextMenuPersistRef: React.MutableRefObject<boolean>;
  clearMenuHighlightRef: React.MutableRefObject<(() => void) | undefined>;
  setRenamingWorkspacePath?: (path: string | undefined) => void;
  setDeleteWorkspacePath?: (path: string | undefined) => void;
  onRequestDiscardConfirm?: (path: string, workspacePath: string) => void;
  renderMeta: (node: WorkspaceTreeNode) => React.ReactNode;
  renderCount?: (node: WorkspaceTreeNode) => React.ReactNode;
  onToggleAllDirectories: () => void;
  onExpandAll: () => void;
  onCollapseAll: () => void;
  onRefreshAll: () => void;
  onStatusFilterClick: (filter: ChangeFileState) => void;
  onToggleStructure: () => void;
  showGitVisualization: boolean;
  onToggleGitVisualization: () => void;
  onExpandedOutlineIdsChange: (ids: Set<string>) => void;
  handleRevealOutlineLine: (line: number) => void;
}

interface NavigatorStateProps {
  hasExpandedDirectories: boolean;
  changesNavigatorMode: 'tree' | 'list' | 'outline';
  onChangeNavigatorMode: (mode: 'tree' | 'list' | 'outline') => void;
  allChangesExpanded: boolean;
  totalChangeCount: number;
  hasChangeEntries: boolean;
  snapshot: GitSnapshot | undefined;
  totalChangesStats?: { staged: number; unstaged: number; untracked: number };
  canToggleNavigatorStructure: boolean;
  structureToggleExpanded: boolean;
  changesNavigatorTitle: string;
  changeOutline: FileOutlineItem[];
  expandedOutlineIds: Set<string>;
  changesStatusFilter: Set<ChangeFileState>;
  changeEntries: ChangeEntry[];
  hasVisibleWorkspaces: boolean;
}

type ChangesTreePanelProps = TreeDataProps & TreeCallbacks & NavigatorStateProps;

export function ChangesTreePanel(props: ChangesTreePanelProps) {
  const { t } = useTCopy();
  const {
    visibleWorkspaces,
    activeWorkspaceId,
    workspaceChangesExpanded,
    changeCounts,
    changesTreeData,
    workspaceChangesTreeLoading,
    workspaceChangesTreeErrors,
    changesTreeRefreshing,
    refreshingAll,
    changesTreeClickedPath,
    changesTreeClickedWorkspaceId,
    navigatorSelectedPath,
    selectedChangePreviewWorkspaceId,
    expandedChangesTreePaths,
    dirtyEditorPaths,
    externalChangePath,
    onToggleExpand,
    onRefreshOne,
    onHideFromRightPanels,
    onToggleFileTreePath,
    onOpenChangePreview,
    onHoverChangePreview,
    onNodeClicked,
    onWorkspaceRootClick,
    onClearSelection,
    getContextMenuItems,
    contextMenuPersistRef,
    clearMenuHighlightRef,
    setRenamingWorkspacePath,
    setDeleteWorkspacePath,
    onRequestDiscardConfirm,
    renderMeta,
    renderCount,
    changesNavigatorMode,
    onChangeNavigatorMode,
    allChangesExpanded,
    onExpandAll,
    onCollapseAll,
    totalChangeCount,
    hasChangeEntries,
    snapshot,
    totalChangesStats,
    canToggleNavigatorStructure,
    structureToggleExpanded,
    onToggleStructure,
    showGitVisualization,
    onToggleGitVisualization,
    changesNavigatorTitle,
    changeOutline,
    expandedOutlineIds,
    onExpandedOutlineIdsChange,
    handleRevealOutlineLine,
    changesStatusFilter,
    onStatusFilterClick,
    onRefreshAll,
    hasVisibleWorkspaces,
  } = props;

  const changesNavigatorWidth = useAppStore((state) => state.changesNavigatorWidth);
  const setChangesNavigatorWidth = useAppStore((state) => state.setChangesNavigatorWidth);
  // 标题高亮单独解析：点击空白显式清除（undefined）后不回退到后端当前激活工作区，
  // 与文件面板同源，规则见 `regions/right-panel/navigatorHighlight.ts`。
  const changesNavigatorActiveWorkspaceId = useAppStore(
    (state) => state.changesNavigatorActiveWorkspaceId,
  );
  const highlightWorkspaceId = resolveNavigatorHighlightWorkspaceId(
    changesNavigatorActiveWorkspaceId,
    activeWorkspaceId,
  );

  const { handlePointerDown: handleNavigatorResizeStart } = useNavigatorResize({
    onWidthCommit: setChangesNavigatorWidth,
    minWidth: 180,
    maxWidth: 300,
  });

  return (
    <aside className="adl-tool-navigator" aria-label={t.toolChanges}>
      <ChangesToolbar
        placement="navigator"
        allChangesExpanded={allChangesExpanded}
        onExpandAll={onExpandAll}
        onCollapseAll={onCollapseAll}
        changesNavigatorTitle={changesNavigatorTitle}
        totalChangeCount={totalChangeCount}
        hasVisibleWorkspaces={hasVisibleWorkspaces}
        onRefreshAll={onRefreshAll}
        isRefreshingAll={refreshingAll}
        changesNavigatorMode={changesNavigatorMode}
        onSetNavigatorMode={onChangeNavigatorMode}
        changesStatusFilter={changesStatusFilter}
        onStatusFilterClick={onStatusFilterClick}
        hasChangeEntries={hasChangeEntries}
        snapshot={snapshot}
        totalChangesStats={totalChangesStats}
        canToggleNavigatorStructure={canToggleNavigatorStructure}
        structureToggleExpanded={structureToggleExpanded}
        onToggleStructure={onToggleStructure}
        showGitVisualization={showGitVisualization}
        onToggleGitVisualization={onToggleGitVisualization}
      />
      <NavigatorModePane active={changesNavigatorMode === 'outline'}>
        {changeOutline.length > 0 ? (
          <OutlineTree
            items={changeOutline}
            onNavigate={handleRevealOutlineLine}
            expandLabel={t.expandDetails as string}
            collapseLabel={t.collapseDetails as string}
            expandedIds={expandedOutlineIds}
            onExpandedIdsChange={onExpandedOutlineIdsChange}
          />
        ) : (
          <p className="adl-empty-hint adl-empty-hint--fill">{t.noDiagnostics as string}</p>
        )}
      </NavigatorModePane>
      <NavigatorModePane active={changesNavigatorMode !== 'outline'}>
        <CustomScrollArea
          shellClassName="adl-multitree"
          scrollClassName="adl-multitree-scroll"
          scrollbarClassName="adl-multitree-scrollbar"
          thumbClassName="adl-multitree-scrollbar__thumb"
        >
          <MultiWorkspaceChangesTree
            workspaces={visibleWorkspaces}
            activeWorkspaceId={highlightWorkspaceId}
            expandedStates={workspaceChangesExpanded}
            treeData={changesTreeData as Record<string, WorkspaceTreeNode[]>}
            loadingStates={workspaceChangesTreeLoading}
            refreshingStates={changesTreeRefreshing}
            errorStates={workspaceChangesTreeErrors}
            selectedChangePreviewPath={navigatorSelectedPath}
            selectedChangePreviewWorkspaceId={selectedChangePreviewWorkspaceId}
            clickedPath={changesTreeClickedPath}
            clickedWorkspaceId={changesTreeClickedWorkspaceId}
            expandedPaths={expandedChangesTreePaths}
            dirtyEditorPaths={dirtyEditorPaths}
            externalChangePath={externalChangePath}
            onToggleExpand={onToggleExpand}
            onRefreshOne={onRefreshOne}
            changeCounts={changeCounts}
            onHideFromRightPanels={onHideFromRightPanels}
            onToggleFileTreePath={onToggleFileTreePath}
            onOpenChangePreview={onOpenChangePreview}
            onHoverChangePreview={onHoverChangePreview}
            onNodeClicked={onNodeClicked}
            onWorkspaceRootClick={onWorkspaceRootClick}
            onClearSelection={onClearSelection}
            getContextMenuItems={
              getContextMenuItems as unknown as (
                node: WorkspaceTreeNode,
              ) => FileTreeContextMenuItem<WorkspaceTreeNode>[]
            }
            contextMenuPersistRef={contextMenuPersistRef}
            clearMenuHighlightRef={clearMenuHighlightRef}
            setRenamingWorkspacePath={setRenamingWorkspacePath}
            setDeleteWorkspacePath={setDeleteWorkspacePath}
            onRequestDiscardConfirm={onRequestDiscardConfirm}
            renderMeta={renderMeta}
            renderCount={renderCount}
          />
        </CustomScrollArea>
      </NavigatorModePane>
      <NavigatorResizeHandle
        label="Resize changes navigator"
        minWidth={180}
        maxWidth={300}
        currentWidth={changesNavigatorWidth}
        onPointerDown={handleNavigatorResizeStart}
      />
    </aside>
  );
}
