import React, { useCallback, useMemo, useRef, useState } from 'react';
import type { RecentWorkspaceEntry, WorkspaceTreeNode } from '@shared/ipc';
import type { CopyDict } from '@i18n';
import { useAppStore } from '@stores/slicedStore';
import {
  IconRefreshCw,
  IconMoreVertical,
  IconFolder,
  IconFolderOpen,
  IconAlertCircle,
} from '@icons';
import { FileTree, type FileTreeContextMenuItem } from '@features/file-tree';
import { TooltipSimple } from '@components/Tooltip';
import { LoadingRow, EmptyRow } from '@components/LoadingRow';
import { WorkspaceRemoveConfirmDialog } from '@components/WorkspaceRemoveConfirmDialog';
import { CommitDialog } from '@components/CommitDialog';
import { ConfirmDialog } from '@components/ConfirmDialog';
import { BranchSubCard } from '@regions/right-panel/panels/BranchSubCard';
import { useWorkspaceChangesActions } from './WorkspaceChangesActions';
import { WorkspaceChangesMenu } from './WorkspaceChangesMenu';
import { PushPreflightDialog } from './PushPreflightDialog';
import { GitInitEmptyState } from './GitInitEmptyState';
import { shouldShowGitInitEmptyState } from './gitInitEmptyStateUtils';

export interface WorkspaceChangesEntryProps {
  workspace: RecentWorkspaceEntry;
  isCurrent: boolean;
  isExpanded: boolean;
  treeNodes: WorkspaceTreeNode[] | undefined;
  isLoading: boolean;
  isRefreshing: boolean;
  error: string | undefined;
  selectedChangePreviewPath: string | undefined;
  selectedChangePreviewWorkspaceId: string | undefined;
  clickedPath: string | undefined;
  expandedPaths: Record<string, boolean>;
  dirtyPaths: Set<string>;
  externalChangePath: string | undefined;
  onToggleExpand: () => void;
  onHideFromRightPanels: (workspaceId: string) => void;
  changeCount: number;
  onRefreshTree: () => void;
  onToggleFileTreePath: (path: string) => void;
  onOpenChangePreview: (workspacePath: string, relativePath: string) => void;
  onHoverChangePreview?: (workspacePath: string, relativePath: string) => void;
  onNodeClicked: (path: string, kind: 'directory' | 'file') => void;
  onWorkspaceRootClick?: () => void;
  getContextMenuItems: (node: WorkspaceTreeNode) => FileTreeContextMenuItem<WorkspaceTreeNode>[];
  contextMenuPersistRef: React.MutableRefObject<boolean>;
  clearMenuHighlightRef: React.MutableRefObject<(() => void) | undefined>;
  setRenamingWorkspacePath?: (path: string | undefined) => void;
  setDeleteWorkspacePath?: (path: string | undefined) => void;
  onRequestDiscardConfirm?: (path: string, workspacePath: string) => void;
  expandLabel: string;
  collapseLabel: string;
  t: CopyDict;
  renderMeta?: (node: WorkspaceTreeNode) => React.ReactNode;
  renderCount?: (node: WorkspaceTreeNode) => React.ReactNode;
}

export const WorkspaceChangesEntry = React.memo(function WorkspaceChangesEntry({
  workspace,
  isCurrent,
  isExpanded,
  treeNodes,
  isLoading,
  isRefreshing,
  error,
  selectedChangePreviewPath,
  selectedChangePreviewWorkspaceId,
  clickedPath,
  expandedPaths,
  dirtyPaths,
  externalChangePath,
  onToggleExpand,
  onHideFromRightPanels,
  changeCount,
  onRefreshTree,
  onToggleFileTreePath,
  onOpenChangePreview,
  onHoverChangePreview,
  onNodeClicked,
  onWorkspaceRootClick,
  getContextMenuItems,
  contextMenuPersistRef,
  clearMenuHighlightRef,
  setRenamingWorkspacePath,
  setDeleteWorkspacePath,
  onRequestDiscardConfirm,
  expandLabel,
  collapseLabel,
  t,
  renderMeta,
  renderCount,
}: WorkspaceChangesEntryProps) {
  const {
    menuOpen,
    menuPosition,
    branchSubOpen,
    setBranchSubOpen,
    menuId,
    handleNameClick,
    handleNameContextMenu,
    handleNameKeyDown,
    handleMoreClick,
    closeMenu,
    handleCopyFullPath,
    handleCopyRelativePath,
    handleRevealInFileManager,
    handleHideFromRightPanels,
    handleRefreshClick,
    wrappedGetContextMenuItems,
    handleStageAll,
    handleUnstageAll,
    handleRequestCommit,
    handlePush,
    handlePull,
    pushPreflightOpen,
    pushPreflightDirty,
    pushPreflightHasUpstream,
    pushPreflightBranch,
    handlePushOnly,
    handleCommitAndPush,
    cancelPushPreflight,
    handleRequestDiscardAll,
    commitOpen,
    commitBusy,
    commitError,
    submitCommit,
    closeCommit,
    discardOpen,
    confirmDiscardAll,
    closeDiscard,
    gitBusy,
    gitBusyLabel,
    hasChanges,
    hasStaged,
  } = useWorkspaceChangesActions({
    workspace,
    onToggleExpand,
    onHideFromRightPanels,
    onRefreshTree,
    getContextMenuItems,
    onWorkspaceRootClick,
    setRenamingWorkspacePath,
    setDeleteWorkspacePath,
    onRequestDiscardConfirm,
  });

  const [confirmRemoveOpen, setConfirmRemoveOpen] = useState(false);
  const moreBtnRef = useRef<HTMLButtonElement | null>(null);
  // 点击“切换分支”行：先关父菜单（与其余选项一致），再开居中大卡。
  const handleRequestBranchOpen = useCallback(() => {
    closeMenu();
    setBranchSubOpen(true);
  }, [closeMenu, setBranchSubOpen]);
  const handleRequestRemove = useCallback(() => {
    closeMenu();
    setConfirmRemoveOpen(true);
  }, [closeMenu]);
  const handleConfirmRemove = useCallback(() => {
    setConfirmRemoveOpen(false);
    handleHideFromRightPanels();
  }, [handleHideFromRightPanels]);

  const effectiveSelectedPath = useMemo(() => {
    if (selectedChangePreviewWorkspaceId === workspace.id) {
      return selectedChangePreviewPath;
    }
    return undefined;
  }, [selectedChangePreviewWorkspaceId, workspace.id, selectedChangePreviewPath]);

  const gitSnapshot = useAppStore((s) => s.gitSnapshots[workspace.id]);
  const currentBranch = gitSnapshot?.branch ?? '';

  return (
    <div
      className={`adl-multitree-entry${isCurrent ? ' is-current' : ''}${!workspace.available ? ' is-unavailable' : ''}`}
    >
      <div className="adl-multitree-entry__header">
        <div className="adl-multitree-entry__expand">
          <TooltipSimple content={isExpanded ? t.fileCollapse : t.fileExpand} placement="top">
            <button
              type="button"
              className={`adl-multitree-entry__expand-btn${isExpanded ? ' is-expanded' : ''}`}
              onClick={onToggleExpand}
              aria-label={isExpanded ? t.fileCollapse : t.fileExpand}
              aria-expanded={isExpanded}
              disabled={!workspace.available}
            >
              {isExpanded ? (
                <IconFolderOpen size={14} decorative />
              ) : (
                <IconFolder size={14} decorative />
              )}
            </button>
          </TooltipSimple>
        </div>

        <div
          className="adl-multitree-entry__namezone"
          role="button"
          tabIndex={0}
          onClick={handleNameClick}
          onContextMenu={handleNameContextMenu}
          onKeyDown={handleNameKeyDown}
          aria-label={workspace.name}
        >
          <span className="adl-multitree-entry__name" title={workspace.path}>
            {workspace.name}
          </span>

          {gitBusyLabel ? (
            <span className="adl-multitree-entry__busy adl-loading-row__text--shimmer">
              {gitBusyLabel === 'push' ? t.changesPushing : t.changesPulling}
            </span>
          ) : (
            <span className="adl-multitree-entry__count">{changeCount}</span>
          )}

          <div className="adl-multitree-entry__actions">
            <TooltipSimple content={t.fileRefresh} placement="top">
              <button
                type="button"
                className="adl-icon-btn adl-icon-btn--xs"
                onClick={handleRefreshClick}
                aria-label={t.fileRefresh}
              >
                <IconRefreshCw
                  size={12}
                  decorative
                  className={isRefreshing ? 'adl-spin' : undefined}
                />
              </button>
            </TooltipSimple>

            <TooltipSimple content={t.fileMoreActions} placement="top">
              <button
                ref={moreBtnRef}
                type="button"
                className="adl-icon-btn adl-icon-btn--xs"
                data-menu-btn-id={menuId}
                onClick={handleMoreClick}
                aria-label={t.fileMoreActions}
              >
                <IconMoreVertical size={12} decorative />
              </button>
            </TooltipSimple>
          </div>
        </div>
      </div>

      <WorkspaceChangesMenu
        menuOpen={menuOpen}
        menuPosition={menuPosition}
        menuId={menuId}
        triggerRef={moreBtnRef}
        currentBranch={currentBranch}
        onRequestBranchOpen={handleRequestBranchOpen}
        t={t}
        onHideFromRightPanels={handleRequestRemove}
        onRevealInFileManager={handleRevealInFileManager}
        onCopyFullPath={handleCopyFullPath}
        onCopyRelativePath={handleCopyRelativePath}
        onClose={closeMenu}
        onStageAll={handleStageAll}
        onUnstageAll={handleUnstageAll}
        onRequestCommit={handleRequestCommit}
        onPush={handlePush}
        onPull={handlePull}
        onRequestDiscardAll={handleRequestDiscardAll}
        hasChanges={hasChanges}
        hasStaged={hasStaged}
        busy={gitBusy}
      />

      <PushPreflightDialog
        open={pushPreflightOpen}
        dirty={pushPreflightDirty}
        hasUpstream={pushPreflightHasUpstream}
        branch={pushPreflightBranch}
        t={t}
        onCancel={cancelPushPreflight}
        onPushOnly={handlePushOnly}
        onCommitAndPush={handleCommitAndPush}
      />

      <CommitDialog
        open={commitOpen}
        title={t.changesCommitDialogTitle}
        messageLabel={t.changesCommitMessageLabel}
        placeholder={t.changesCommitMessagePlaceholder}
        stageAllLabel={t.changesCommitStageAllOption}
        submitLabel={t.changesCommitSubmit}
        submittingLabel={t.changesCommitSubmitting}
        emptyMessage={t.changesCommitEmptyMessage}
        cancelLabel={t.cancel}
        error={commitError}
        submitting={commitBusy}
        onCancel={closeCommit}
        onSubmit={(message, stageAll) => {
          void submitCommit(message, stageAll);
        }}
      />

      <ConfirmDialog
        open={discardOpen}
        title={t.changesDiscardAllTitle}
        message={gitSnapshot?.head ? t.changesDiscardAllMessage : t.changesDiscardAllNoHeadMessage}
        confirmLabel={t.changesDiscardAll}
        cancelLabel={t.cancel}
        busy={gitBusy}
        onConfirm={() => {
          void confirmDiscardAll();
        }}
        onCancel={closeDiscard}
      />

      <WorkspaceRemoveConfirmDialog
        open={confirmRemoveOpen}
        workspaceName={workspace.name}
        onConfirm={handleConfirmRemove}
        onCancel={() => setConfirmRemoveOpen(false)}
      />

      <BranchSubCard
        isOpen={branchSubOpen}
        onOpenChange={setBranchSubOpen}
        workspacePath={workspace.path}
        isRepo={gitSnapshot?.isRepo ?? false}
      />

      {isExpanded ? (
        <div className="adl-multitree-entry__tree">
          {treeNodes && treeNodes.length > 0 ? (
            <FileTree
              nodes={treeNodes}
              selectedFilePath={effectiveSelectedPath}
              extraSelectedPath={clickedPath}
              activePathIsWeak
              expandedPaths={expandedPaths}
              dirtyPaths={dirtyPaths}
              externalChangePath={externalChangePath}
              onToggle={(path) => {
                onNodeClicked(path, 'directory');
                onToggleFileTreePath(path);
              }}
              onOpenFile={(path) => {
                onNodeClicked(path, 'file');
                onOpenChangePreview(workspace.path, path);
              }}
              onHoverFile={
                onHoverChangePreview
                  ? (path) => onHoverChangePreview(workspace.path, path)
                  : undefined
              }
              getContextMenuItems={wrappedGetContextMenuItems}
              contextMenuPersistRef={contextMenuPersistRef}
              clearMenuHighlightRef={clearMenuHighlightRef}
              expandLabel={expandLabel}
              collapseLabel={collapseLabel}
              renderMeta={renderMeta}
              renderCount={renderCount}
            />
          ) : isLoading ? (
            <LoadingRow />
          ) : shouldShowGitInitEmptyState(gitSnapshot) ? (
            <GitInitEmptyState
              workspaceId={workspace.id}
              workspacePath={workspace.path}
              error={error}
            />
          ) : error ? (
            <div className="adl-multitree-entry__error">
              <IconAlertCircle size={14} decorative />
              <span>{error}</span>
            </div>
          ) : (
            <EmptyRow message={t.changesEmpty as string} />
          )}
        </div>
      ) : null}
    </div>
  );
});
