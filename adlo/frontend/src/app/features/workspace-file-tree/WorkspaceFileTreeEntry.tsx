import React, { useState, useCallback, useMemo, useRef } from 'react';
import { createPortal } from 'react-dom';
import type { RecentWorkspaceEntry, WorkspaceTreeNode } from '@shared/ipc';
import type { CopyDict } from '@i18n';
import {
  IconRefreshCw,
  IconMoreVertical,
  IconFolder,
  IconFolderOpen,
  IconAlertCircle,
  IconCopy,
  IconEyeOff,
  IconUpload,
} from '@icons';
import { FileTree, type FileTreeContextMenuItem } from '@features/file-tree';
import { TooltipSimple } from '@components/Tooltip';
import { LoadingRow, EmptyRow } from '@components/LoadingRow';
import { useAppStore } from '@stores/slicedStore';
import { BranchMenuItem, BranchSubCard } from '@regions/right-panel/panels/BranchSubCard';
import { MenuHintItem } from '@components/MenuHintItem';
import { MenuScrollArea } from '@components/MenuScrollArea';
import { useMenuSurface } from '@components/menuSurface';
import { WorkspaceRemoveConfirmDialog } from '@components/WorkspaceRemoveConfirmDialog';
import { useDelayedLoadingVisible } from '@features/preview/useDelayedLoadingVisible';
import { joinPathSegments } from '@app/utils/workspacePaths';
import { bindWorkspaceClipboard, pasteClipboardIntoWorkspace } from './workspaceClipboard';

export interface WorkspaceFileTreeEntryProps {
  workspace: RecentWorkspaceEntry;
  isCurrent: boolean;
  isExpanded: boolean;
  treeNodes: WorkspaceTreeNode[] | undefined;
  isLoading: boolean;
  isRefreshing: boolean;
  /** 正在加载子项的目录路径集（行内 Spinner）。 */
  dirLoadingPaths?: ReadonlySet<string>;
  /** 目录加载错误映射（行内错误标记）。 */
  dirErrorPaths?: Readonly<Record<string, string | undefined>>;
  error: string | undefined;
  selectedFilePath: string | undefined;
  selectedFileWorkspaceId: string | undefined;
  clickedPath: string | undefined;
  expandedPaths: Record<string, boolean>;
  dirtyPaths: Set<string>;
  externalChangePath: string | undefined;
  onToggleExpand: () => void;
  onSelectWorkspace: () => void;
  onHideFromRightPanels: (workspaceId: string) => void;
  onRefreshTree: () => void;
  onToggleFileTreePath: (path: string) => void;
  onOpenFile: (relativePath: string) => void;
  onNodeClicked: (path: string, kind: 'directory' | 'file') => void;
  getContextMenuItems: (node: WorkspaceTreeNode) => FileTreeContextMenuItem<WorkspaceTreeNode>[];
  contextMenuPersistRef: React.MutableRefObject<boolean>;
  setRenamingWorkspacePath?: (path: string | undefined) => void;
  setDeleteWorkspacePath?: (path: string | undefined) => void;
  clearMenuHighlightRef: React.MutableRefObject<(() => void) | undefined>;
  expandLabel: string;
  collapseLabel: string;
  t: CopyDict;
}

export const WorkspaceFileTreeEntry = React.memo(function WorkspaceFileTreeEntry({
  workspace,
  isCurrent,
  isExpanded,
  treeNodes,
  isLoading,
  isRefreshing,
  dirLoadingPaths,
  dirErrorPaths,
  error,
  selectedFilePath,
  selectedFileWorkspaceId,
  clickedPath,
  expandedPaths,
  dirtyPaths,
  externalChangePath,
  onToggleExpand,
  onSelectWorkspace,
  onHideFromRightPanels,
  onRefreshTree,
  onToggleFileTreePath,
  onOpenFile,
  onNodeClicked,
  getContextMenuItems,
  contextMenuPersistRef,
  setRenamingWorkspacePath,
  setDeleteWorkspacePath,
  clearMenuHighlightRef,
  expandLabel,
  collapseLabel,
  t,
}: WorkspaceFileTreeEntryProps) {
  const [menuOpen, setMenuOpen] = useState(false);
  const [menuPosition, setMenuPosition] = useState<{ top: number; left: number } | null>(null);
  const moreBtnRef = useRef<HTMLButtonElement | null>(null);
  const menuId = `ws-menu-${workspace.id}`;
  const [branchSubOpen, setBranchSubOpen] = useState(false);
  const [confirmRemoveOpen, setConfirmRemoveOpen] = useState(false);
  const gitSnapshot = useAppStore((s) => s.gitSnapshots[workspace.id]);
  const currentBranch = gitSnapshot?.branch ?? '';
  // 根目录加载同样延迟 150ms 才显示占位、显示后至少 300ms，避免快加载闪烁。
  const rootLoadingPending = isLoading && (!treeNodes || treeNodes.length === 0);
  const showRootLoading = useDelayedLoadingVisible(rootLoadingPending);
  // 工作区菜单的「粘贴」只在剪贴板有内容时可用。
  const hasClipboard = useAppStore((state) => state.clipboardOperation !== null);

  const closeMenu = useCallback(() => {
    setMenuOpen(false);
    setMenuPosition(null);
  }, []);

  const surface = useMenuSurface({
    open: menuOpen,
    position: menuOpen ? menuPosition : null,
    onClose: closeMenu,
    closeOnScroll: true,
    exemptRefs: [moreBtnRef],
  });

  const handleNameClick = useCallback(() => {
    onToggleExpand();
    onSelectWorkspace();
    // 点击"工作区顶级目录"（根目录）：取消文件树中已点击节点的选中态，
    // 并将新建文件/文件夹的目标目录指向根目录。
    useAppStore.getState().setFileTreeClickedWorkspaceRoot(workspace.id);
  }, [onToggleExpand, onSelectWorkspace, workspace.id]);

  const handleNameContextMenu = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setMenuPosition({ top: e.clientY, left: e.clientX + 4 });
    setMenuOpen(true);
  }, []);

  const handleMoreClick = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    setMenuPosition({ top: rect.top, left: rect.right + 4 });
    setMenuOpen((prev) => !prev);
  }, []);

  const copyToClipboard = useCallback(async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      console.warn('[WorkspaceFileTreeEntry] clipboard write failed');
    }
  }, []);

  // Wrap getContextMenuItems to bind workspace.path for reveal/copy-full-path/paste/rename/delete
  const wrappedGetContextMenuItems = useCallback(
    (node: WorkspaceTreeNode) => {
      const items = bindWorkspaceClipboard(getContextMenuItems(node), workspace.path);
      return items.map((item) => {
        if (item.separator) {
          return item;
        }
        // Override reveal and copy-full-path to use this workspace's path
        if (item.id === 'reveal' || item.id === 'copy-full-path') {
          const isReveal = item.id === 'reveal';
          return {
            ...item,
            action: (targetNode: WorkspaceTreeNode) => {
              const fullPath = joinPathSegments(workspace.path, targetNode.path);
              if (isReveal) {
                window.digitalLife.workspace.revealInFileManager(fullPath);
              } else {
                copyToClipboard(fullPath);
              }
            },
          };
        }
        // Override rename/delete to inject this workspace's path into the panel-local setters
        if (item.id === 'rename' || item.id === 'delete') {
          const isRename = item.id === 'rename';
          const originalAction = item.action;
          return {
            ...item,
            action: (targetNode: WorkspaceTreeNode) => {
              originalAction?.(targetNode, [targetNode]);
              if (isRename) {
                setRenamingWorkspacePath?.(workspace.path);
              } else {
                setDeleteWorkspacePath?.(workspace.path);
              }
            },
          };
        }
        return item;
      });
    },
    [
      getContextMenuItems,
      workspace.path,
      copyToClipboard,
      setRenamingWorkspacePath,
      setDeleteWorkspacePath,
    ],
  );

  const handleCopyFullPath = useCallback(async () => {
    closeMenu();
    await copyToClipboard(workspace.path);
  }, [workspace.path, closeMenu, copyToClipboard]);

  const handleCopyRelativePath = useCallback(async () => {
    closeMenu();
    await copyToClipboard(workspace.name);
  }, [workspace.name, closeMenu, copyToClipboard]);

  const handleRevealInFileManager = useCallback(async () => {
    closeMenu();
    await window.digitalLife.workspace.revealInFileManager(workspace.path);
  }, [workspace.path, closeMenu]);

  const handleRequestRemove = useCallback(() => {
    closeMenu();
    setConfirmRemoveOpen(true);
  }, [closeMenu]);

  // 点击“切换分支”行：先关父菜单（与其余选项一致），再开居中大卡。
  // 大卡上提到本组件根（自带 portal），不受父菜单外点监听影响。
  const handleRequestBranchOpen = useCallback(() => {
    closeMenu();
    setBranchSubOpen(true);
  }, [closeMenu, setBranchSubOpen]);

  const handleConfirmRemove = useCallback(() => {
    setConfirmRemoveOpen(false);
    onHideFromRightPanels(workspace.id);
  }, [onHideFromRightPanels, workspace.id]);

  const handleRefreshClick = useCallback(
    (e: React.MouseEvent) => {
      e.stopPropagation();
      onRefreshTree();
    },
    [onRefreshTree],
  );

  const handleNameKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (e.key === 'Enter' || e.key === ' ') {
        handleNameClick();
      }
    },
    [handleNameClick],
  );

  const effectiveSelectedPath = useMemo(() => {
    if (selectedFileWorkspaceId === workspace.id) {
      return selectedFilePath;
    }
    return undefined;
  }, [selectedFileWorkspaceId, workspace.id, selectedFilePath]);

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

      {menuOpen && menuPosition
        ? createPortal(
            <MenuScrollArea
              ref={surface.menuRef}
              className="adl-multitree-entry__menu"
              role="menu"
              data-menu-id={menuId}
              measureDeps={[menuOpen, menuId]}
              style={surface.style}
            >
              <BranchMenuItem
                currentBranch={currentBranch}
                onRequestOpen={handleRequestBranchOpen}
              />
              <div className="adl-multitree-entry__menu-sep" role="separator" />
              <MenuHintItem
                label={t.workspaceRemoveEntry}
                hint={t.workspaceRemoveEntryHint}
                onClick={handleRequestRemove}
                icon={<IconEyeOff size={14} />}
              />
              <button
                type="button"
                className="adl-multitree-entry__menu-item"
                role="menuitem"
                onClick={handleRevealInFileManager}
              >
                <IconFolderOpen size={14} />
                {t.sessionMenuRevealFolder as string}
              </button>
              <button
                type="button"
                className="adl-multitree-entry__menu-item"
                role="menuitem"
                disabled={!hasClipboard}
                onClick={() => {
                  closeMenu();
                  void pasteClipboardIntoWorkspace(workspace.path, '');
                }}
              >
                <IconUpload size={14} />
                {t.fileContextPaste as string}
              </button>
              <div className="adl-multitree-entry__menu-sep" role="separator" />
              <button
                type="button"
                className="adl-multitree-entry__menu-item"
                role="menuitem"
                onClick={handleCopyFullPath}
              >
                <IconCopy size={14} />
                {t.fileCopyFullPath}
              </button>
              <button
                type="button"
                className="adl-multitree-entry__menu-item"
                role="menuitem"
                onClick={handleCopyRelativePath}
              >
                <IconCopy size={14} />
                {t.fileCopyRelativePath}
              </button>
            </MenuScrollArea>,
            document.body,
          )
        : null}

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
          {showRootLoading ? (
            <LoadingRow />
          ) : treeNodes && treeNodes.length > 0 ? (
            <FileTree
              nodes={treeNodes}
              selectedFilePath={effectiveSelectedPath}
              extraSelectedPath={clickedPath}
              activePathIsWeak
              expandedPaths={expandedPaths}
              loadingPaths={dirLoadingPaths}
              errorPaths={dirErrorPaths}
              dirtyPaths={dirtyPaths}
              externalChangePath={externalChangePath}
              onToggle={(path) => {
                onNodeClicked(path, 'directory');
                onToggleFileTreePath(path);
              }}
              onOpenFile={(path) => {
                onNodeClicked(path, 'file');
                onOpenFile(path);
              }}
              getContextMenuItems={wrappedGetContextMenuItems}
              contextMenuPersistRef={contextMenuPersistRef}
              clearMenuHighlightRef={clearMenuHighlightRef}
              expandLabel={expandLabel}
              collapseLabel={collapseLabel}
            />
          ) : isLoading ? null : error ? (
            <div className="adl-multitree-entry__error" role="alert">
              <IconAlertCircle size={14} decorative />
              <span>{error}</span>
              <button
                type="button"
                className="adl-icon-btn adl-icon-btn--xs"
                onClick={onRefreshTree}
                aria-label={t.fileRefresh}
              >
                <IconRefreshCw size={12} decorative />
              </button>
            </div>
          ) : (
            <EmptyRow message={t.workspaceTreeEmpty as string} />
          )}
        </div>
      ) : null}
    </div>
  );
});
